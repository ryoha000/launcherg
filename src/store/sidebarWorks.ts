import type { SortOrder } from '@/components/Sidebar/sort'
import type { WorkListItemVm } from '@/lib/command'
import { derived, writable } from 'svelte/store'
import { createSidebarSearch } from '@/components/Sidebar/search'
import { searchAttributes } from '@/components/Sidebar/searchAttributes'
import { workList as works } from '@/lib/data/queries/workList'
import { localStorageWritable } from '@/lib/utils'
import { filterVisibility } from '@/lib/workVisibility'
import { query } from '@/store/query'

export type SidebarWorkItem = WorkListItemVm

export interface SidebarWorkItemsWithLabel {
  label: string
  elements: SidebarWorkItem[]
}

function createSidebarWorks() {
  function setLike(workId: string, likeAt: string | null) {
    works.update(items => items.map(item => item.id === workId ? { ...item, likeAt } : item))
  }

  const order = localStorageWritable<SortOrder>('sort-order', 'gamename-asc')
  const { attributes, toggleEnable } = searchAttributes()
  const hiddenOnly = writable(false)
  const scoped = derived([works, hiddenOnly], ([items, hidden]) => filterVisibility(items, hidden))
  const shown = createSidebarSearch(scoped, query, attributes, order)

  function setHidden(ids: Set<string>, hidden: boolean) {
    works.update(items => items.map(item => ids.has(item.id) ? { ...item, isHidden: hidden } : item))
  }

  return {
    subscribe: works.subscribe,
    refetch: works.refetch,
    setLike,
    setHidden,
    hiddenOnly,
    scoped,
    order,
    attributes,
    toggleEnable,
    shown,
  }
}

export const sidebarWorks = createSidebarWorks()
