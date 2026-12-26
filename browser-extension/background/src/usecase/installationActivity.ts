import type { DownloadIntentEntry, DownloadIntentMap } from '@launcherg/shared'
import type { ActivityJobTs, ExchangeActivityRequestTs, NativeResponseTs, StoreSyncTs } from '@launcherg/shared/typeshare/native-messaging'
import { DOWNLOAD_INTENTS_KEY, logger, readAllDownloadIntents } from '@launcherg/shared'

const log = logger('background:activity')

const HISTORY_KEY = 'installation_history'
const SYNC_KEY = 'store_sync_results'
const CLIENT_KEY = 'integration_client_id'
const ALARM = 'integration_activity'

/** Reload an updated unpacked extension after active downloads have finished. */
export async function reloadUpdatedExtension(): Promise<void> {
  try {
    const response = await fetch(chrome.runtime.getURL('manifest.json'), { cache: 'no-store' })
    if (!response.ok)
      return
    const manifest: { version?: string } = await response.json()
    if (!manifest.version || manifest.version === chrome.runtime.getManifest().version)
      return
    if (Object.values(await readAllDownloadIntents()).some(entry => !entry.lastError))
      return
    chrome.runtime.reload()
  }
  catch (error) {
    log.warn('拡張機能の更新確認に失敗しました', String(error))
  }
}

const holdPriority = { blocked: 0, review: 1, paused: 2, scanning: 3 }
interface BrowserHold {
  reason: keyof typeof holdPriority
  message: string
}

function dangerReason(danger: string | undefined): BrowserHold | undefined {
  // Accept newer Chromium values even when the installed Chrome types predate them.
  switch (danger) {
    case undefined:
    case 'safe':
    case 'accepted':
    case 'allowlistedByPolicy':
    case 'deepScannedSafe':
      return undefined
    case 'asyncScanning':
    case 'asyncLocalPasswordScanning':
      return { reason: 'scanning', message: 'ブラウザがファイルの安全性を確認しています。' }
    case 'blockedTooLarge':
    case 'blockedScanFailed':
    case 'sensitiveContentBlock':
      return { reason: 'blocked', message: 'ブラウザが安全性に関する理由でダウンロードをブロックしました。' }
    case 'uncommon':
      return { reason: 'review', message: 'ダウンロード例の少ないファイルです。' }
    default:
      return { reason: 'review', message: 'ブラウザがファイルの安全性などについて確認を求めています。' }
  }
}

export function isSecurityInterruption(item: chrome.downloads.DownloadItem): boolean {
  return item.state === 'interrupted' && (
    ['FILE_BLOCKED', 'FILE_SECURITY_CHECK_FAILED', 'FILE_VIRUS_INFECTED'].includes(item.error ?? '')
    || dangerReason(item.danger)?.reason === 'blocked'
  )
}

function browserHold(item: chrome.downloads.DownloadItem): BrowserHold | undefined {
  let hold: BrowserHold | undefined
  if (item.state === 'in_progress') {
    hold = dangerReason(item.danger)
    if (item.paused && (!hold || hold.reason === 'scanning'))
      hold = { reason: 'paused', message: 'ブラウザでダウンロードが一時停止されています。' }
  }
  else if (isSecurityInterruption(item)) {
    hold = { reason: 'blocked', message: 'ブラウザが安全性に関する理由でダウンロードをブロックしました。' }
  }
  if (!hold)
    return undefined
  const filename = item.filename.split(/[\\/]/).pop()?.slice(0, 160) || 'ファイル名を確認中'
  return { reason: hold.reason, message: `${filename}\n${hold.message}` }
}

export function jobFromEntry(storeId: string, entry: DownloadIntentEntry): ActivityJobTs {
  return {
    id: `${entry.store}:${storeId}:${entry.startedAt}`,
    store: entry.store,
    store_id: storeId,
    phase: entry.lastError ? 'failed' : entry.completed >= entry.expected ? 'extracting' : 'downloading',
    completed: entry.completed,
    expected: entry.expected,
    received_bytes: 0,
    total_bytes: 0,
    error: (entry.lastError ?? '').slice(0, 2000),
  }
}

let historyTail = Promise.resolve()
export function recordInstallationReady(storeId: string, entry: DownloadIntentEntry): Promise<void> {
  const next = historyTail.catch(() => {}).then(async () => {
    const stored = await chrome.storage.local.get(HISTORY_KEY)
    const history = (stored[HISTORY_KEY] ?? []) as ActivityJobTs[]
    const job = { ...jobFromEntry(storeId, entry), phase: 'ready', error: '' }
    await chrome.storage.local.set({ [HISTORY_KEY]: [job, ...history.filter(j => j.id !== job.id)].slice(0, 30) })
  })
  historyTail = next
  return next
}

export async function recordStoreSync(store: string, count: number, error = ''): Promise<void> {
  const stored = await chrome.storage.local.get(SYNC_KEY)
  const syncs = (stored[SYNC_KEY] ?? []) as StoreSyncTs[]
  await chrome.storage.local.set({ [SYNC_KEY]: [{ store, count, error: error.slice(0, 2000), at: new Date().toISOString() }, ...syncs.filter(s => s.store !== store)] })
}

export async function collectActivity(clientId: string, acknowledgements: string[]): Promise<ExchangeActivityRequestTs> {
  const stored = await chrome.storage.local.get([DOWNLOAD_INTENTS_KEY, HISTORY_KEY, SYNC_KEY])
  const entries = (stored[DOWNLOAD_INTENTS_KEY] ?? {}) as DownloadIntentMap
  const history = (stored[HISTORY_KEY] ?? []) as ActivityJobTs[]
  const finished = new Set(history.map(job => job.id))
  const byDownloadId = new Map<number, Promise<chrome.downloads.DownloadItem[]>>()
  const lookup = (id: number) => {
    let request = byDownloadId.get(id)
    if (!request) {
      request = chrome.downloads.search({ id })
      byDownloadId.set(id, request)
    }
    return request
  }
  const active = await Promise.all(Object.entries(entries).map(async ([storeId, entry]) => {
    const job = jobFromEntry(storeId, entry)
    // 完了が確定した履歴と処理待ちのデータが一時的に重なる間は再照会しない。
    if (finished.has(job.id))
      return
    const downloads = (await Promise.all((entry.downloadIds ?? []).map(lookup))).flat()
    job.received_bytes = downloads.reduce((sum, d) => sum + Math.max(0, d.bytesReceived), 0)
    job.total_bytes = downloads.length >= entry.expected && downloads.every(d => d.totalBytes > 0) ? downloads.reduce((sum, d) => sum + d.totalBytes, 0) : 0
    if (entry.completed < entry.expected) {
      // 分割ファイルのスキャン中に別のファイルで警告が出た場合も先に案内する。
      const holds = downloads.map(browserHold).filter((hold): hold is BrowserHold => !!hold).sort((a, b) => holdPriority[a.reason] - holdPriority[b.reason])
      // 自動スキャンだけなら、別のファイルで発生した失敗を隠さない。
      if (holds.length && !(job.phase === 'failed' && holds[0].reason === 'scanning')) {
        job.phase = 'blocked'
        job.hold_reason = holds[0].reason
        job.error = holds.slice(0, 3).map(hold => hold.message).join('\n\n')
        if (holds.length > 3)
          job.error += `\n\nほか${holds.length - 3}件のファイルも保留されています。`
      }
    }
    return job
  }))
  const jobs = [...history, ...active.filter((job): job is ActivityJobTs => job !== undefined)]
    .map(j => ({ ...j, id: `${clientId}:${j.id}` }))
  return { client_id: clientId, version: chrome.runtime.getManifest().version, jobs, syncs: (stored[SYNC_KEY] ?? []) as StoreSyncTs[], acknowledgements }
}

/** A separate native port remains responsive while the download port extracts an archive. */
export function setupInstallationActivity(hostName: string, retry: (manual?: boolean, storeId?: string, jobId?: string) => Promise<void>): () => void {
  let port: chrome.runtime.Port | undefined
  let timer: ReturnType<typeof setTimeout> | undefined
  let waiting: { id: string, acknowledgements: string[], at: number } | undefined
  let stopped = false
  let ticking = false
  let clientId = ''
  const completed = new Set<string>()
  const executing = new Set<string>()

  const schedule = (ms: number) => {
    if (timer)
      clearTimeout(timer)
    if (!stopped)
      timer = setTimeout(() => { void tick() }, ms)
  }

  const disconnect = () => {
    const old = port
    port = undefined
    waiting = undefined
    old?.disconnect()
  }

  async function tick() {
    if (stopped || ticking)
      return
    ticking = true
    try {
      if (waiting) {
        if (Date.now() - waiting.at < 10_000) {
          schedule(3000)
          return
        }
        disconnect()
      }
      if (!clientId) {
        const stored = await chrome.storage.local.get(CLIENT_KEY)
        clientId = typeof stored[CLIENT_KEY] === 'string' ? stored[CLIENT_KEY] : crypto.randomUUID()
        await chrome.storage.local.set({ [CLIENT_KEY]: clientId })
      }
      if (!port) {
        const connectedPort = chrome.runtime.connectNative(hostName)
        port = connectedPort
        connectedPort.onDisconnect.addListener(() => {
          const error = chrome.runtime.lastError
          if (error)
            log.warn('ブラウザ連携の接続を再試行します', error.message)
          if (port === connectedPort) {
            port = undefined
            waiting = undefined
            schedule(10_000)
          }
        })
        connectedPort.onMessage.addListener((response: NativeResponseTs) => {
          if (!waiting || response.request_id !== waiting.id)
            return
          const sent = waiting
          waiting = undefined
          if (!response.success || response.response?.case !== 'ExchangeActivityResult') {
            log.warn('ブラウザ連携の状態を送信できませんでした', response.error)
            disconnect()
            schedule(10_000)
            return
          }
          sent.acknowledgements.forEach(id => completed.delete(id))
          for (const request of response.response.value.retries) {
            if (completed.has(request.id) || executing.has(request.id))
              continue
            executing.add(request.id)
            void retry(true, request.store_id, request.job_id).catch(() => {}).finally(() => {
              executing.delete(request.id)
              completed.add(request.id)
              schedule(0)
            })
          }
          schedule(3000)
        })
      }
      const payload = await collectActivity(clientId, [...completed])
      const id = crypto.randomUUID()
      waiting = { id, acknowledgements: payload.acknowledgements, at: Date.now() }
      port.postMessage({ request_id: id, message: { case: 'ExchangeActivity', value: payload } })
      schedule(3000)
    }
    catch (error) {
      log.warn('ブラウザ連携の状態を更新できませんでした', String(error))
      disconnect()
      schedule(10_000)
    }
    finally {
      ticking = false
    }
  }
  const onAlarm = (alarm: chrome.alarms.Alarm) => {
    if (alarm.name === ALARM) {
      void tick()
      void reloadUpdatedExtension()
    }
  }
  chrome.alarms.create(ALARM, { periodInMinutes: 1 })
  chrome.alarms.onAlarm.addListener(onAlarm)
  void tick()
  return () => {
    stopped = true
    if (timer)
      clearTimeout(timer)
    chrome.alarms.onAlarm.removeListener(onAlarm)
    disconnect()
  }
}
