import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { initializeAllGameCache, scrapeAllGameCacheOnes } from './scrapeAllGame'

const mocks = vi.hoisted(() => ({
  lastUpdated: vi.fn(),
  invalidIds: vi.fn(),
  update: vi.fn(),
  retry: vi.fn(),
  scrape: vi.fn(),
}))

vi.mock('@/lib/command', () => ({
  commandGetAllGameCacheLastUpdated: mocks.lastUpdated,
  commandGetInvalidThumbnailCacheIds: mocks.invalidIds,
  commandUpdateAllGameCache: mocks.update,
  commandRetryMissingCatalogThumbnails: mocks.retry,
}))
vi.mock('./scrapeSql', () => ({ scrapeSql: mocks.scrape }))
vi.mock('@tauri-apps/plugin-http', () => ({ fetch: vi.fn() }))

describe('作品画像キャッシュの修復', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.clearAllMocks()
    mocks.lastUpdated.mockResolvedValue({ id: 100, date: new Date() })
    mocks.invalidIds.mockResolvedValue([])
    mocks.update.mockResolvedValue(undefined)
    mocks.retry.mockResolvedValue(0)
    mocks.scrape.mockResolvedValue([])
  })
  afterEach(() => vi.useRealTimers())

  it('カタログ更新後、画像修復の前に取り込み済みの作品を照合する', async () => {
    const link = vi.fn(async () => {})
    await initializeAllGameCache(link)
    expect(mocks.update.mock.invocationCallOrder[0]).toBeLessThan(link.mock.invocationCallOrder[0])
    expect(link.mock.invocationCallOrder[0]).toBeLessThan(mocks.invalidIds.mock.invocationCallOrder[0])
  })

  it('カタログ更新に失敗しても保存済みの作品名で照合する', async () => {
    mocks.update.mockRejectedValueOnce(new Error('更新失敗'))
    const link = vi.fn(async () => {})
    await expect(initializeAllGameCache(link)).rejects.toThrow('更新失敗')
    expect(link).toHaveBeenCalledOnce()
  })

  it('不正なURLの作品を再取得してから欠けた画像を再取得する', async () => {
    mocks.invalidIds.mockResolvedValue([12])
    mocks.scrape.mockResolvedValue([['12', '作品', 'https://example.com/image.jpg']])
    const run = initializeAllGameCache()
    await vi.runAllTimersAsync()
    await run
    expect(mocks.scrape.mock.calls[0][0]).toContain('TRIM(surugaya_1::text) NOT IN (\'\', \'0\')')
    expect(mocks.update).toHaveBeenLastCalledWith([{ id: 12, gamename: '作品', thumbnailUrl: 'https://example.com/image.jpg' }])
    expect(mocks.retry).toHaveBeenCalledOnce()
    expect(mocks.update.mock.invocationCallOrder.at(-1)).toBeLessThan(mocks.retry.mock.invocationCallOrder[0])
  })

  it('元データが取得できない場合は既存データを置き換えない', async () => {
    mocks.invalidIds.mockResolvedValue([12])
    const run = initializeAllGameCache()
    await vi.runAllTimersAsync()
    await run
    expect(mocks.update).toHaveBeenCalledTimes(1)
    expect(mocks.update).toHaveBeenCalledWith([])
    expect(mocks.retry).toHaveBeenCalledOnce()
  })

  it('5000件を超えるIDは分割して問い合わせる', async () => {
    const run = scrapeAllGameCacheOnes(Array.from({ length: 5001 }, (_, i) => i + 1))
    await vi.runAllTimersAsync()
    await run
    expect(mocks.scrape).toHaveBeenCalledTimes(2)
    expect(mocks.scrape.mock.calls[0][0]).toContain('\'5000\'')
    expect(mocks.scrape.mock.calls[0][0]).not.toContain('\'5001\'')
    expect(mocks.scrape.mock.calls[1][0]).toContain('WHERE id IN (\'5001\')')
  })
})
