import { afterEach, expect, it, vi } from 'vitest'
import { createLocalStorageCache } from '@/lib/utils'

function mockStorage() {
  const storage = { getItem: vi.fn(), setItem: vi.fn() }
  vi.stubGlobal('localStorage', storage)
  return storage
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

it('最初の参照までストレージを読まず、有効期間内は復元した値を使う', async () => {
  const storage = mockStorage()
  const fetch = vi.fn().mockResolvedValue('new')
  vi.useFakeTimers()
  storage.getItem.mockReturnValue(JSON.stringify({ 1: { createdAt: Date.now(), value: 'saved' } }))
  const get = createLocalStorageCache('works', fetch, 1000)
  expect(storage.getItem).not.toHaveBeenCalled()
  expect(await get(1)).toBe('saved')
  expect(await get(1)).toBe('saved')
  expect(fetch).not.toHaveBeenCalled()
  vi.advanceTimersByTime(1001)
  expect(await get(1)).toBe('new')
  expect(storage.getItem).toHaveBeenCalledTimes(1)
  expect(storage.setItem).toHaveBeenCalledTimes(1)
})

it('同時要求はキーごとにまとめ、取得失敗後は再試行できる', async () => {
  const storage = mockStorage()
  const fetch = vi.fn().mockRejectedValueOnce(new Error('timeout')).mockImplementation(async (id: number) => id)
  const get = createLocalStorageCache('works', fetch)
  await expect(Promise.all([get(1), get(1)])).rejects.toThrow('timeout')
  expect(fetch).toHaveBeenCalledTimes(1)
  expect(await Promise.all([get(1), get(1), get(2)])).toEqual([1, 1, 2])
  expect(fetch).toHaveBeenCalledTimes(3)
  expect(storage.setItem).toHaveBeenCalledTimes(2)
})
