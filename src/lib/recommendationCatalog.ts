import type { CatalogRows } from './scrape/scrapeRecommendationCatalog'

export interface Series {
  id: number
  name: string
  dates: Map<number, number>
}

export interface RecommendationCatalog {
  scores: Map<number, { median: number, votes: number }>
  series: Map<number, Series[]>
  povs: Map<number, number[]>
  labels: Map<number, string>
  povFrequency: Map<number, number>
}

function append<T>(map: Map<number, T[]>, id: number, value: T) {
  const entries = map.get(id) ?? []
  entries.push(value)
  map.set(id, entries)
}

export function indexCatalog(rows: CatalogRows): RecommendationCatalog {
  const scores: RecommendationCatalog['scores'] = new Map()
  const series = new Map<number, Series[]>()
  const labels = new Map<number, string>()
  const povs = new Map<number, number[]>()
  for (const [block] of rows.scores) {
    for (const item of block.split(',')) {
      const [id, median, votes] = item.split(':').map(Number)
      if (id > 0 && median >= 0 && median <= 100 && votes > 0)
        scores.set(id, { median, votes })
    }
  }
  for (const [id, name, games] of rows.series) {
    const dates = new Map<number, number>()
    for (const value of games.split(',')) {
      const [game, date] = value.split(':').map(Number)
      if (game > 0 && date > 0)
        dates.set(game, date)
    }
    const entry = { id: +id, name, dates }
    for (const game of dates.keys())
      append(series, game, entry)
  }
  for (const [id, label, games] of rows.povs) {
    if (/ダメ|駄目|一般人に勧めない|初心者向け|環境周りが快適/.test(label))
      continue
    labels.set(+id, label)
    for (const game of games.split(',').map(Number)) {
      if (game > 0)
        append(povs, game, +id)
    }
  }
  if (!scores.size || !series.size || !povs.size)
    throw new Error('おすすめ用の作品情報を取得できませんでした。')
  // POVが少数しか登録されていない作品で、頻出タグの割合が薄まるのを避ける。
  const counts = new Map<number, number>()
  let total = 0
  for (const tags of povs.values()) {
    if (tags.length < 3)
      continue
    total++
    for (const tag of tags)
      counts.set(tag, (counts.get(tag) ?? 0) + 1)
  }
  const povFrequency = new Map([...counts].map(([id, count]) => [id, count / total]))
  return { scores, series, povs, labels, povFrequency }
}
