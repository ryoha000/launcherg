import { get } from 'svelte/store'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { ratingProfile } from '@/lib/data/queries/ratings'
import { recommendationCatalog, startRecommendationSync } from '@/lib/data/queries/recommendationCatalog'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { scrapeRecommendationCatalog } from '@/lib/scrape/scrapeRecommendationCatalog'

vi.mock('@/lib/scrape/scrapeRecommendationCatalog', () => ({ scrapeRecommendationCatalog: vi.fn() }))
vi.mock('@/lib/scrape/scrapeRatings', () => ({ scrapeRatings: vi.fn() }))

const profile = { username: '利用者', updated: 1, ratings: [], writers: [], writersIncomplete: false }
const rows = { scores: [['1:80:123']], series: [['2', '春シリーズ', '1:20200101,3:20210101']], povs: [['4', '青春', '1,3']] }
const scrape = vi.mocked(scrapeRecommendationCatalog)

function cacheWith(updated: number) {
  const cache = { match: vi.fn(async () => Response.json({ rows, updated })), put: vi.fn() }
  vi.stubGlobal('caches', { open: async () => cache })
  return cache
}

afterEach(() => {
  ratingProfile.set(null)
  recommendationCatalog.set({ status: 'loading' })
  queryClient.removeQueries({ queryKey: queryKeys.recommendationCatalog() })
  vi.unstubAllGlobals()
  vi.resetAllMocks()
})

describe('おすすめの公開統計の同期', () => {
  it('未連携では取得せず、連携後は1週間以内のキャッシュを使う', async () => {
    const cache = cacheWith(Date.now() - 86400000)
    const stop = startRecommendationSync()
    try {
      expect(cache.match).not.toHaveBeenCalled()
      ratingProfile.set(profile)
      await vi.waitFor(() => expect(get(recommendationCatalog).status).toBe('ready'))
      expect(get(recommendationCatalog).catalog?.scores.get(1)).toEqual({ median: 80, votes: 123 })
      expect(scrape).not.toHaveBeenCalled()
    }
    finally {
      stop()
    }
  })

  it('期限切れで通信に失敗しても前回の統計を残し、再同期で復旧する', async () => {
    const cache = cacheWith(Date.now() - 8 * 86400000)
    scrape.mockRejectedValueOnce(new Error('通信エラー')).mockResolvedValueOnce(rows)
    const stop = startRecommendationSync()
    try {
      ratingProfile.set(profile)
      await vi.waitFor(() => expect(get(recommendationCatalog).status).toBe('offline'))
      expect(get(recommendationCatalog).catalog?.povs.get(1)).toEqual([4])
      expect(cache.put).not.toHaveBeenCalled()
      ratingProfile.set({ ...profile, updated: 2 })
      await vi.waitFor(() => expect(get(recommendationCatalog).status).toBe('ready'))
      expect(cache.put).toHaveBeenCalledOnce()
    }
    finally {
      stop()
    }
  })
})
