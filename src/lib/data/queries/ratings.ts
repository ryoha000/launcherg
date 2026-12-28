import type { RatingProfile } from '@/lib/ratings'
import { derived, get, writable } from 'svelte/store'
import { commandGetGameCacheById } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { scrapeRatings } from '@/lib/scrape/scrapeRatings'

const storageKey = 'erogamescape-ratings-v1'
const day = 86_400_000

function readProfile(): RatingProfile | null {
  try {
    const value = JSON.parse(localStorage.getItem(storageKey) ?? 'null')
    if (value?.username && Array.isArray(value.ratings) && Array.isArray(value.writers))
      return value
  }
  catch {}
  return null
}

export const ratingProfile = writable<RatingProfile | null>(readProfile())
export const ratingsById = derived(ratingProfile, profile => new Map(profile?.ratings.map(r => [r.id, r])))
export const syncingRatings = writable(false)
export const ratingError = writable('')

export async function syncRatings(username: string) {
  if (get(syncingRatings))
    return
  const name = username.trim()
  syncingRatings.set(true)
  ratingError.set('')
  const key = queryKeys.ratings(name)
  try {
    const profile = await queryClient.fetchQuery({
      queryKey: key,
      queryFn: () => scrapeRatings(name),
      retry: false,
      networkMode: 'always',
      staleTime: 0,
    })
    try {
      localStorage.setItem(storageKey, JSON.stringify(profile))
    }
    catch {
      throw new Error('端末に評価を保存できませんでした。空き容量を確認してください。')
    }
    ratingProfile.set(profile)
  }
  catch (error) {
    ratingError.set(error instanceof Error ? error.message : '同期に失敗しました。接続を確認してください。')
  }
  finally {
    queryClient.removeQueries({ queryKey: key })
    syncingRatings.set(false)
  }
}

export function startRatingSync() {
  function refresh() {
    const profile = get(ratingProfile)
    if (!profile)
      return
    // 旧版のキャッシュには高評価のシナリオ担当しか含まれていない。
    const known = new Set(profile.writers.map(w => w.id))
    const needsWriters = !profile.writersIncomplete && profile.ratings.some(r => r.writers.some(id => !known.has(id)))
    if (needsWriters || Date.now() - profile.updated >= day)
      void syncRatings(profile.username)
  }
  refresh()
  const timer = setInterval(refresh, 3_600_000)
  return () => clearInterval(timer)
}

export function unlinkRatings() {
  if (get(syncingRatings))
    return
  localStorage.removeItem(storageKey)
  ratingProfile.set(null)
  ratingError.set('')
}

export async function fetchCatalogCover(id: number) {
  const item = await queryClient.fetchQuery({
    queryKey: queryKeys.catalogCover(id),
    queryFn: () => commandGetGameCacheById(id),
    staleTime: day,
    networkMode: 'always',
  })
  return item?.thumbnailUrl?.startsWith('https://') ? item.thumbnailUrl : ''
}
