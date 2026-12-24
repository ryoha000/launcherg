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
