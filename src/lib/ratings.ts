import type { RecommendationCatalog } from './recommendationCatalog'

import type { WorkListItemVm } from '@/lib/command'
import { diversify, isExtra, mean, personalOffset, povSignals, seriesSignals, titleKey } from './recommendationSignals'

export interface Rating {
  id: number
  title: string
  brand: string
  score: number
  median: number | null
  date: string
  comment: string
  writers: number[]
}

export interface Writer {
  id: number
  name: string
  games: number[]
}

export interface RatingProfile {
  username: string
  updated: number
  ratings: Rating[]
  writers: Writer[]
  writersIncomplete: boolean
}

export const ratingOrders = ['点数順', '登録日順', '年別', '中央値との差順'] as const
export type RatingOrder = typeof ratingOrders[number]

export function scoreBand(score: number) {
  const floor = Math.floor(score / 5) * 5
  return score === 100 ? '100点' : `${floor}〜${floor + 4}点`
}

export function difference(r: Rating) {
  return r.median === null ? null : r.score - r.median
}

export function groupRatings(ratings: Rating[], order: RatingOrder) {
  const groups = new Map<string, Rating[]>()
  const byScore = (a: Rating, b: Rating) => b.score - a.score || b.date.localeCompare(a.date)
  const byYear = (r: Rating) => r.date.slice(0, 4)
  function arrange() {
    switch (order) {
      case '点数順':
        return { sort: byScore, label: (r: Rating) => scoreBand(r.score) }
      case '登録日順':
        return { sort: (a: Rating, b: Rating) => b.date.localeCompare(a.date) || byScore(a, b), label: (r: Rating) => r.date.slice(0, 7).replace('-', '年') + (r.date ? '月' : '日付不明') }
      case '年別':
        return { sort: (a: Rating, b: Rating) => byYear(b).localeCompare(byYear(a)) || byScore(a, b), label: (r: Rating) => r.date ? `${byYear(r)}年` : '日付不明' }
      case '中央値との差順':
        return { sort: (a: Rating, b: Rating) => (difference(b) ?? -101) - (difference(a) ?? -101) || byScore(a, b), label: (r: Rating) => r.median === null ? '中央値なし' : r.score > r.median ? '中央値より高く評価' : '中央値と同じ・以下' }
      default: {
        const _exhaustive: never = order
        return _exhaustive
      }
    }
  }
  const { label, sort } = arrange()
  for (const r of [...ratings].sort(sort)) {
    const key = label(r)
    const group = groups.get(key)
    if (group)
      group.push(r)
    else
      groups.set(key, [r])
  }
  return [...groups]
}

export function visibleRatings(ratings: Rating[], works: WorkListItemVm[]) {
  const hidden = new Set(works.filter(w => w.isHidden).map(w => w.erogamescapeId))
  return ratings.filter(r => !hidden.has(r.id))
}

interface Preference {
  count: number
  sum: number
}

interface RatedPreference extends Preference {
  ratings: Rating[]
}

function accumulate<K>(stats: Map<K, RatedPreference>, key: K, rating: Rating) {
  const value: RatedPreference = stats.get(key) ?? { count: 0, sum: 0, ratings: [] }
  value.count++
  value.sum += rating.score
  value.ratings.push(rating)
  stats.set(key, value)
}

export function preferences(ratings: Rating[]) {
  const brands = new Map<string, RatedPreference>()
  const writers = new Map<number, RatedPreference>()
  const average = ratings.reduce((sum, r) => sum + r.score, 0) / (ratings.length || 1)
  for (const rating of ratings) {
    if (rating.brand)
      accumulate(brands, rating.brand, rating)
    for (const writer of rating.writers)
      accumulate(writers, writer, rating)
  }
  // 1本だけの高得点に偏らないよう、本人の平均点2本分で補正する。
  const weight = (p: Preference) => (p.sum + 2 * average) / (p.count + 2)
  const threshold = Math.max(60, Math.min(85, average))
  const favorite = (p: Preference) => p.sum / p.count >= threshold
  return { brands, writers, favorite, weight, threshold }
}

export interface RecommendationReason {
  key: string
  kind: 'ブランド別' | 'シナリオ担当別' | '好きな作品に似ている' | '好みに合うPOV' | '未開拓のブランド' | '好きなシリーズの続き' | '積んでいる名作'
  label: string
  weight: number
  count: number
  average: number
  ratings: Rating[]
}

export interface Recommendation {
  work: WorkListItemVm
  reason: RecommendationReason
  matches: RecommendationReason[]
  rank: number
  score?: { median: number, votes: number }
  sharedPovs?: string[]
  waiting?: boolean
}

export function recommend(profile: RatingProfile, works: WorkListItemVm[], catalog?: RecommendationCatalog) {
  const ratings = visibleRatings(profile.ratings, works)
  const { brands, writers, favorite, weight, threshold } = preferences(ratings)
  const candidates: Recommendation[] = []
  const personal = new Set<Recommendation>()
  if (!ratings.length)
    return { picks: candidates, threshold }

  const baseline = mean(ratings)
  const povFor = catalog && povSignals(catalog, ratings, threshold)
  const seriesFor = catalog && seriesSignals(catalog, ratings, works, threshold)
  const excluded = new Set(profile.ratings.map(r => r.id))
  const titles = new Set(profile.ratings.map(r => titleKey(r.title, r.brand)))
  for (const work of works) {
    if (work.lastPlayAt || work.isHidden) {
      if (work.erogamescapeId)
        excluded.add(work.erogamescapeId)
      titles.add(titleKey(work.title, work.brandname))
    }
  }
  const byGame = new Map<number, Writer[]>()
  for (const writer of profile.writers) {
    for (const id of writer.games) {
      const list = byGame.get(id) ?? []
      list.push(writer)
      byGame.set(id, list)
    }
  }
  const reasons = new Map<string, RecommendationReason>()
  for (const work of works) {
    const id = work.erogamescapeId
    const title = titleKey(work.title, work.brandname)
    if (!id || excluded.has(id) || (title && titles.has(title)) || isExtra(work.title))
      continue
    const matches: RecommendationReason[] = []
    const series = seriesFor?.(id, work.title)
    const history = new Set(series?.history)
    const pov = povFor?.(id)
    const score = catalog?.scores.get(id)
    function add(kind: RecommendationReason['kind'], key: string, label: string, rows: Rating[], priority: number) {
      let reason = reasons.get(key)
      if (!reason) {
        reason = {
          key,
          kind,
          label,
          weight: priority,
          count: rows.length,
          average: rows.length ? Math.round(mean(rows)) : 0,
          ratings: [...rows].sort((a, b) => b.score - a.score),
        }
        reasons.set(key, reason)
      }
      matches.push(reason)
    }
    function match(kind: RecommendationReason['kind'], key: string, label: string, stats?: RatedPreference) {
      if (!stats)
        return
      for (const r of stats.ratings)
        history.add(r)
      if (favorite(stats))
        add(kind, key, label, stats.ratings, weight(stats))
    }
    const brand = work.brandname
    if (brand)
      match('ブランド別', `brand:${brand}`, brand, brands.get(brand))
    for (const writer of byGame.get(id) ?? [])
      match('シナリオ担当別', `writer:${writer.id}`, `脚本・${writer.name}`, writers.get(writer.id))
    if (series && !series.avoid && !series.waiting) {
      for (const { group, related } of series.sequels)
        add('好きなシリーズの続き', `series:${group.id}`, group.name, related, mean(related) + 8)
    }
    const similar = pov?.similar
    if (similar)
      add('好きな作品に似ている', `similar:${similar.rating.id}`, `類似・${similar.rating.title}`, [similar.rating], similar.rating.score - 5)
    for (const tag of pov?.favorites ?? [])
      add('好みに合うPOV', `pov:${tag.id}`, `POV・${catalog!.labels.get(tag.id)}`, tag.rows, baseline + tag.priority)

    const offset = personalOffset(history, baseline)
    // 少数票の中央値は72点に寄せる。票数に比例した人気順にはしない。
    const quality = score ? 72 + (score.median - 72) * score.votes / (score.votes + 8) : 72
    const rank = quality + offset + (series?.adjustment ?? 0) + (pov?.adjustment ?? 0)
    if (series?.avoid || (score && rank < 72))
      continue
    if (score && !series?.waiting) {
      if (score.median >= 80 && score.votes >= 50 && rank >= 77)
        add('積んでいる名作', 'classic', '積んでいる名作', [], 1)
      if (brand && !brands.has(brand) && score.votes >= 10 && rank >= 76)
        add('未開拓のブランド', `new:${brand}`, `未開拓・${brand}`, [], 2)
    }
    const reason = matches.sort((a, b) => b.weight - a.weight)[0]
    if (reason) {
      const sharedPovs = similar?.shared.map(tag => catalog!.labels.get(tag)!)
      const pick = {
        work,
        reason,
        matches,
        score,
        sharedPovs,
        waiting: series?.waiting,
        rank: catalog ? rank : reason.weight,
      }
      candidates.push(pick)
      // 評判が控えめでも、過去の採点とPOVが支持する作品を発見候補にする。
      if (score && score.median < 80 && score.votes >= 10 && !series?.waiting
        && offset > 0 && rank - quality >= 3 && (history.size >= 2 || similar)) {
        personal.add(pick)
      }
    }
  }
  candidates.sort((a, b) => b.rank - a.rank || (b.score?.votes ?? 0) - (a.score?.votes ?? 0)
    || b.reason.count - a.reason.count || a.work.erogamescapeId! - b.work.erogamescapeId!)
  // 同名の別版も、最も根拠の強い一つだけを残す。
  const picks = candidates.filter(({ work }) => {
    const title = titleKey(work.title, work.brandname)
    if ((title && titles.has(title)) || excluded.has(work.erogamescapeId!))
      return false
    titles.add(title)
    excluded.add(work.erogamescapeId!)
    return true
  })
  return { picks: catalog ? diversify(picks, catalog, personal) : picks, threshold }
}

// 分類内では複数の理由に該当しても1作品1枚。絞り込み済みの理由は各カードで繰り返さない。
export function recommendationCards(picks: Recommendation[], mode: RecommendationReason['kind'] | 'おすすめ順', key = '') {
  return picks.flatMap((pick) => {
    const reason = mode === 'おすすめ順' ? pick.reason : pick.matches.find(r => r.kind === mode && (!key || key === r.key))
    if (!reason)
      return []
    return [{ pick, reason: key ? pick.matches.find(r => r.key !== key) : reason }]
  })
}

export function groupRecommendations(picks: Recommendation[], kind: RecommendationReason['kind']) {
  const groups = new Map<string, { reason: RecommendationReason, picks: Recommendation[] }>()
  for (const pick of picks) {
    for (const reason of pick.matches) {
      if (reason.kind !== kind)
        continue
      const group = groups.get(reason.key)
      if (group)
        group.picks.push(pick)
      else
        groups.set(reason.key, { reason, picks: [pick] })
    }
  }
  return [...groups.values()].sort((a, b) => b.reason.weight - a.reason.weight || b.reason.count - a.reason.count)
}
