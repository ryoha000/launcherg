import type { DownloadIntentEntry } from '@launcherg/shared'
import type { NativeResponseTs } from '@launcherg/shared/typeshare/native-messaging'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { collectActivity, recordInstallationReady, reloadUpdatedExtension, setupInstallationActivity } from './installationActivity'

let storage: Record<string, unknown>
let receive: (response: NativeResponseTs) => void
let disconnect: () => void
let port: { postMessage: ReturnType<typeof vi.fn>, disconnect: ReturnType<typeof vi.fn>, onMessage: { addListener: ReturnType<typeof vi.fn> }, onDisconnect: { addListener: ReturnType<typeof vi.fn> } }
const entry: DownloadIntentEntry = { store: 'DLsite', game: { storeId: 'RJ1' }, startedAt: 100, expected: 2, completed: 1, downloadIds: [1, 2] }
function download(id: number, overrides: Partial<chrome.downloads.DownloadItem> = {}): chrome.downloads.DownloadItem {
  return {
    id,
    bytesReceived: 50,
    totalBytes: 100,
    fileSize: 100,
    filename: `C:\\Downloads\\game.part${id}.exe`,
    state: 'in_progress',
    danger: 'safe',
    paused: false,
    canResume: false,
    exists: false,
    incognito: false,
    url: 'https://example.test/game',
    finalUrl: 'https://example.test/game',
    referrer: '',
    mime: 'application/octet-stream',
    startTime: new Date(100).toISOString(),
    ...overrides,
  }
}
beforeEach(() => {
  storage = { integration_client_id: 'client', download_intents: { RJ1: entry } }
  port = { postMessage: vi.fn(), disconnect: vi.fn(), onMessage: { addListener: vi.fn(fn => receive = fn) }, onDisconnect: { addListener: vi.fn(fn => disconnect = fn) } }
  vi.stubGlobal('chrome', {
    runtime: { connectNative: vi.fn(() => port), getManifest: () => ({ version: '1' }), getURL: (path: string) => `chrome-extension://test/${path}`, reload: vi.fn() },
    storage: { local: { get: vi.fn(async () => structuredClone(storage)), set: vi.fn(async value => Object.assign(storage, structuredClone(value))) } },
    downloads: { search: vi.fn(async ({ id }) => [download(id)]) },
    alarms: { create: vi.fn(), onAlarm: { addListener: vi.fn(), removeListener: vi.fn() } },
  })
})

it('更新された拡張機能をダウンロード完了後に自動で読み直す', async () => {
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, json: async () => ({ version: '2' }) })))
  await reloadUpdatedExtension()
  expect(chrome.runtime.reload).not.toHaveBeenCalled()
  storage.download_intents = { RJ1: { ...entry, lastError: '失敗して停止中' } }
  await reloadUpdatedExtension()
  expect(chrome.runtime.reload).toHaveBeenCalledTimes(1)
})

it('バージョンが同じときは拡張機能を読み直さない', async () => {
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, json: async () => ({ version: '1' }) })))
  storage.download_intents = {}
  await reloadUpdatedExtension()
  expect(chrome.runtime.reload).not.toHaveBeenCalled()
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

it('実ダウンロード量を集約し完了直後の古い情報より完了履歴を優先する', async () => {
  const active = await collectActivity('client', [])
  expect(active.jobs[0]).toMatchObject({ id: 'client:DLsite:RJ1:100', phase: 'downloading', received_bytes: 100, total_bytes: 200 })
  await recordInstallationReady('RJ1', { ...entry, completed: 2 })
  vi.mocked(chrome.storage.local.get).mockClear()
  vi.mocked(chrome.downloads.search).mockClear()
  const complete = await collectActivity('client', [])
  expect(chrome.storage.local.get).toHaveBeenCalledTimes(1)
  expect(chrome.storage.local.get).toHaveBeenCalledWith(['download_intents', 'installation_history', 'store_sync_results'])
  expect(chrome.downloads.search).not.toHaveBeenCalled()
  expect(complete.jobs).toHaveLength(1)
  expect(complete.jobs[0].phase).toBe('ready')
})

it('同一ダウンロードの参照は定期通信ごとに一度だけ取得する', async () => {
  storage.download_intents = { RJ1: entry, RJ2: { ...entry, downloadIds: [2, 3] } }
  for (let i = 1; i <= 2; i++) {
    const { jobs } = await collectActivity('client', [])
    expect(chrome.downloads.search).toHaveBeenCalledTimes(i * 3)
    expect(jobs.map(job => job.received_bytes)).toEqual([100, 100])
  }
})

it.each([
  ['頻度の低いファイル', { danger: 'uncommon' }, 'review', 'ダウンロード例の少ない'],
  ['警告付きファイル', { danger: 'file' }, 'review', '確認を求めています'],
  ['一時停止', { paused: true }, 'paused', '一時停止'],
  ['セキュリティによる中断', { state: 'interrupted', error: 'FILE_BLOCKED' }, 'blocked', 'ブロックしました'],
  ['スキャンの失敗によるブロック', { state: 'interrupted', danger: 'blockedScanFailed' }, 'blocked', 'ブロックしました'],
  ['ポリシーによるブロック', { danger: 'sensitiveContentBlock' }, 'blocked', 'ブロックしました'],
  ['安全性確認中', { danger: 'asyncScanning' }, 'scanning', '安全性を確認しています'],
] as const)('受信が100%でも%sを保留として通知する', async (_, override, holdReason, reason) => {
  vi.mocked(chrome.downloads.search).mockImplementation(async ({ id }) => [download(id!, {
    bytesReceived: 100,
    ...(id === 2 ? override as Partial<chrome.downloads.DownloadItem> : { state: 'complete' }),
  })])
  const { jobs } = await collectActivity('client', [])
  expect(jobs[0]).toMatchObject({ phase: 'blocked', hold_reason: holdReason, completed: 1, expected: 2, received_bytes: 200, total_bytes: 200 })
  expect(jobs[0].error).toContain('game.part2.exe')
  expect(jobs[0].error).toContain(reason)
  expect(jobs[0].error).not.toContain('C:\\Downloads')
})

it('分割ファイルの自動スキャン中でも他のファイルの取得失敗を隠さない', async () => {
  storage.download_intents = { RJ1: { ...entry, downloadIds: [1], lastError: 'offline', pendingUrls: ['https://example.test/other'] } }
  vi.mocked(chrome.downloads.search).mockImplementation(async () => [download(1, { danger: 'asyncScanning' as chrome.downloads.DangerType })])
  const { jobs } = await collectActivity('client', [])
  expect(jobs[0]).toMatchObject({ phase: 'failed', error: 'offline' })
  expect(jobs[0].hold_reason).toBeUndefined()
})

it('分割ファイルは自動スキャンよりも要確認やブロックを優先して案内する', async () => {
  storage.download_intents = { RJ1: { ...entry, expected: 4, completed: 0, downloadIds: [1, 2, 3, 4] } }
  // @types/chrome の DangerType にまだ含まれていない Chromium の値。
  const scanning = 'asyncScanning' as chrome.downloads.DangerType
  const items = [download(1, { danger: scanning }), download(2, { paused: true }), download(3, { danger: 'uncommon' }), download(4, { danger: scanning })]
  vi.mocked(chrome.downloads.search).mockImplementation(async ({ id }) => [items[id! - 1]])
  const review = (await collectActivity('client', [])).jobs[0]
  expect(review.hold_reason).toBe('review')
  expect(review.error).toMatch(/^game\.part3\.exe/)
  expect(review.error).toContain('ほか1件')
  items[3] = download(4, { state: 'interrupted', error: 'FILE_VIRUS_INFECTED' })
  const blocked = (await collectActivity('client', [])).jobs[0]
  expect(blocked.hold_reason).toBe('blocked')
  expect(blocked.error).toMatch(/^game\.part4\.exe/)
})

it('ブラウザで警告を確認したら保留を解除し完了後は解凍へ進む', async () => {
  let danger: chrome.downloads.DangerType = 'uncommon'
  vi.mocked(chrome.downloads.search).mockImplementation(async ({ id }) => [download(id!, { danger })])
  expect((await collectActivity('client', [])).jobs[0].phase).toBe('blocked')
  danger = 'accepted'
  const resumed = (await collectActivity('client', [])).jobs[0]
  expect(resumed).toMatchObject({ phase: 'downloading', error: '' })
  expect(resumed.hold_reason).toBeUndefined()
  storage.download_intents = { RJ1: { ...entry, completed: 2 } }
  expect((await collectActivity('client', [])).jobs[0].phase).toBe('extracting')
})

it.each(['safe', 'accepted', 'allowlistedByPolicy', 'deepScannedSafe'])('許可済みの%sを保留にしない', async (danger) => {
  vi.mocked(chrome.downloads.search).mockImplementation(async ({ id }) => [download(id!, { danger: danger as chrome.downloads.DangerType })])
  expect((await collectActivity('client', [])).jobs[0]).toMatchObject({ phase: 'downloading', error: '' })
})

it('未開始ファイルがある場合は取得済みファイルだけで全体の受信率を計算しない', async () => {
  storage.download_intents = { RJ1: { ...entry, downloadIds: [1], pendingUrls: ['https://example.test/pending'] } }
  vi.mocked(chrome.downloads.search).mockImplementation(async ({ id }) => [download(id!, { bytesReceived: 100 })])
  expect((await collectActivity('client', [])).jobs[0]).toMatchObject({ phase: 'downloading', received_bytes: 100, total_bytes: 0 })
})

it('長い再試行中も接続を更新し同じ依頼を重複実行せず完了を応答する', async () => {
  vi.useFakeTimers()
  let finish!: () => void
  const retry = vi.fn(() => new Promise<void>(resolve => finish = resolve))
  const stop = setupInstallationActivity('test.host', retry)
  await vi.advanceTimersByTimeAsync(0)
  const respond = () => {
    const message = port.postMessage.mock.calls.at(-1)![0]
    receive({ request_id: message.request_id, success: true, error: '', response: { case: 'ExchangeActivityResult', value: { retries: [{ id: 'retry-1', store_id: 'RJ1', job_id: 'client:DLsite:RJ1:100' }] } } })
  }
  respond()
  await vi.advanceTimersByTimeAsync(3000)
  respond()
  expect(retry).toHaveBeenCalledTimes(1)
  expect(retry).toHaveBeenCalledWith(true, 'RJ1', 'client:DLsite:RJ1:100')
  expect(port.postMessage.mock.calls.at(-1)![0].message.value.acknowledgements).toEqual([])
  finish()
  await vi.advanceTimersByTimeAsync(1)
  expect(port.postMessage.mock.calls.at(-1)![0].message.value.acknowledgements).toEqual(['retry-1'])
  stop()
})

it('切断後は間隔を空けて再接続する', async () => {
  vi.useFakeTimers()
  const stop = setupInstallationActivity('test.host', vi.fn(async () => {}))
  await vi.advanceTimersByTimeAsync(0)
  disconnect()
  await vi.advanceTimersByTimeAsync(9999)
  expect(chrome.runtime.connectNative).toHaveBeenCalledTimes(1)
  await vi.advanceTimersByTimeAsync(1)
  expect(chrome.runtime.connectNative).toHaveBeenCalledTimes(2)
  stop()
})
