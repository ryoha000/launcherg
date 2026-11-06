import type { DmmApiExtractedGame, DmmSetDetailResponse } from '../src/api'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { getCachedPackChildren, setCachedPackChildren } from '../src/cache'
import { processPacks } from '../src/orchestrator'

const pack: DmmApiExtractedGame = {
  storeId: 'cveaa_0113pack',
  category: 'digital',
  subcategory: 'pcgame',
  title: 'セット',
  imageUrl: '',
  isPack: true,
}
const key = `dmm:pack:children:${pack.storeId}`
const child = { storeId: 'cveaa_0041', category: 'digital', subcategory: 'pcgame', title: '収録作品', imageUrl: '' }
const get = vi.fn()
const set = vi.fn()
const fetchMock = vi.fn()

beforeEach(() => {
  vi.useFakeTimers()
  get.mockReset().mockResolvedValue({})
  set.mockReset().mockResolvedValue(undefined)
  fetchMock.mockReset()
  vi.stubGlobal('chrome', { storage: { local: { get, set } } })
  vi.stubGlobal('fetch', fetchMock)
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('dMM セット展開', () => {
  it('古い空キャッシュを再取得し子作品の購入元を保持する', async () => {
    get.mockResolvedValue({ [key]: { children: [] } })
    fetchMock.mockResolvedValue({ ok: true, json: async () => ({ error: null, body: { childProducts: [
      { product: { productId: child.storeId, title: child.title, floor: 'Apcgame' } },
    ] } }) })

    expect(await getCachedPackChildren(pack.storeId)).toBeNull()
    const result = processPacks([pack])
    await vi.runAllTimersAsync()

    await expect(result).resolves.toEqual([{ ...child, parentPack: {
      storeId: pack.storeId,
      category: pack.category,
      subcategory: pack.subcategory,
    } }])
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(new URL(fetchMock.mock.calls[0][0]).searchParams.get('productId')).toBe(pack.storeId)
    expect(set).toHaveBeenCalledWith({ [key]: { children: [child] } })
  })

  it('保存済みの子作品があれば再取得せず親キーを付与する', async () => {
    get.mockResolvedValue({ [key]: { children: [child] } })
    await expect(processPacks([pack])).resolves.toEqual([{ ...child, parentPack: {
      storeId: pack.storeId,
      category: pack.category,
      subcategory: pack.subcategory,
    } }])
    expect(fetchMock).not.toHaveBeenCalled()
  })

  it.each<DmmSetDetailResponse>([
    { error: 'API error' },
    { error: null, body: null },
    { error: null, body: { childProducts: [] } },
    { error: null, body: { childProducts: [{ product: { title: 'IDなし' } }] } },
  ])('取得失敗や空の収録作品を成功扱いせずキャッシュしない: %j', async (response) => {
    fetchMock.mockResolvedValue({ ok: true, json: async () => response })
    await expect(processPacks([pack])).rejects.toThrow(pack.storeId)
    expect(set).not.toHaveBeenCalled()
  })

  it('空の子作品リストを保存しない', async () => {
    await setCachedPackChildren(pack.storeId, [])
    expect(set).not.toHaveBeenCalled()
  })
})
