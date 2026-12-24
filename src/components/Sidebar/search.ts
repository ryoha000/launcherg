import type { Readable } from 'svelte/store'
import type { Attribute } from '@/components/Sidebar/searchAttributes'
import type { SortOrder } from '@/components/Sidebar/sort'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { derived } from 'svelte/store'
import { FILTER_BY_ATTRIBUTE } from '@/components/Sidebar/searchAttributes'
import { sort } from '@/components/Sidebar/sort'
import { filterWorks } from '@/lib/filter'

export function createSidebarSearch(
  works: Readable<SidebarWorkItem[]>,
  query: Readable<string>,
  attributes: Readable<Attribute[]>,
  order: Readable<SortOrder>,
) {
  const filtered = filterWorks(works, query)
  return derived([filtered, attributes, order], ([items, attrs, sortOrder]) => {
    const matches = attrs.reduce(
      (acc, attr) => attr.enabled ? FILTER_BY_ATTRIBUTE[attr.key](acc) : acc,
      items,
    )
    return sort(matches, sortOrder)
  })
}
