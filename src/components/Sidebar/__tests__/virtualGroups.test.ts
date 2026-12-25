import { describe, expect, it } from 'vitest'
import { HEADER_HEIGHT, layoutGroups, visibleGroups, WORK_HEIGHT } from '@/components/Sidebar/virtualGroups'
import { visibleRows } from '@/components/UI/virtualRows'

function works(count: number) {
  return Array.from({ length: count }, (_, i) => ({ id: String(i), title: `作品${i}` }))
}

describe('大量の作品の表示範囲', () => {
  it.each([
    { count: 0, scrollTop: 1000, start: 0, end: 0 },
    { count: 1, scrollTop: -5, start: 0, end: 1 },
    { count: 10000, scrollTop: 0, start: 0, end: 15 },
    { count: 10000, scrollTop: 500 * WORK_HEIGHT, start: 495, end: 515 },
    { count: 10000, scrollTop: 500 * WORK_HEIGHT + 1, start: 495, end: 516 },
    { count: 30, scrollTop: 10000 * WORK_HEIGHT, start: 15, end: 30 },
  ])('固定高の表で $count 件を $scrollTop px までスクロールする', ({ count, scrollTop, start, end }) => {
    expect(visibleRows(count, WORK_HEIGHT, scrollTop, WORK_HEIGHT * 10)).toEqual({ start, end })
  })

  it('4万作品でも表示する行を先頭・中間・末尾に絞る', () => {
    const layout = layoutGroups([{ label: 'すべて', elements: works(40000) }], new Map())
    const viewport = WORK_HEIGHT * 10
    expect(layout.height).toBe(HEADER_HEIGHT + WORK_HEIGHT * 40000)
    for (const i of [0, 3456, 39990]) {
      const [current] = visibleGroups(layout, HEADER_HEIGHT + WORK_HEIGHT * i, viewport)
      expect(current.offset).toBe(Math.max(0, i - 5) * WORK_HEIGHT)
      expect(current.items.length).toBeLessThanOrEqual(20)
      const ids = new Set(current.items.map(work => work.id))
      for (let j = i; j < i + 10; j++)
        expect(ids.has(String(j))).toBe(true)
    }
  })

  it('グループの開閉で後続の見出し位置と全体の高さを更新する', () => {
    const groups = Array.from({ length: 1000 }, (_, i) => ({ label: `ブランド${i}`, elements: works(10) }))
    const open = new Map<string, boolean>()
    const closed = layoutGroups(groups, open)
    expect(closed.height).toBe(1000 * HEADER_HEIGHT)
    open.set('ブランド2', true)
    const expanded = layoutGroups(groups, open)
    expect(expanded.groups[3].top).toBe(3 * HEADER_HEIGHT + WORK_HEIGHT * 10)
    const middle = visibleGroups(expanded, 3 * HEADER_HEIGHT, 250)
    expect(middle.find(group => group.index === 2)?.items).toHaveLength(10)
    expect(middle.find(group => group.index === 1)?.items).toHaveLength(0)
    const end = visibleGroups(closed, expanded.height, 640)
    expect(end.at(-1)?.index).toBe(999)
    expect(end.length).toBeLessThan(30)
    expect(visibleGroups(layoutGroups([], open), expanded.height, 640)).toEqual([])
  })
})
