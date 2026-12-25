import type { Readable } from 'svelte/store'
import type { Attribute } from '@/components/Sidebar/searchAttributes'
import type { SortOrder } from '@/components/Sidebar/sort'
import type { Reading } from '@/lib/readings'
import type { SidebarWorkItem, SidebarWorkItemsWithLabel } from '@/store/sidebarWorks'
import { derived } from 'svelte/store'
import { FILTER_BY_ATTRIBUTE } from '@/components/Sidebar/searchAttributes'
import { createWorkSorter } from '@/components/Sidebar/sort'
import { createWorkFilter, debouncedQuery } from '@/lib/filter'

export function createSidebarSearch(
  works: Readable<SidebarWorkItem[]>,
  query: Readable<string>,
  attributes: Readable<Attribute[]>,
  order: Readable<SortOrder>,
) {
  const readings = new Map<string, Reading>()
  const source = derived<typeof works, { items: SidebarWorkItem[], filter: ReturnType<typeof createWorkFilter> }>(works, (items, set) => {
    const filter = createWorkFilter(items, readings)
    set({ items, filter })
    return filter.destroy
  })
  const sort = createWorkSorter()
  const sorted = derived([source, order], ([{ items, filter }, sortOrder]) => ({
    groups: sort(items, sortOrder),
    filter,
  }))
  const search = debouncedQuery(query)

  return derived<[typeof sorted, typeof search, typeof attributes], SidebarWorkItemsWithLabel[]>(
    [sorted, search, attributes],
    ([{ groups, filter }, keyword, attrs], set) => {
      const enabled = attrs.filter(attr => attr.enabled)
      if (!keyword && !enabled.length) {
        set(groups)
        return
      }

      const { matches, pending } = filter.search(keyword)
      let cancelled = false
      const apply = () => {
        if (cancelled)
          return
        const result = []
        for (const group of groups) {
          let elements = group.elements
          for (const attr of enabled)
            elements = FILTER_BY_ATTRIBUTE[attr.key](elements)
          if (keyword)
            elements = elements.filter(matches)
          if (elements.length)
            result.push({ label: group.label, elements })
        }
        set(result)
      }
      if (pending)
        void pending.then(apply)
      else
        apply()
      return () => {
        cancelled = true
      }
    },
    [],
  )
}
