import type { WorkListItemVm } from '@/lib/command'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { get } from 'svelte/store'
import { afterEach, expect, it, vi } from 'vitest'
import { commandGetWorkList } from '@/lib/command'
import { createWorkList, initialImportKey } from '@/lib/data/queries/workList'
import { queryClient } from '@/lib/data/queryClient'

vi.mock('@/lib/command', () => ({ commandGetWorkList: vi.fn() }))

const fetchRows = vi.mocked(commandGetWorkList)
const work = { id: 'one', title: '一作目', isHidden: false, erogamescapeId: 123 }
const other = { id: 'two', title: '二作目', isHidden: false }
function deferred() {
  let resolve!: (rows: WorkListItemVm[]) => void
  const promise = new Promise<WorkListItemVm[]>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

afterEach(() => {
  vi.unstubAllGlobals()
  queryClient.clear()
  fetchRows.mockReset()
})

it('複数の購読で起動時の IPC を共有し、同一内容の再取得では再描画しない', async () => {
  fetchRows.mockResolvedValue([work])
  const list = createWorkList()
  const render = vi.fn()
  const first = list.subscribe(render)
  const second = list.subscribe(() => {})
  await vi.waitFor(() => expect(get(list)[0]?.erogamescapeId).toBe(123))
  expect(fetchRows).toHaveBeenCalledTimes(1)
  render.mockClear()

  await Promise.all([list.refetch(), list.refetch(), list.refetch()])

  expect(fetchRows).toHaveBeenCalledTimes(2)
  expect(render).not.toHaveBeenCalled()
  first()
  second()
})

it('初回取得中の同期通知は取得後に一度まとめて反映する', async () => {
  const initial = deferred()
  fetchRows.mockReturnValueOnce(initial.promise).mockResolvedValue([work, other])
  const list = createWorkList()
  const leave = list.subscribe(() => {})
  const pending = Promise.all([list.refetch(), list.refetch()])
  await Promise.resolve()
  expect(fetchRows).toHaveBeenCalledTimes(1)
  initial.resolve([work])
  await pending
  expect(fetchRows).toHaveBeenCalledTimes(2)
  expect(get(list).map(item => item.id)).toEqual(['one', 'two'])
  leave()
})

it('再取得の途中に確定した非表示とお気に入りを古い応答で上書きしない', async () => {
  const refresh = deferred()
  fetchRows.mockResolvedValueOnce([work]).mockReturnValueOnce(refresh.promise)
  const list = createWorkList()
  const leave = list.subscribe(() => {})
  await vi.waitFor(() => expect(get(list)).toHaveLength(1))
  const pending = list.refetch()
  await vi.waitFor(() => expect(fetchRows).toHaveBeenCalledTimes(2))
  const patch = (value: Partial<SidebarWorkItem>) => list.update(items => items.map(item => item.id === 'one' ? { ...item, ...value } : item))

  patch({ isHidden: true })
  patch({ likeAt: '2026-01-01' })
  refresh.resolve([work, other])
  await pending

  expect(get(list)[0]).toMatchObject({ isHidden: true, likeAt: '2026-01-01' })
  expect(get(list)[1]).toMatchObject(other)
  leave()
})

it('一覧取得中に保存した読みを同じ批評空間IDの全作品に適用し、別作品には混ぜない', async () => {
  const response = deferred()
  const list = createWorkList()
  fetchRows.mockReturnValueOnce(response.promise)
  const leave = list.subscribe(() => {})
  const details = {
    erogamescapeId: 123,
    gamenameRuby: 'さくひん',
    brandname: 'ブランド',
    brandnameRuby: 'ぶらんど',
    sellday: '2024-11-11',
    isNukige: false,
  }
  list.applyInformation([details])
  response.resolve([work, { ...work, id: 'three' }, other, { ...other, id: 'four', erogamescapeId: 101 }])

  await vi.waitFor(() => expect(get(list)).toHaveLength(4))
  const result = get(list)
  expect(result[0]).toMatchObject({ ...work, ...details })
  expect(result[1]).toMatchObject({ ...details, id: 'three' })
  expect(result[2]).toEqual(other)
  expect(result[3]).not.toHaveProperty('brandname')
  expect(fetchRows).toHaveBeenCalledOnce()
  leave()
})

it('同じ一覧を再利用し、画像・ストア情報の変化や登録順と件数の変化は見落とさない', async () => {
  const first = {
    ...work,
    thumbnail: { path: 'thumb.webp', width: 120, height: 200 },
    dmm: { storeId: 's1', parentPack: { storeId: 'pack', category: 'c', subcategory: 's' } },
  }
  const list = createWorkList()
  fetchRows.mockResolvedValueOnce([first, other])
  const leave = list.subscribe(() => {})
  await vi.waitFor(() => expect(get(list)).toHaveLength(2))

  const rows = get(list)
  const refresh = async (data: WorkListItemVm[]) => {
    fetchRows.mockResolvedValueOnce(structuredClone(data))
    await list.refetch()
    expect(get(list)).toStrictEqual(data)
  }
  await refresh([first, other])
  expect(get(list)).toBe(rows)

  const updated = { ...first, thumbnail: { ...first.thumbnail, width: 360 } }
  const reparented = { ...updated, dmm: { ...first.dmm, parentPack: { ...first.dmm.parentPack, subcategory: 'new' } } }
  for (const row of [updated, reparented, { ...reparented, icon: { path: 'icon.webp' } }, reparented, work]) {
    await refresh([row, other])
    expect(get(list)[1]).toBe(rows[1])
  }
  await refresh([other, work])
  await refresh([other, work, { ...work, id: 'three' }])
  await refresh([other])
  await refresh([])
  expect(rows[0]).toStrictEqual(first)
  leave()
})

it('一覧のどの項目だけが変わっても再取得後の内容を採用する', async () => {
  const before = { id: 'same', title: '元の作品' }
  // 一覧の項目が増えた時にも、比較からの漏れを検出できるよう全キーを列挙する。
  const differences: Required<WorkListItemVm> = {
    id: 'other-id',
    title: '変更後',
    isHidden: true,
    hasPath: false,
    registeredAt: '2025-03-01',
    likeAt: '2025-04-01',
    installAt: '2025-05-01',
    lastPlayAt: '2025-06-01',
    dmm: { storeId: 'DMM' },
    dlsite: { storeId: 'DLsite' },
    icon: { path: 'icon.png' },
    thumbnail: { path: 'cover.webp' },
    erogamescapeId: 103,
    gamenameRuby: 'よみ',
    brandname: 'ブランド',
    brandnameRuby: 'ぶらんど',
    sellday: '2025-01-01',
    isNukige: false,
  }
  const list = createWorkList()
  fetchRows.mockResolvedValueOnce([before])
  const leave = list.subscribe(() => {})
  await vi.waitFor(() => expect(get(list)).toEqual([before]))

  for (const [key, value] of Object.entries(differences)) {
    const next = { ...before, [key]: value }
    for (const expected of [next, before]) {
      fetchRows.mockResolvedValueOnce([structuredClone(expected)])
      await list.refetch()
      expect(get(list)[0], key).toStrictEqual(expected)
    }
  }
  leave()
})

it('既存ライブラリの読み込みではなく空から初めて一括追加された場合にだけ最終登録日時を保存する', async () => {
  const setItem = vi.fn()
  vi.stubGlobal('localStorage', { setItem })
  const rows = [{ ...work, registeredAt: '2026-12-26 09:01:00' }, { ...other, registeredAt: '2026-12-26 09:00:00' }]
  const list = createWorkList()
  fetchRows.mockResolvedValueOnce(rows).mockResolvedValueOnce([]).mockResolvedValueOnce(rows).mockResolvedValue(rows)
  await list.refetch()
  expect(setItem).not.toHaveBeenCalled()
  await list.refetch()
  await list.refetch()
  await list.refetch()
  expect(setItem).toHaveBeenCalledTimes(1)
  expect(setItem).toHaveBeenCalledWith(initialImportKey, rows[0].registeredAt)
})
