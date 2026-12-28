import type { SortOrder } from '@/components/Sidebar/sort'
import type { WorkListItemVm } from '@/lib/command'
import { derived, writable } from 'svelte/store'
import { createSidebarSearch } from '@/components/Sidebar/search'
import { searchAttributes } from '@/components/Sidebar/searchAttributes'
import { ratingProfile, ratingsById } from '@/lib/data/queries/ratings'
import { workList as works } from '@/lib/data/queries/workList'
import { localStorageWritable } from '@/lib/utils'
import { filterVisibility } from '@/lib/workVisibility'
import { query } from '@/store/query'

export type SidebarWorkItem = WorkListItemVm & { myScore?: number }

export interface SidebarWorkItemsWithLabel {
  label: string
  elements: SidebarWorkItem[]
}

function createSidebarWorks() {
  function setLike(workId: string, likeAt: string | null) {
    works.update(items => items.map(item => item.id === workId ? { ...item, likeAt } : item))
  }

  const order = localStorageWritable<SortOrder>('sort-order', 'gamename-asc')
  const { attributes, toggleEnable, clearRatingFilters } = searchAttributes()
  const hiddenOnly = writable(false)
  ratingProfile.subscribe((profile) => {
    if (!profile) {
      clearRatingFilters()
      order.update(value => value.startsWith('score-') ? 'gamename-asc' : value)
    }
  })
  const scoped = derived([works, hiddenOnly, ratingsById], ([items, hidden, ratings]) => {
    const visible = filterVisibility(items, hidden)
    if (!ratings.size)
      return visible
    return visible.map((work) => {
      const rating = work.erogamescapeId && ratings.get(work.erogamescapeId)
      return rating ? { ...work, myScore: rating.score } : work
    })
  })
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
