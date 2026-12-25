import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { registerErogamescapeInformations } from '@/lib/registerErogamescapeInformations'

const mocks = vi.hoisted(() => ({
  missing: vi.fn(),
  scrape: vi.fn(),
  upsert: vi.fn(),
  apply: vi.fn(),
}))

vi.mock('@/lib/command', () => ({
  commandGetNotRegisteredErogamescapeInformationIds: mocks.missing,
  commandUpsertErogamescapeInformation: mocks.upsert,
}))
vi.mock('@/lib/data/queries/workList', () => ({ workList: { applyInformation: mocks.apply } }))
vi.mock('@/lib/scrape/scrapeSql', () => ({ scrapeSql: mocks.scrape }))

beforeEach(() => {
  vi.useFakeTimers()
  vi.resetAllMocks()
  mocks.upsert.mockResolvedValue(undefined)
})

afterEach(() => {
  vi.useRealTimers()
})

const row = (id: number) => [String(id), 'さくひん', '2025-02-01', 't', 'ブランド', 'ぶらんど']

it('同時の要求をまとめて取得し、未登録の詳細だけを保存する', async () => {
  mocks.missing.mockResolvedValue([1])
  mocks.scrape.mockResolvedValue([row(1)])
  expect(await Promise.all([registerErogamescapeInformations(), registerErogamescapeInformations()])).toEqual([1, 1])
  expect(mocks.missing).toHaveBeenCalledOnce()
  expect(mocks.scrape).toHaveBeenCalledWith(expect.stringContaining('IN (1)'), 6)
  expect(mocks.apply).toHaveBeenCalledOnce()
  expect(mocks.apply).toHaveBeenCalledWith(mocks.upsert.mock.calls[0][0])
  expect(mocks.upsert).toHaveBeenCalledWith([{
    erogamescapeId: 1,
    gamenameRuby: 'さくひん',
    sellday: '2025-02-01',
    isNukige: true,
    brandname: 'ブランド',
    brandnameRuby: 'ぶらんど',
  }])
})

it('取得中に別の作品が登録されたら未取得のIDだけを後から補う', async () => {
  mocks.missing.mockResolvedValueOnce([1, 2]).mockResolvedValueOnce([2, 3])
  mocks.scrape.mockImplementationOnce(async () => {
    void registerErogamescapeInformations()
    return [row(1)]
  }).mockResolvedValueOnce([row(3)])
  const result = registerErogamescapeInformations()
  await vi.runAllTimersAsync()
  expect(await result).toBe(2)
  expect(mocks.scrape).toHaveBeenCalledTimes(2)
  expect(mocks.scrape.mock.calls[1][0]).toContain('IN (3)')
})

it('5000件ずつ取得して要求間だけ待ち、空の結果では書き込まない', async () => {
  mocks.missing.mockResolvedValue(Array.from({ length: 5001 }, (_, i) => i + 1))
  mocks.scrape.mockResolvedValue([])
  const result = registerErogamescapeInformations()
  await vi.advanceTimersByTimeAsync(1999)
  expect(mocks.scrape).toHaveBeenCalledOnce()
  expect(mocks.scrape.mock.calls[0][0]).toContain(',5000)')
  await vi.advanceTimersByTimeAsync(1)
  expect(await result).toBe(0)
  expect(mocks.scrape.mock.calls[1][0]).toContain('IN (5001)')
  expect(mocks.upsert).not.toHaveBeenCalled()
})

it('保存失敗後の次回要求は再試行できる', async () => {
  mocks.missing.mockResolvedValue([1])
  mocks.scrape.mockResolvedValue([row(1)])
  mocks.upsert.mockRejectedValueOnce(new Error('保存失敗'))
  await expect(registerErogamescapeInformations()).rejects.toThrow('保存失敗')
  expect(mocks.apply).not.toHaveBeenCalled()
  expect(await registerErogamescapeInformations()).toBe(1)
})
