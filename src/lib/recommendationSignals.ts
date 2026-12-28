import type { WorkListItemVm } from './command'
import type { Rating, Recommendation } from './ratings'
import type { RecommendationCatalog } from './recommendationCatalog'

export function titleKey(title: string, brand?: string) {
  if (!brand)
    return ''
  const normalize = (text: string) => text.normalize('NFKC').toLowerCase().replace(/\s+/g, '')
  const base = normalize(title).replace(/[(【[]?(?:ダウンロード版|パッケージ版|通常版|初回限定版|廉価版|新装版|普及版|dl版)[)】\]]?$/, '')
  return `${normalize(brand)}/${base}`
}

export const isExtra = (title: string) => /(?:パッチ|体験版|デジタルアーカイブ|サウンドトラック|設定資料集|特典ディスク|壁紙集|ボイス集|追加データ)(?:$|[\s】)）])/.test(title.normalize('NFKC'))

export function mean(ratings: Rating[]) {
  return ratings.reduce((sum, r) => sum + r.score, 0) / ratings.length
}

// 同じ過去作がブランド、脚本、シリーズで重なっても差分は一度だけ集計する。
export function personalOffset(history: Set<Rating>, baseline: number) {
  let sum = 0
  for (const r of history) {
    const delta = r.score - (r.median ?? baseline)
    // 極端な1件でブランド全体の順位が決まらないようにする。
    sum += Math.max(-25, Math.min(25, delta))
  }
  return sum / (history.size + 3)
}

export function seriesSignals(catalog: RecommendationCatalog, ratings: Rating[], works: WorkListItemVm[], threshold: number) {
  const played = new Set(ratings.map(r => r.id))
  const pending = new Set<number>()
  for (const w of works) {
    if (!w.isHidden && w.erogamescapeId && !isExtra(w.title)) {
      if (w.lastPlayAt)
        played.add(w.erogamescapeId)
      else
        pending.add(w.erogamescapeId)
    }
  }
  return (id: number, title: string) => {
    const history = new Set<Rating>()
    const sequels = []
    let waiting = false
    for (const group of catalog.series.get(id) ?? []) {
      const date = group.dates.get(id)!
      const related = ratings.filter(r => group.dates.has(r.id))
      for (const r of related)
        history.add(r)
      const prior = related.filter(r => group.dates.get(r.id)! < date)
      if (prior.length && mean(prior) >= threshold && mean(related) >= threshold)
        sequels.push({ group, related })
      const earlier = [...group.dates].filter(([, day]) => day < date)
      if (!earlier.some(([game]) => played.has(game)) && earlier.some(([game]) => pending.has(game)))
        waiting = true
    }
    const fanDisc = /ファンディスク|アフターストーリー|\bFD\b/i.test(title.normalize('NFKC'))
    const avoid = [...history].some(r => r.score < threshold
      && /シリーズ.{0,24}(?:合わな|合ってな|向いてな|苦手|買わな|もういい)/u.test(r.comment))
    const affinity = history.size ? mean([...history]) - threshold : 0
    const adjustment = Math.max(-10, Math.min(6, affinity * 0.6))
      - (waiting ? 12 : fanDisc && !history.size ? 6 : 0)
    return { history, sequels, adjustment, waiting, avoid }
  }
}

// 1つの特徴が珍しいだけで類似とせず、共通する特徴の組み合わせを評価する。
// Σ(i<j) wi・wj を逐次加算し、全ペアを列挙せずに類似度を計算する。
function pairWeight(tags: number[], weights: Map<number, number>) {
  let sum = 0
  let pairs = 0
  for (const tag of tags) {
    const w = weights.get(tag)!
    pairs += w * sum
    sum += w
  }
  return pairs
}

export function povSignals(catalog: RecommendationCatalog, ratings: Rating[], threshold: number) {
  const byTag = new Map<number, Rating[]>()
  const tagged = ratings.map(rating => ({ rating, tags: catalog.povs.get(rating.id) ?? [] }))
    .filter(({ tags }) => tags.length > 0)
  const baseline = mean(ratings)
  const typicalDelta = ratings.reduce((sum, r) => sum + r.score - (r.median ?? baseline), 0) / ratings.length
  for (const { rating, tags } of tagged) {
    for (const tag of tags) {
      const rows = byTag.get(tag) ?? []
      rows.push(rating)
      byTag.set(tag, rows)
    }
  }

  // 本人の評価履歴で頻出するPOVを弱める。履歴が少ないときは公開統計20本分で補う。
  const weights = new Map<number, number>()
  for (const tag of catalog.labels.keys()) {
    const frequency = ((byTag.get(tag)?.length ?? 0) + 20 * (catalog.povFrequency.get(tag) ?? 0)) / (tagged.length + 20)
    weights.set(tag, frequency > 0 ? Math.max(0.25, Math.min(2.5, -Math.log(frequency))) : 2.5)
  }
  const sources = tagged.filter(source => source.tags.length >= 3).map(source => ({ ...source, norm: pairWeight(source.tags, weights) }))
  const signals = new Map([...byTag].map(([id, rows]) => {
    const sum = rows.reduce((total, r) => total + r.score - (r.median ?? baseline) - typicalDelta, 0)
    const affinity = (sum + (mean(rows) - baseline) * rows.length) / (2 * (rows.length + 4))
    const weight = weights.get(id)!
    return [id, { id, rows, affinity, weight, priority: affinity * weight }]
  }))
  return (id: number) => {
    const tags = catalog.povs.get(id) ?? []
    const matches = tags.flatMap(tag => signals.get(tag) ?? []).filter(s => s.rows.length >= 2)
    const favorites = matches.filter(s => s.affinity > 0.5 && mean(s.rows) >= threshold)
      .sort((a, b) => b.priority - a.priority)
    const norm = pairWeight(tags, weights)
    let similar: { rating: Rating, similarity: number, shared: number[] } | undefined
    if (tags.length >= 3) {
      const present = new Set(tags)
      for (const source of sources) {
        const shared = source.tags.filter(tag => present.has(tag))
        if (shared.length < 3)
          continue
        // 共通ペアの重みを両作の全ペアで正規化し、単一タグの類似度と同じ尺度に戻す。
        const similarity = Math.sqrt(pairWeight(shared, weights) / Math.sqrt(norm * source.norm))
        if (similarity >= 0.5 && (!similar || similarity > similar.similarity))
          similar = { rating: source.rating, similarity, shared }
      }
    }
    const tagScore = matches.reduce((sum, s) => sum + s.priority, 0)
      / (matches.reduce((sum, s) => sum + s.weight, 0) + 2)
    const nearScore = similar ? (similar.rating.score - baseline) * similar.similarity / 5 : 0
    if (similar)
      similar.shared.sort((a, b) => weights.get(b)! - weights.get(a)!)
    return {
      favorites: favorites.slice(0, 2),
      similar: similar && similar.rating.score >= Math.max(80, threshold) ? similar : undefined,
      adjustment: Math.max(-4, Math.min(4, tagScore + nearScore)),
    }
  }
}

// おすすめ順の先頭だけを調整する。一覧からは削除せず、同じシリーズしかない場合は元の順に戻す。
export function diversify(picks: Recommendation[], catalog: RecommendationCatalog, personal: Set<Recommendation>) {
  const remaining = picks.slice()
  const result: Recommendation[] = []
  const lastSeen = new Map<number, number>()
  const promotedBrands = new Set<string>()
  const groups = (pick: Recommendation) => catalog.series.get(pick.work.erogamescapeId!) ?? []

  for (let i = 0; i < 20 && remaining.length; i++) {
    const spaced = (pick: Recommendation) => groups(pick).every(group => i - (lastSeen.get(group.id) ?? -Infinity) >= 8)
    const previous = result.at(-1)?.matches.find(r => r.kind === '好きな作品に似ている')?.key
    const varied = (pick: Recommendation) => spaced(pick) && (!previous || !pick.matches.some(r => r.key === previous))
    const best = remaining.find(varied) ?? remaining.find(spaced) ?? remaining[0]
    let next = best
    // 8本に1本は、通常の上位候補と5点差以内で個人の好みが強く表れたものを優先する。
    if ((i + 1) % 8 === 0 && !personal.has(best)) {
      const alternative = remaining.find(pick => personal.has(pick) && pick.rank >= best.rank - 5
        && varied(pick) && !promotedBrands.has(pick.work.brandname ?? ''))
      if (alternative)
        next = alternative
    }
    if (personal.has(next) && next.work.brandname)
      promotedBrands.add(next.work.brandname)
    for (const group of groups(next))
      lastSeen.set(group.id, i)
    result.push(next)
    remaining.splice(remaining.indexOf(next), 1)
  }
  return result.concat(remaining)
}
