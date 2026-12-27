import type { ErogamescapeInformationInput } from '@/lib/command'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { QueryObserver } from '@tanstack/query-core'
import { readable } from 'svelte/store'
import { commandGetWorkList } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

export const initialImportKey = 'home-initial-import-through'

type Update = (items: SidebarWorkItem[]) => SidebarWorkItem[]

// 一覧は JSON で届くプリミティブとオブジェクトだけを含む。行の比較中に
// キー配列や Set を作らず、フィールドの増減を含めて確認する。
function sameFields(a: unknown, b: unknown): boolean {
  if (a === b)
    return true
  if (!a || !b || typeof a !== 'object' || typeof b !== 'object')
    return false
  const left = a as Record<string, unknown>
  const right = b as Record<string, unknown>
  let remaining = 0
  for (const key in left) {
    const value = left[key]
    if (value === undefined && !(key in right))
      return false
    if (value !== right[key] && !sameFields(value, right[key]))
      return false
    remaining++
  }
  for (const _ in right)
    remaining--
  return remaining === 0
}

// 一覧の列は固定なので、全件再取得時に各行のキーを列挙しない。
function sameWork(a: SidebarWorkItem, b: SidebarWorkItem) {
  return a.id === b.id
    && a.title === b.title
    && a.isHidden === b.isHidden
    && a.hasPath === b.hasPath
    && a.registeredAt === b.registeredAt
    && a.erogamescapeId === b.erogamescapeId
    && a.gamenameRuby === b.gamenameRuby
    && a.brandname === b.brandname
    && a.brandnameRuby === b.brandnameRuby
    && a.sellday === b.sellday
    && a.isNukige === b.isNukige
    && a.likeAt === b.likeAt
    && a.installAt === b.installAt
    && a.lastPlayAt === b.lastPlayAt
    && sameFields(a.dmm, b.dmm)
    && sameFields(a.dlsite, b.dlsite)
    && sameFields(a.icon, b.icon)
    && sameFields(a.thumbnail, b.thumbnail)
}

function shareWorkRows(previous: unknown, next: unknown) {
  if (!Array.isArray(previous) || !Array.isArray(next))
    return next
  const oldRows: SidebarWorkItem[] = previous
  const newRows: SidebarWorkItem[] = next
  let result = oldRows.length === newRows.length ? undefined : oldRows.slice(0, newRows.length)
  for (let i = 0; i < newRows.length; i++) {
    const old = oldRows[i]
    const row = newRows[i]
    if (old === row || (old && sameWork(old, row)))
      continue
    result ??= oldRows.slice()
    result[i] = row
  }
  return result ?? oldRows
}

// 全画面で同じ一覧を購読する。再取得中や同じデータが返った時は検索・配置をやり直さない。
export function createWorkList() {
  const queryKey = queryKeys.workList.all()
  let pendingUpdates: Update[] | undefined
  const observer = new QueryObserver(queryClient, {
    queryKey,
    async queryFn() {
      // 一覧の取得中に保存した情報を、古い応答で巻き戻さない。
      const updates: Update[] = []
      pendingUpdates = updates
      try {
        const rows = await commandGetWorkList()
        // 実際に空のライブラリから一括登録した時だけ記録する。既存ユーザーの初回表示は対象外。
        const previous = queryClient.getQueryData<SidebarWorkItem[]>(queryKey)
        if (previous?.length === 0 && rows.length > 1 && typeof localStorage !== 'undefined') {
          const through = rows.reduce((latest, row) => row.registeredAt && row.registeredAt > latest ? row.registeredAt : latest, '')
          try {
            localStorage.setItem(initialImportKey, through)
          }
          catch (error) {
            console.warn('初回取り込み日時を保存できませんでした', error)
          }
        }
        return updates.reduce((items, apply) => apply(items), rows)
      }
      finally {
        if (pendingUpdates === updates)
          pendingUpdates = undefined
      }
    },
    networkMode: 'always',
    refetchOnWindowFocus: false,
    notifyOnChangeProps: ['data'],
    structuralSharing: shareWorkRows,
  })
  const works = readable<SidebarWorkItem[]>([], (set) => {
    const unsubscribe = observer.subscribe(({ data }) => set(data ?? []))
    set(observer.getCurrentResult().data ?? [])
    return unsubscribe
  })
  let refreshing: Promise<void> | undefined
  let requested = false
  async function refresh() {
    try {
      // 初回の取得中に同期通知が届いた場合、その取得には新しい作品が含まれない可能性がある。
      if (pendingUpdates)
        await observer.refetch({ cancelRefetch: false })
      do {
        requested = false
        const result = await observer.refetch({ cancelRefetch: false })
        if (result.isError && !requested)
          throw result.error
      } while (requested)
    }
    finally {
      refreshing = undefined
    }
  }

  function refetch() {
    // 同時に届いた複数の通知をまとめ、実行中の取得は中断せず後続の一回で反映する。
    requested = true
    refreshing ??= Promise.resolve().then(refresh)
    return refreshing
  }

  const update = (apply: Update) => {
    pendingUpdates?.push(apply)
    queryClient.setQueryData<SidebarWorkItem[]>(queryKey, items => items && apply(items))
  }
  function applyInformation(details: ErogamescapeInformationInput[]) {
    // 同じ批評空間 ID に紐づく複数作品にも、一度の走査ですべて反映する。
    const byId = new Map(details.map(info => [info.erogamescapeId, info]))
    update(items => items.map((item) => {
      const info = item.erogamescapeId == null ? undefined : byId.get(item.erogamescapeId)
      return info ? { ...item, ...info } : item
    }))
  }
  return { subscribe: works.subscribe, refetch, update, applyInformation }
}

export const workList = createWorkList()
