import type { SidebarWorkItem } from '@/store/sidebarWorks'

export function filterVisibility(items: SidebarWorkItem[], hiddenOnly: boolean) {
  return items.filter(item => !!item.isHidden === hiddenOnly)
}

export function packVisibilityTargets(works: SidebarWorkItem[], pack: NonNullable<SidebarWorkItem['dmm']>['parentPack']) {
  const members = pack
    ? works.filter((work) => {
        const other = work.dmm?.parentPack
        return other?.storeId === pack.storeId && other.category === pack.category && other.subcategory === pack.subcategory
      })
    : []
  const visible = members.filter(work => !work.isHidden)
  return {
    size: members.length,
    hide: visible.map(work => work.id),
    hideExceptSaved: visible.filter(work => !work.likeAt && !work.installAt).map(work => work.id),
    restore: members.filter(work => work.isHidden).map(work => work.id),
  }
}
