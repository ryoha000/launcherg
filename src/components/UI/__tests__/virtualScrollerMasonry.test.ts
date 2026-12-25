import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { readable, writable } from 'svelte/store'
import { expect, it, vi } from 'vitest'
import { useVirtualScrollerMasonry } from '@/components/UI/virtualScrollerMasonry'

it('ホームを離れた後は検索結果が変わっても以前の一覧の高さを更新しない', () => {
  const items = writable<SidebarWorkItem[]>([{ id: '1', title: 'Alpha' }])
  const setHeight = vi.fn()
  const { visibleLayouts } = useVirtualScrollerMasonry(items, setHeight, readable(800), readable(0), readable(600))
  const leave = visibleLayouts.subscribe(() => {})
  expect(setHeight).toHaveBeenCalledWith(128)
  leave()
  setHeight.mockClear()
  items.set([])
  expect(setHeight).not.toHaveBeenCalled()
  const leaveAgain = visibleLayouts.subscribe(() => {})
  expect(setHeight).toHaveBeenCalledWith(0)
  leaveAgain()
})

it('末尾を過ぎた短い列の全件描画を防ぎ、同じ表示範囲では通知しない', () => {
  const items = Array.from({ length: 10000 }, (_, i) => ({ id: String(i), title: String(i) }))
  const top = writable(0)
  const height = vi.fn()
  const render = vi.fn()
  const { visibleLayouts } = useVirtualScrollerMasonry(readable(items), height, readable(800), top, readable(600))
  const leave = visibleLayouts.subscribe(render)
  const totalHeight = height.mock.calls[0][0]
  expect(render.mock.calls[0][0].length).toBeLessThan(40)
  top.set(1)
  top.set(2)
  expect(render).toHaveBeenCalledTimes(1)
  top.set(totalHeight - 600)
  expect(render.mock.lastCall![0].length).toBeLessThan(40)
  expect(render.mock.lastCall![0]).toContainEqual(expect.objectContaining({ element: items[9999] }))
  top.set(totalHeight + 1000)
  // 幅800pxでは3列。全列が末尾に達した後は各列5件の予備行しか残さない。
  expect(render.mock.lastCall![0]).toHaveLength(3 * 5)
  leave()
})

it('幅と件数を変えても各列の配置、画像の縦横比、以前の表示結果を保つ', () => {
  const works = [[2, 1], [1, 2], [], [1, 1], [1, 1], []].map(([width, height], i) => ({
    id: String(i),
    title: String(i),
    thumbnail: width ? { width, height, path: String(i) } : undefined,
  }))
  const items = writable<SidebarWorkItem[]>(works)
  const width = writable(0)
  const setHeight = vi.fn()
  const { visibleLayouts } = useVirtualScrollerMasonry(items, setHeight, width, readable(0), readable(1200))
  interface Row { element: SidebarWorkItem, top: number, left: number, width: number, height: number }
  const renders: Row[][] = []
  const leave = visibleLayouts.subscribe(rows => renders.push(rows))
  const coords = (rows: Row[]) => rows.map(row => [row.element.id, row.left, row.top, row.width, row.height])
  expect(renders[0]).toEqual([])
  for (const step of [
    { width: 800, height: 544, ids: '035124' },
    { width: 528, height: 784, ids: '023514' },
    { width: 256, height: 1488, ids: '012345' },
    { width: 818, height: 550, ids: '041235' },
    { width: 0, height: 0, ids: '' },
    { width: 800, height: 544, ids: '035124' },
  ]) {
    width.set(step.width)
    expect(setHeight).toHaveBeenLastCalledWith(step.height)
    expect(renders.at(-1)!.map(v => v.element.id).join('')).toBe(step.ids)
  }
  items.set([works[1]])
  expect(coords(renders.at(-1)!)).toEqual([['1', 0, 0, 256, 512]])
  expect(coords(renders[1])).toEqual([
    ['0', 0, 0, 256, 128],
    ['3', 0, 144, 256, 256],
    ['5', 0, 416, 256, 128],
    ['1', 272, 0, 256, 512],
    ['2', 544, 0, 256, 128],
    ['4', 544, 144, 256, 256],
  ])
  leave()
})
