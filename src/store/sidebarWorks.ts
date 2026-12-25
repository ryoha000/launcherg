import type { SortOrder } from '@/components/Sidebar/sort'
import { derived, writable } from 'svelte/store'
import { createSidebarSearch } from '@/components/Sidebar/search'
import { searchAttributes } from '@/components/Sidebar/searchAttributes'
import { commandGetWorkDetailsAll, commandUpdateWorkLike } from '@/lib/command'
import { localStorageWritable } from '@/lib/utils'
import { filterVisibility } from '@/lib/workVisibility'
import { query } from '@/store/query'

export interface SidebarWorkItem {
  id: string
  title: string
  isHidden?: boolean
  icon?: { path: string }
  thumbnail?: { path: string, width?: number, height?: number }
  dmm?: { id: number, storeId: string, category: string, subcategory?: string | null, parentPack?: { storeId: string, category: string, subcategory: string } | null }
  dlsite?: { id: number, storeId: string, category: string }
  likeAt?: string | null
  installAt?: string | null
  lastPlayAt?: string | null
  registeredAt?: string | null
  // EGS derived fields for sort/filter
  gamenameRuby?: string
  brandname?: string
  brandnameRuby?: string
  sellday?: string
  isNukige?: boolean
  hasPath?: boolean
}

export interface SidebarWorkItemsWithLabel {
  label: string
  elements: SidebarWorkItem[]
}

function createSidebarWorks() {
  const works = writable<SidebarWorkItem[]>([])

  const refetch = async () => {
    const rows = await commandGetWorkDetailsAll()
    works.set(
      rows.map(v => ({
        id: v.id,
        title: v.title,
        isHidden: v.isHidden,
        icon: v.icon ?? undefined,
        thumbnail: v.thumbnail ?? undefined,
        dmm: v.dmm ?? undefined,
        dlsite: v.dlsite ?? undefined,
        likeAt: v.likeAt ?? null,
        installAt: v.installAt ?? null,
        lastPlayAt: v.lastPlayAt ?? null,
        registeredAt: v.registeredAt ?? null,
        gamenameRuby: v.erogamescapeInformation?.gamenameRuby,
        brandname: v.erogamescapeInformation?.brandname,
        brandnameRuby: v.erogamescapeInformation?.brandnameRuby,
        sellday: v.erogamescapeInformation?.sellday,
        isNukige: v.erogamescapeInformation?.isNukige,
        hasPath: !!v.latestDownloadPath?.downloadPath,
      })),
    )
  }

  const updateLike = async (workId: string, isLike: boolean) => {
    await commandUpdateWorkLike(workId, isLike)
    const now = new Date()
    const likeAt = isLike
      ? `${now.getFullYear()}-${now.getMonth() + 1}-${now.getDate()}`
      : null
    works.update(elements => elements.map(v => (v.id === workId ? { ...v, likeAt } : v)))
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
    refetch,
    updateLike,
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
