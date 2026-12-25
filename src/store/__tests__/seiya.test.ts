import { beforeEach, expect, it, vi } from 'vitest'
import { seiya } from '@/store/seiya'

const mocks = vi.hoisted(() => ({
  read: vi.fn(),
  nearest: vi.fn(),
}))
vi.mock('@/lib/utils', () => ({ createLocalStorageCache: () => mocks.read }))
vi.mock('@/lib/command', () => ({ commandGetNearestKeyAndDistance: mocks.nearest }))
vi.mock('@/lib/scrape/scrapeSeiya', () => ({ getSeiyaDataPairs: vi.fn() }))

beforeEach(() => {
  vi.resetAllMocks()
})

it('完全一致は大小文字と全角英数を揃えて最初のURLを返し、IPCを行わない', async () => {
  mocks.read.mockResolvedValue([['ＴＥＳＴ1', 'https://example.invalid/A'], ['test１', 'https://example.invalid/B']])
  expect(await seiya.getUrl('Test１')).toBe('https://example.invalid/a')
  expect(mocks.nearest).not.toHaveBeenCalled()
  mocks.read.mockResolvedValue([['test１', 'https://example.invalid/B']])
  expect(await seiya.getUrl('test1')).toBe('https://example.invalid/b')
})

it('同じ作品への同時要求と再表示は類似検索を共有し、攻略一覧の更新時に結果を破棄する', async () => {
  mocks.read.mockResolvedValue([['abc', 'link']])
  mocks.nearest.mockResolvedValueOnce(['one', 0.8]).mockResolvedValueOnce(['two', 0.9])
  expect(await Promise.all([seiya.getUrl('作品A'), seiya.getUrl('作品ａ')])).toEqual(['one', 'one'])
  expect(await seiya.getUrl('作品a')).toBe('one')
  expect(mocks.nearest).toHaveBeenCalledOnce()
  mocks.read.mockResolvedValue([['def', 'link2']])
  expect(await seiya.getUrl('作品A')).toBe('two')
  expect(mocks.nearest).toHaveBeenCalledTimes(2)
})

it('類似検索の失敗をキャッシュしない', async () => {
  mocks.read.mockResolvedValue([])
  mocks.nearest.mockRejectedValueOnce(new Error('一時エラー')).mockResolvedValueOnce(['next', 0.8])
  await expect(seiya.getUrl('作品')).rejects.toThrow('一時エラー')
  expect(await seiya.getUrl('作品')).toBe('next')
})
