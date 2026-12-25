import type { SidebarWorkItemsWithLabel } from '@/store/sidebarWorks'
import { lowerBound, visibleRows } from '@/components/UI/virtualRows'

export const HEADER_HEIGHT = 40
export const WORK_HEIGHT = 56

export function layoutGroups(works: SidebarWorkItemsWithLabel[], open: ReadonlyMap<string, boolean>) {
  let height = 0
  const groups = works.map(({ label, elements }, index) => {
    const expanded = open.get(label) ?? works.length === 1
    const top = height
    height += HEADER_HEIGHT + (expanded ? elements.length * WORK_HEIGHT : 0)
    return { label, elements, index, expanded, top, bottom: height }
  })
  return { groups, height }
}

export function visibleGroups(layout: ReturnType<typeof layoutGroups>, scrollTop: number, viewport: number) {
  const { groups, height } = layout
  const top = Math.max(0, Math.min(scrollTop, height - viewport))
  const buffer = WORK_HEIGHT * 5
  const start = lowerBound(groups, group => group.bottom > top - buffer)
  const end = lowerBound(groups, group => group.top >= top + viewport + buffer)
  return groups.slice(start, end).map((group) => {
    const rows = visibleRows(
      group.expanded ? group.elements.length : 0,
      WORK_HEIGHT,
      top - group.top - HEADER_HEIGHT,
      viewport,
    )
    return { ...group, offset: rows.start * WORK_HEIGHT, items: group.elements.slice(rows.start, rows.end) }
  })
}
