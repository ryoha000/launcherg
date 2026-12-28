import type { RecommendationCatalog } from '@/lib/recommendationCatalog'
import type { CatalogRows } from '@/lib/scrape/scrapeRecommendationCatalog'
import { writable } from 'svelte/store'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { indexCatalog } from '@/lib/recommendationCatalog'
import { scrapeRecommendationCatalog } from '@/lib/scrape/scrapeRecommendationCatalog'
import { ratingProfile } from './ratings'

const week = 7 * 86400000
const cacheKey = '/recommendation-catalog-v1'
interface CatalogState {
  catalog?: RecommendationCatalog
  status: 'loading' | 'ready' | 'offline'
}

async function loadCatalog(): Promise<CatalogState> {
  let cached: RecommendationCatalog | undefined
  try {
    const cache = await caches.open('launcherg')
    const response = await cache.match(cacheKey)
    if (response) {
      const { rows, updated }: { rows: CatalogRows, updated: number } = await response.json()
      cached = indexCatalog(rows)
      if (Date.now() - updated < week)
        return { catalog: cached, status: 'ready' }
    }
  }
  catch { /* キャッシュが使えない環境でも同期する */ }
  try {
    const rows = await scrapeRecommendationCatalog()
    const catalog = indexCatalog(rows)
    try {
      const cache = await caches.open('launcherg')
      await cache.put(cacheKey, Response.json({ updated: Date.now(), rows }))
    }
    catch { /* 保存できない場合も今回取得した情報を使う */ }
    return { catalog, status: 'ready' }
  }
  catch {
    return { catalog: cached, status: 'offline' }
  }
}

export const recommendationCatalog = writable<CatalogState>({ status: 'loading' })

// 画面を切り替えても取得中のリクエストと集計済みの索引を再利用する。
export function startRecommendationSync() {
  let generation = 0
  const stop = ratingProfile.subscribe((profile) => {
    const current = ++generation
    if (!profile) {
      recommendationCatalog.set({ status: 'loading' })
      return
    }
    const queryKey = queryKeys.recommendationCatalog()
    const previous = queryClient.getQueryData<CatalogState>(queryKey)
    if (previous)
      recommendationCatalog.set(previous)
    void queryClient.fetchQuery({
      queryKey,
      queryFn: loadCatalog,
      networkMode: 'always',
      staleTime: previous?.status === 'offline' ? 0 : 3600000,
    }).then((result) => {
      if (generation === current)
        recommendationCatalog.set(result)
    })
  })
  return () => {
    generation++
    stop()
  }
}
