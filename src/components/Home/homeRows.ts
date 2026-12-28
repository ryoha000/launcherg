import type { Recommendation } from '@/lib/ratings'
import type { SidebarWorkItem } from '@/store/sidebarWorks'

// 一覧の日時は Rust の display_time でローカル時刻の YYYY-MM-DD HH:mm:ss に統一される。
function insertRecent(rows: SidebarWorkItem[], item: SidebarWorkItem, key: 'lastPlayAt' | 'registeredAt', limit: number) {
  const at = item[key]!
  if (rows.length === limit && rows[limit - 1][key]! >= at)
    return
  let index = rows.length
  while (index > 0 && rows[index - 1][key]! < at)
    index--
  rows.splice(index, 0, item)
  if (rows.length > limit)
    rows.pop()
}

export function homeCandidates(works: SidebarWorkItem[], initialImportThrough: string, now = Date.now()) {
  const played: SidebarWorkItem[] = []
  const added: SidebarWorkItem[] = []
  const cutoff = now - 30 * 86400000
  for (const work of works) {
    if (work.isHidden)
      continue
    if (work.lastPlayAt)
      insertRecent(played, work, 'lastPlayAt', 3)
    // 上段と重なる最大3本を除いても5本残せる分だけ保持する。
    if (work.registeredAt && work.registeredAt > initialImportThrough)
      insertRecent(added, work, 'registeredAt', 8)
  }
  return { played, added: added.filter(work => Date.parse(work.registeredAt!) >= cutoff) }
}

export function homeRecommendations(ranked: Recommendation[], added: SidebarWorkItem[], limit: number) {
  const picks: Recommendation[] = []
  const reasons = new Set<string>()
  for (const pick of ranked) {
    if (picks.length >= limit)
      break
    if (reasons.has(pick.reason.key) || added.some(work => work.id === pick.work.id))
      continue
    reasons.add(pick.reason.key)
    picks.push(pick)
  }
  return picks
}

export function rowCounts(width: number) {
  if (width >= 780)
    return { played: 3, added: 5 }
  if (width >= 610)
    return { played: 3, added: 4 }
  if (width >= 445)
    return { played: 2, added: 3 }
  if (width >= 290)
    return { played: 2, added: 2 }
  return { played: 1, added: 2 }
}

export function fitCovers(items: SidebarWorkItem[], width: number, maxHeight: number) {
  const ratios = items.map(({ thumbnail }) => thumbnail?.width && thumbnail.height ? thumbnail.width / thumbnail.height : 4 / 3)
  const available = Math.max(0, width - 12 * (items.length - 1))
  const height = Math.min(maxHeight, available / ratios.reduce((total, ratio) => total + ratio, 0))
  return items.map((work, i) => ({ work, width: Math.floor(height * ratios[i]), height }))
}
