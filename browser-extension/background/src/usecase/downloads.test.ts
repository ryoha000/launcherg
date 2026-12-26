import type { DownloadIntentMap } from '@launcherg/shared'
import type { NativeResponseTs } from '@launcherg/shared/typeshare/native-messaging'
import { discardFailedDownloadIntent, readAllDownloadIntents, registerDownloadIntent, updateDownloadIntent } from '@launcherg/shared'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { buildTestContext } from '../../test/helpers/context'
import { setupDownloadsHandler, startIntentDownloads } from './downloads'

let storage: Record<string, unknown>
let items: chrome.downloads.DownloadItem[]
const startedAt = Date.now()
function item(id: number): chrome.downloads.DownloadItem {
  return { id, url: 'https://example.test/?workno=RJ1', filename: `part-${id}.zip`, state: 'complete', startTime: new Date(startedAt).toISOString(), mime: 'application/zip' } as chrome.downloads.DownloadItem
}
beforeEach(() => {
  storage = {}
  items = []
  vi.stubGlobal('chrome', {
    storage: { local: {
      get: vi.fn(async () => structuredClone(storage)),
      set: vi.fn(async (value: Record<string, DownloadIntentMap>) => { Object.assign(storage, structuredClone(value)) }),
    } },
    downloads: { onChanged: { addListener: vi.fn() }, search: vi.fn(async (query: { id?: number }) => query.id ? items.filter(item => item.id === query.id) : items) },
    alarms: { create: vi.fn(), onAlarm: { addListener: vi.fn() } },
  })
})

describe('ダウンロード完了と復旧', () => {
  it('アプリから指定した作品だけを再試行し他の失敗作品は保持する', async () => {
    const sendJson = vi.fn(async () => ({ success: true, error: '', request_id: '' }))
    const retry = setupDownloadsHandler(buildTestContext({ nativeMessenger: { sendJson } }))
    for (const id of ['RJ1', 'RJ2']) {
      await registerDownloadIntent(id, { store: 'DLsite', game: { storeId: id }, expected: 1, completed: 0, startedAt })
      await updateDownloadIntent(id, { completed: 1, items: [item(1)], lastError: 'disk full', attempts: 3 })
    }
    await retry(true, 'RJ1', `client:DLsite:RJ1:${startedAt - 1}`)
    expect(sendJson).not.toHaveBeenCalled()
    await retry(true, 'RJ1', `client:DLsite:RJ1:${startedAt}`)
    expect(sendJson).toHaveBeenCalledTimes(1)
    expect((await readAllDownloadIntents()).RJ1).toBeUndefined()
    expect((await readAllDownloadIntents()).RJ2.lastError).toBe('disk full')
    expect(storage.installation_history).toEqual([expect.objectContaining({ store_id: 'RJ1', phase: 'ready' })])
  })
  it('再開できない中断を一度だけ再ダウンロードし開始失敗も回収する', async () => {
    const retry = setupDownloadsHandler(buildTestContext())
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 1, completed: 0, startedAt })
    const download = vi.fn().mockRejectedValueOnce(new Error('offline')).mockResolvedValueOnce(1).mockResolvedValueOnce(2)
    chrome.downloads.download = download
    await expect(startIntentDownloads('RJ1', ['https://example.test/?workno=RJ1'])).rejects.toThrow('開始に失敗')
    expect((await readAllDownloadIntents()).RJ1.pendingUrls).toHaveLength(1)
    await retry(true)
    items = [{ ...item(1), state: 'interrupted', canResume: false }]
    await retry(true)
    await retry(true)
    expect(download).toHaveBeenCalledTimes(3)
    expect((await readAllDownloadIntents()).RJ1.downloadIds).toEqual([2])
  })

  it('一括再試行でもブラウザが安全上の理由で止めたファイルを再開・再取得しない', async () => {
    const retry = setupDownloadsHandler(buildTestContext())
    await retry()
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 2, completed: 0, startedAt, downloadIds: [1, 2] })
    items = [
      { ...item(1), state: 'interrupted', canResume: false, error: 'FILE_BLOCKED' },
      { ...item(2), state: 'interrupted', canResume: true, error: 'FILE_SECURITY_CHECK_FAILED' },
    ]
    chrome.downloads.download = vi.fn()
    chrome.downloads.resume = vi.fn()
    await retry(true)
    expect(chrome.downloads.download).not.toHaveBeenCalled()
    expect(chrome.downloads.resume).not.toHaveBeenCalled()
    expect((await readAllDownloadIntents()).RJ1.downloadIds).toEqual([1, 2])
  })

  it('失敗した処理だけ解除してストアから開始し直せる', async () => {
    const entry = { store: 'DLsite' as const, game: { storeId: 'RJ1' }, expected: 1, completed: 0, startedAt }
    await registerDownloadIntent('RJ1', entry)
    await expect(discardFailedDownloadIntent('RJ1')).rejects.toThrow('失敗した処理だけ')
    await updateDownloadIntent('RJ1', { lastError: 'expired URL' })
    await discardFailedDownloadIntent('RJ1')
    await expect(registerDownloadIntent('RJ1', entry)).resolves.toBeUndefined()
  })
  it('分割の同時完了と重複通知を集約し失敗を保持して再試行する', async () => {
    const sendJson = vi.fn<() => Promise<NativeResponseTs>>().mockResolvedValue({ success: false, error: 'disk full', request_id: '' })
    const retry = setupDownloadsHandler(buildTestContext({ nativeMessenger: { sendJson } }))
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 2, completed: 0, startedAt })
    items = [item(1), item(2)]
    const notify = (id: number) => (globalThis as ServiceWorkerGlobalScope).__launchergDownloadsOnChangedHandler!({ id, state: { current: 'complete' } })
    await Promise.all([notify(1), notify(2), notify(1)])
    const entry = (await readAllDownloadIntents()).RJ1
    expect(entry.completed).toBe(2)
    expect(entry.items).toHaveLength(2)
    expect(entry.lastError).toBe('disk full')
    expect(sendJson).toHaveBeenCalledTimes(1)
    const firstRequest = sendJson.mock.calls[0]
    sendJson.mockResolvedValue({ success: true, error: '', request_id: '' })
    await retry(true)
    expect((await readAllDownloadIntents()).RJ1).toBeUndefined()
    expect(sendJson.mock.calls[1]).toEqual(firstRequest)
  })

  it('復旧時に無関係な履歴が1000件あっても保存領域の読込回数が増えない', async () => {
    const sendJson = vi.fn(async () => ({ success: true, error: '', request_id: '' }))
    const retry = setupDownloadsHandler(buildTestContext({ nativeMessenger: { sendJson } }))
    await retry()
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 1, completed: 0, startedAt })
    items = Array.from({ length: 1000 }, (_, i) => ({ ...item(i + 2), url: `https://example.test/unrelated/file-${i}` }))
    items.push(item(1))
    vi.mocked(chrome.storage.local.get).mockClear()
    await retry()
    expect(sendJson).toHaveBeenCalledOnce()
    expect(vi.mocked(chrome.storage.local.get).mock.calls.length).toBeLessThanOrEqual(7)
    expect((await readAllDownloadIntents()).RJ1).toBeUndefined()
  })

  it('分割で受取済みのファイルを定期復旧で書き戻さない', async () => {
    const retry = setupDownloadsHandler(buildTestContext())
    await retry()
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 2, completed: 0, startedAt, downloadIds: [1, 2] })
    items = [item(1)]
    await retry()
    expect((await readAllDownloadIntents()).RJ1.completed).toBe(1)
    vi.mocked(chrome.storage.local.set).mockClear()
    vi.mocked(chrome.downloads.search).mockClear()
    await retry()
    expect(chrome.storage.local.set).not.toHaveBeenCalled()
    expect(chrome.downloads.search).toHaveBeenCalledTimes(1)
    expect(chrome.downloads.search).toHaveBeenCalledWith({ id: 2 })
  })

  it('iDを一部だけ保存できたときはIDとURLの両方から分割ファイルを回収する', async () => {
    const sendJson = vi.fn(async () => ({ success: true, error: '', request_id: '' }))
    const retry = setupDownloadsHandler(buildTestContext({ nativeMessenger: { sendJson } }))
    await retry()
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 2, completed: 0, startedAt, downloadIds: [1] })
    items = [
      { ...item(1), url: 'https://example.test/redirect' },
      { ...item(5), startTime: new Date(startedAt - 5000).toISOString() },
      item(2),
    ]
    await retry()
    expect(sendJson).toHaveBeenCalledOnce()
    expect(sendJson).toHaveBeenCalledWith(expect.objectContaining({
      message: expect.objectContaining({
        value: expect.objectContaining({ items: [expect.objectContaining({ id: 1 }), expect.objectContaining({ id: 2 })] }),
      }),
    }))
    expect(await readAllDownloadIntents()).toEqual({})
  })

  it('自動処理が待機中の登録完了分はダウンロード履歴を検索しない', async () => {
    const retry = setupDownloadsHandler(buildTestContext())
    await retry()
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 1, completed: 0, startedAt })
    await updateDownloadIntent('RJ1', { completed: 1, items: [item(1)], nextRetryAt: Date.now() + 60_000 })
    await retry()
    expect(chrome.downloads.search).not.toHaveBeenCalled()
    expect((await readAllDownloadIntents()).RJ1.completed).toBe(1)
  })

  it('停止中に届いた完了を起動時に回収する', async () => {
    await registerDownloadIntent('RJ1', { store: 'DLsite', game: { storeId: 'RJ1' }, expected: 1, completed: 0, startedAt })
    items = [item(1)]
    const sendJson = vi.fn(async () => ({ success: true, error: '', request_id: '' }))
    setupDownloadsHandler(buildTestContext({ nativeMessenger: { sendJson } }))
    await vi.waitFor(() => expect(sendJson).toHaveBeenCalledOnce())
    await vi.waitFor(async () => expect(await readAllDownloadIntents()).toEqual({}))
  })

  it('別作品の同時登録を失わず未完了作品の上書きを拒否する', async () => {
    const entry = (id: string) => ({ store: 'DLsite' as const, game: { storeId: id }, expected: 1, completed: 0, startedAt })
    await Promise.all([registerDownloadIntent('RJ1', entry('RJ1')), registerDownloadIntent('RJ2', entry('RJ2'))])
    expect(Object.keys(await readAllDownloadIntents()).sort()).toEqual(['RJ1', 'RJ2'])
    await expect(registerDownloadIntent('RJ1', entry('RJ1'))).rejects.toThrow('未完了')
  })
})
