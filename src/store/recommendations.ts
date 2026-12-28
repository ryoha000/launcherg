import type { RecommendationReason } from '@/lib/ratings'
import { derived } from 'svelte/store'
import { ratingProfile } from '@/lib/data/queries/ratings'
import { recommendationCatalog } from '@/lib/data/queries/recommendationCatalog'
import { recommend } from '@/lib/ratings'
import { ROUTE_REGISTRY } from '@/router/const'
import { sidebarWorks } from '@/store/sidebarWorks'
import { buildPath } from '@/store/tabs/schema'

export const recommendations = derived([ratingProfile, sidebarWorks, recommendationCatalog], ([profile, works, data]) =>
  profile ? { ...recommend(profile, works, data.catalog), status: data.status, hasCatalog: !!data.catalog } : null)

export type RecommendationMode = 'おすすめ順' | RecommendationReason['kind']

export function recommendationHref(mode: RecommendationMode = 'おすすめ順', key = '', detail = '') {
  const path = buildPath(ROUTE_REGISTRY.find(r => r.kind === 'recommendations')!)
  const params = new URLSearchParams()
  if (mode !== 'おすすめ順')
    params.set('mode', mode)
  if (key)
    params.set('reason', key)
  if (detail)
    params.set('detail', detail)
  return params.size ? `${path}?${params}` : path
}
