import type { WorkDetailsVm } from '@/lib/command'
import { commandBackfillThumbnailSizes, commandLinkUnmappedDmmTitles } from '@/lib/command'
import { workList } from '@/lib/data/queries/workList'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { registerErogamescapeInformations } from '@/lib/registerErogamescapeInformations'
import { initializeAllGameCache } from '@/lib/scrape/scrapeAllGame'

const refreshDetails = () => queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.all() })

// 手動登録・自動スキャンの成功は端末への保存で決まる。
// 関連情報の取得や、開いている原寸画像の再取得を取り込み完了の条件にしない。
export function refreshRegisteredWorks(workId?: string) {
  const listing = workList.refetch()
  const details = workId
    ? queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.byId(workId) })
    : queryClient.invalidateQueries({
        queryKey: queryKeys.workDetails.all(),
        predicate: query => query.queryKey.length === 2,
      })
  // 既存作品への起動先追加もある。照合先だけの変更では起動先を読み直さない。
  const links = workId ? undefined : queryClient.invalidateQueries({ queryKey: queryKeys.workLnk.all() })
  void Promise.all([details, registerErogamescapeInformations(), links])
    .then(([, saved]) => {
      if (saved === 0)
        return
      // 登録直後の取得時点で未補完だった作品だけ、保存済みの情報を読み直す。
      return queryClient.invalidateQueries({
        queryKey: queryKeys.workDetails.all(),
        predicate: (query) => {
          const work = query.state.data as WorkDetailsVm | null | undefined
          return query.queryKey.length === 2 && !!work?.erogamescapeId && !work.erogamescapeInformation
        },
      })
    })
    .catch(error => console.warn('登録済み作品の追加情報を更新できませんでした', error))
  return listing
}

async function refreshCatalogInformation(changed: boolean) {
  let saved = 0
  try {
    saved = await registerErogamescapeInformations()
  }
  finally {
    if (changed || saved > 0)
      await refreshDetails()
  }
}

// 起動時にカタログが更新された場合と、外部で購入作品が同期された場合だけ再照合する。
export async function refreshPurchaseCatalog(forceRefresh = true) {
  let linked = 0
  try {
    linked = await commandLinkUnmappedDmmTitles()
  }
  finally {
    const changed = forceRefresh || linked > 0
    await Promise.all([
      changed && workList.refetch(),
      refreshCatalogInformation(changed),
    ])
  }
}

async function refreshThumbnails(count: number) {
  if (count > 0)
    await Promise.all([workList.refetch(), refreshDetails()])
}

export async function initializeLibraryCatalog() {
  await Promise.all([
    initializeAllGameCache(() => refreshPurchaseCatalog(false)).then(refreshThumbnails),
    commandBackfillThumbnailSizes().then(refreshThumbnails),
  ])
}
