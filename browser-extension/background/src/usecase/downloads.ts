import type { DownloadIntentEntry } from '@launcherg/shared'
import type { HandlerContext } from '../shared/types'
import { getDownloadIntent, incrementCompletedAndPushItem, logger, readAllDownloadIntents, removeDownloadIntent, stripDownloadItemFields, toDownloadIntentTs, updateDownloadIntent } from '@launcherg/shared'
import { isSecurityInterruption, recordInstallationReady } from './installationActivity'

const log = logger('background:downloads')
const RETRY_ALARM = 'retry_downloads'
const MAX_ATTEMPTS = 3

declare global {
  interface ServiceWorkerGlobalScope {
    __launchergDownloadsOnChangedHandler?: (delta: chrome.downloads.DownloadDelta) => Promise<void>
  }
}

function storeIdFromUrl(url: string): string | null {
  try {
    const parsed = new URL(url)
    return parsed.searchParams.get('productId') || parsed.searchParams.get('workno')
      || parsed.searchParams.get('pid') || parsed.pathname.split('/')[2] || null
  }
  catch { return null }
}

export async function startIntentDownloads(storeId: string, urls: string[]): Promise<number> {
  if (!urls.length)
    throw new Error('ダウンロードURLがありません。ストアのページを再読み込みしてください')
  const entry = await getDownloadIntent(storeId)
  if (!entry)
    throw new Error('ダウンロード情報が見つかりません')
  const ids = [...(entry.downloadIds ?? [])]
  const pending = [...urls]
  await updateDownloadIntent(storeId, { pendingUrls: pending, lastError: undefined })
  let started = 0
  for (const url of urls) {
    try {
      const id = await chrome.downloads.download({ url, saveAs: false })
      ids.push(id)
      pending.splice(pending.indexOf(url), 1)
      started++
      await updateDownloadIntent(storeId, { downloadIds: [...ids], pendingUrls: [...pending] })
    }
    catch (error) {
      await updateDownloadIntent(storeId, { lastError: String(error) })
    }
  }
  if (pending.length)
    throw new Error(`${pending.length}件のダウンロード開始に失敗しました。Launchergのインストール状況から再試行できます`)
  return started
}

// 完了イベントを受け取れなかった分だけを再確認する。全ファイルのIDが
// 保存される前にブラウザが終了したときは、開始時刻とURLからも復旧する。
async function missedDownloads(entries: [string, DownloadIntentEntry][], targeted: boolean) {
  const received = new Set<number>()
  const wanted = new Set<number>()
  const byUrl = new Set<string>()
  let earliest = Number.POSITIVE_INFINITY
  for (const [storeId, entry] of entries) {
    if (entry.completed >= entry.expected && (entry.items?.length ?? 0) >= entry.expected)
      continue
    earliest = Math.min(earliest, entry.startedAt)
    for (const item of entry.items ?? [])
      received.add(item.id)
    for (const id of entry.downloadIds ?? [])
      wanted.add(id)
    if (!targeted && (entry.downloadIds?.length ?? 0) < entry.expected)
      byUrl.add(storeId)
  }
  for (const id of received)
    wanted.delete(id)

  if (byUrl.size) {
    const startedAfter = new Date(earliest - 1000).toISOString()
    const history = await chrome.downloads.search({ startedAfter })
    return history.filter((item) => {
      if (item.state === 'in_progress' || received.has(item.id))
        return false
      if (wanted.has(item.id))
        return true
      const storeId = storeIdFromUrl(item.url)
      return storeId !== null && byUrl.has(storeId)
    })
  }

  const ids = Array.from(wanted)
  const result: chrome.downloads.DownloadItem[] = []
  for (let i = 0; i < ids.length; i += 10) {
    const rows = await Promise.all(ids.slice(i, i + 10).map(id => chrome.downloads.search({ id })))
    for (const [item] of rows) {
      if (item && item.state !== 'in_progress')
        result.push(item)
    }
  }
  return result
}

export function setupDownloadsHandler(context: HandlerContext): (manual?: boolean, storeId?: string, jobId?: string) => Promise<void> {
  const inFlight = new Set<string>()

  async function complete(storeId: string, entry: DownloadIntentEntry, manual = false): Promise<void> {
    if (inFlight.has(storeId) || entry.completed < entry.expected)
      return
    if (!manual && ((entry.attempts ?? 0) >= MAX_ATTEMPTS || (entry.nextRetryAt ?? 0) > Date.now()))
      return
    inFlight.add(storeId)
    const attempts = manual ? 1 : (entry.attempts ?? 0) + 1
    try {
      await updateDownloadIntent(storeId, { attempts, lastError: undefined })
      const intent = toDownloadIntentTs(entry)
      if (!intent)
        throw new Error('ダウンロード情報が正しくありません')
      const response = await context.nativeMessenger.sendJson({
        request_id: `download-${storeId}-${entry.startedAt}`,
        message: { case: 'DownloadsCompleted', value: {
          extension_id: context.extensionId,
          items: entry.items ?? [],
          intent,
        } },
      })
      if (!response?.success)
        throw new Error(response?.error || 'Launchergから処理結果を受信できませんでした')
      await recordInstallationReady(storeId, entry)
      await removeDownloadIntent(storeId)
    }
    catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      await updateDownloadIntent(storeId, { attempts, lastError: message, nextRetryAt: Date.now() + attempts * 60_000 })
      log.error('インストール失敗。ダウンロード情報を保持します', { storeId, message })
      await context.browser.notifications.create({
        type: 'basic',
        iconUrl: context.browser.runtime.getURL('icons/icon32.png'),
        title: 'Launcherg',
        message: 'インストールに失敗しました。元ファイルを保持しています。Launchergのインストール状況から再試行できます。',
      }).catch(error => log.error('通知に失敗しました', error))
    }
    finally { inFlight.delete(storeId) }
  }

  async function recordItem(item: chrome.downloads.DownloadItem): Promise<string | null> {
    const entries = await readAllDownloadIntents()
    const storeId = Object.keys(entries).find(id => entries[id].downloadIds?.includes(item.id))
      ?? storeIdFromUrl(item.url)
    if (!storeId || !Object.hasOwn(entries, storeId) || Date.parse(item.startTime) < entries[storeId].startedAt - 1000)
      return null
    if (item.state === 'complete') {
      await incrementCompletedAndPushItem(storeId, stripDownloadItemFields(item))
    }
    else if (item.state === 'interrupted' && (!entries[storeId].downloadIds?.length || entries[storeId].downloadIds?.includes(item.id))) {
      const lastError = `ダウンロードが中断しました: ${item.error ?? '不明なエラー'}`
      if (entries[storeId].lastError !== lastError)
        await updateDownloadIntent(storeId, { lastError })
    }
    return storeId
  }

  const onChanged = async (delta: chrome.downloads.DownloadDelta) => {
    if (!delta.state || !['complete', 'interrupted'].includes(delta.state.current ?? ''))
      return
    try {
      const [item] = await chrome.downloads.search({ id: delta.id })
      if (!item)
        return
      const storeId = await recordItem(item)
      const entry = storeId ? await getDownloadIntent(storeId) : null
      if (storeId && entry)
        await complete(storeId, entry)
    }
    catch (error) { log.error('ダウンロード完了処理に失敗しました', error) }
  }

  async function runRetry(manual = false, targetStoreId?: string, jobId?: string): Promise<void> {
    const matchesTarget = (id: string, entry: DownloadIntentEntry) => (!targetStoreId || id === targetStoreId) && (!jobId || jobId.endsWith(`:${entry.store}:${id}:${entry.startedAt}`))
    const entries = Object.entries(await readAllDownloadIntents()).filter(([id, entry]) => matchesTarget(id, entry))
    if (!entries.length)
      return
    const items = await missedDownloads(entries, !!targetStoreId)
    for (const item of items) {
      // 履歴取得中に完了・再試行が入る場合があるため、変更対象だけは最新の登録を確認する。
      const storeId = await recordItem(item)
      if (manual && storeId && item.state === 'interrupted' && !isSecurityInterruption(item)) {
        const entry = await getDownloadIntent(storeId)
        // A previous retry replaces this id; do not start the old failed item again.
        if (entry?.downloadIds?.length && !entry.downloadIds.includes(item.id))
          continue
        if (item.canResume) {
          await chrome.downloads.resume(item.id).then(() => updateDownloadIntent(storeId, { lastError: undefined }), error => updateDownloadIntent(storeId, { lastError: String(error) }))
        }
        else {
          await updateDownloadIntent(storeId, {
            downloadIds: (entry?.downloadIds ?? []).filter(id => id !== item.id),
            pendingUrls: [...new Set([...(entry?.pendingUrls ?? []), item.url])],
          })
        }
      }
    }
    for (const [storeId, entry] of Object.entries(await readAllDownloadIntents())) {
      if (!matchesTarget(storeId, entry))
        continue
      if (manual && entry.pendingUrls?.length)
        await startIntentDownloads(storeId, entry.pendingUrls).catch(error => log.error('再ダウンロードに失敗しました', error))
      await complete(storeId, entry, manual)
    }
  }

  let retryTail = Promise.resolve()
  function retry(manual = false, storeId?: string, jobId?: string): Promise<void> {
    const current = retryTail.catch(() => undefined).then(() => runRetry(manual, storeId, jobId))
    retryTail = current
    return current
  }

  chrome.downloads.onChanged.addListener(onChanged)
  ;(globalThis as ServiceWorkerGlobalScope).__launchergDownloadsOnChangedHandler = onChanged
  chrome.alarms.create(RETRY_ALARM, { periodInMinutes: 1 })
  chrome.alarms.onAlarm.addListener((alarm) => {
    if (alarm.name === RETRY_ALARM)
      void retry().catch(error => log.error('ダウンロード復旧に失敗しました', error))
  })
  void retry().catch(error => log.error('ダウンロード復旧に失敗しました', error))
  return retry
}
