import type { SidebarWorkItem, SidebarWorkItemsWithLabel } from '@/store/sidebarWorks'
import { scoreBand } from '@/lib/ratings'

export type SortOrder
  = `${(typeof SORT_ORDER_TYPES)[keyof typeof SORT_ORDER_TYPES]}-${(typeof SORT_ORDER_BY)[keyof typeof SORT_ORDER_BY]}`

export const SORT_LABELS: { [key in SortOrder]: string } = {
  'score-desc': '自分の点数が高い順',
  'score-asc': '自分の点数が低い順',
  'gamename-asc': 'タイトル(昇順)',
  'gamename-desc': 'タイトル(降順)',
  'sellyear-asc': '発売年(昇順)',
  'sellyear-desc': '発売年',
  'brandname-asc': 'ブランド名(昇順)',
  'brandname-desc': 'ブランド名(降順)',
  'install-asc': 'インストールした年(昇順)',
  'install-desc': 'インストールした年',
  'last_play-asc': '最後に起動した年(昇順)',
  'last_play-desc': '最後に起動した年',
  'registered-asc': '登録した年(昇順)',
  'registered-desc': '登録した年',
} as const

export const SORT_ORDER_TYPES = {
  SCORE: 'score',
  GAMENAME: 'gamename',
  SELLYEAR: 'sellyear',
  BRANDNAME: 'brandname',
  INSTALL: 'install',
  LAST_PLAY: 'last_play',
  REGISTERED: 'registered',
} as const
export const SORT_ORDER_BY = {
  ASC: 'asc',
  DESC: 'desc',
} as const

const NULL_DATE = '不明'

const compareJapanese = new Intl.Collator('ja').compare

function compareNames(a: string, b: string, aRuby?: string, bRuby?: string) {
  const aAscii = a.charCodeAt(0) < 128
  const bAscii = b.charCodeAt(0) < 128
  if (aAscii !== bAscii)
    return aAscii ? -1 : 1
  return aAscii ? a.localeCompare(b) : compareJapanese(aRuby ?? a, bRuby ?? b)
}

type DateKey = 'sellday' | 'installAt' | 'lastPlayAt' | 'registeredAt'

function groupByDateOrBrand(items: SidebarWorkItem[], key: DateKey | 'brandname', direction: number) {
  const groups = new Map<string, SidebarWorkItemsWithLabel>()
  const times = new Map<SidebarWorkItem, number>()
  for (const item of items) {
    const value = key === 'brandname' ? item.sellday : item[key]
    const date = value ? new Date(value) : null
    times.set(item, date?.getTime() ?? 0)
    let label = NULL_DATE
    switch (key) {
      case 'brandname':
        label = item.brandname ?? NULL_DATE
        break
      case 'sellday':
        label = value ? value.split('-', 1)[0] : NULL_DATE
        break
      case 'installAt':
      case 'lastPlayAt':
      case 'registeredAt':
        label = date ? String(date.getFullYear()) : NULL_DATE
        break
      default: {
        const _exhaustive: never = key
        return _exhaustive
      }
    }

    const group = groups.get(label)
    if (group)
      group.elements.push(item)
    else
      groups.set(label, { label, elements: [item] })
  }

  const result = Array.from(groups.values())
  result.sort((a, b) => {
    if (a.label === NULL_DATE || b.label === NULL_DATE)
      return Number(a.label === NULL_DATE) - Number(b.label === NULL_DATE)
    const diff = key === 'brandname'
      ? compareNames(a.label, b.label, a.elements[0].brandnameRuby, b.elements[0].brandnameRuby)
      : Date.parse(a.label) - Date.parse(b.label)
    return diff * direction
  })
  // ブランド内はブランドの並び順にかかわらず発売日昇順。
  const dateDirection = key === 'brandname' ? 1 : direction
  for (const group of result)
    group.elements.sort((a, b) => (times.get(a)! - times.get(b)!) * dateDirection)
  return result
}

// Query の構造共有を利用する。お気に入りや画像だけの変更では、従来の順序を維持して
// 差し替えのあるグループだけをコピーする。追加・削除やソートキーの変更時は並べ直す。
function replaceItems(groups: SidebarWorkItemsWithLabel[], previous: SidebarWorkItem[], items: SidebarWorkItem[]) {
  if (items.length !== previous.length)
    return
  const changes = new Map<SidebarWorkItem, SidebarWorkItem>()
  for (let i = 0; i < items.length; i++) {
    const a = previous[i]
    const b = items[i]
    if (a === b)
      continue
    if (a.myScore !== b.myScore || a.id !== b.id || a.title !== b.title || a.gamenameRuby !== b.gamenameRuby
      || a.brandname !== b.brandname || a.brandnameRuby !== b.brandnameRuby
      || a.sellday !== b.sellday || a.installAt !== b.installAt
      || a.lastPlayAt !== b.lastPlayAt || a.registeredAt !== b.registeredAt) {
      return
    }
    changes.set(a, b)
  }
  if (!changes.size)
    return groups
  return groups.map((group) => {
    let copy: SidebarWorkItem[] | undefined
    for (let i = 0; i < group.elements.length; i++) {
      const next = changes.get(group.elements[i])
      if (next) {
        copy ??= group.elements.slice()
        copy[i] = next
      }
    }
    return copy ? { label: group.label, elements: copy } : group
  })
}

export function createWorkSorter() {
  let previous: { order: SortOrder, items: SidebarWorkItem[], groups: SidebarWorkItemsWithLabel[] } | undefined
  return (items: SidebarWorkItem[], order: SortOrder) => {
    const updated = previous?.order === order && replaceItems(previous.groups, previous.items, items)
    const groups = updated || sort(items, order)
    previous = { order, items, groups }
    return groups
  }
}

export function sort(items: SidebarWorkItem[], order: SortOrder): SidebarWorkItemsWithLabel[] {
  const direction = order.endsWith('-asc') ? 1 : -1
  switch (order) {
    case 'score-asc':
    case 'score-desc': {
      const groups = new Map<string, SidebarWorkItem[]>()
      const sorted = [...items].sort((a, b) => a.myScore == null || b.myScore == null
        ? Number(a.myScore == null) - Number(b.myScore == null)
        : (a.myScore - b.myScore) * direction)
      for (const work of sorted) {
        const label = work.myScore == null ? '未評価' : scoreBand(work.myScore)
        const group = groups.get(label) ?? []
        group.push(work)
        groups.set(label, group)
      }
      return [...groups].map(([label, elements]) => ({ label, elements }))
    }
    case 'gamename-asc':
    case 'gamename-desc': {
      const elements = [...items].sort((a, b) =>
        compareNames(a.title, b.title, a.gamenameRuby, b.gamenameRuby) * direction)
      return [{ label: 'すべて', elements }]
    }
    case 'sellyear-asc':
    case 'sellyear-desc':
      return groupByDateOrBrand(items, 'sellday', direction)
    case 'brandname-asc':
    case 'brandname-desc':
      return groupByDateOrBrand(items, 'brandname', direction)
    case 'install-asc':
    case 'install-desc':
      return groupByDateOrBrand(items, 'installAt', direction)
    case 'last_play-asc':
    case 'last_play-desc':
      return groupByDateOrBrand(items, 'lastPlayAt', direction)
    case 'registered-asc':
    case 'registered-desc':
      return groupByDateOrBrand(items, 'registeredAt', direction)
    default: {
      const _exhaustive: never = order
      // 古いバージョンで保存された並び順の場合は元の順序を使う。
      return [{ label: 'すべて', elements: items }]
    }
  }
}
