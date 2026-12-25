import { beforeEach, expect, it, vi } from 'vitest'
import { initializeLibraryCatalog, refreshPurchaseCatalog, refreshRegisteredWorks } from '@/lib/data/queries/libraryRefresh'
import { queryKeys } from '@/lib/data/queryKeys'

const mocks = vi.hoisted(() => ({
  link: vi.fn(),
  backfill: vi.fn(),
  refetch: vi.fn(),
  invalidate: vi.fn(),
  register: vi.fn(),
  retry: vi.fn(),
}))

vi.mock('@/lib/command', () => ({
  commandLinkUnmappedDmmTitles: mocks.link,
  commandBackfillThumbnailSizes: mocks.backfill,
}))
vi.mock('@/lib/data/queries/workList', () => ({ workList: { refetch: mocks.refetch } }))
vi.mock('@/lib/data/queryClient', () => ({ queryClient: { invalidateQueries: mocks.invalidate } }))
vi.mock('@/lib/registerErogamescapeInformations', () => ({ registerErogamescapeInformations: mocks.register }))
vi.mock('@/lib/scrape/scrapeAllGame', () => ({
  async initializeAllGameCache(onReady: () => Promise<void>) {
    await onReady()
    return mocks.retry()
  },
}))

beforeEach(() => {
  vi.resetAllMocks()
  mocks.link.mockResolvedValue(0)
  mocks.backfill.mockResolvedValue(0)
  mocks.retry.mockResolvedValue(0)
  mocks.register.mockResolvedValue(0)
  mocks.refetch.mockResolvedValue(undefined)
  mocks.invalidate.mockResolvedValue(undefined)
})

it.each([
  { linked: 0, backfilled: 0, images: 0, saved: 0, lists: 0, details: 0 },
  { linked: 0, backfilled: 0, images: 0, saved: 50, lists: 0, details: 1 },
  { linked: 2, backfilled: 0, images: 0, saved: 50, lists: 1, details: 1 },
  { linked: 0, backfilled: 1, images: 0, saved: 0, lists: 1, details: 1 },
  { linked: 0, backfilled: 0, images: 50, saved: 0, lists: 1, details: 1 },
])('起動時の紐付け $linked 件、寸法 $backfilled 件、画像 $images 件、詳細 $saved 件だけを反映する', async (test) => {
  mocks.link.mockResolvedValue(test.linked)
  mocks.backfill.mockResolvedValue(test.backfilled)
  mocks.retry.mockResolvedValue(test.images)
  mocks.register.mockResolvedValue(test.saved)

  await initializeLibraryCatalog()

  expect(mocks.link).toHaveBeenCalledOnce()
  expect(mocks.register).toHaveBeenCalledOnce()
  expect(mocks.refetch).toHaveBeenCalledTimes(test.lists)
  expect(mocks.invalidate).toHaveBeenCalledTimes(test.details)
})

it('ローカル取り込みは外部の追加情報を待たずに一覧を一度だけ取得する', async () => {
  let done!: (count: number) => void
  mocks.register.mockReturnValueOnce(new Promise<number>((resolve) => {
    done = resolve
  }))
  await refreshRegisteredWorks()

  expect(mocks.refetch).toHaveBeenCalledOnce()
  expect(mocks.link).not.toHaveBeenCalled()
  expect(mocks.invalidate).toHaveBeenCalledTimes(2)
  expect(mocks.invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.workLnk.all() })
  const immediate = mocks.invalidate.mock.calls[0][0]
  expect(immediate.queryKey).toEqual(queryKeys.workDetails.all())
  expect(immediate.predicate({ queryKey: queryKeys.workDetails.byId('work-1') })).toBe(true)
  expect(immediate.predicate({ queryKey: queryKeys.workDetails.originalImage('work-1') })).toBe(false)

  done(5000)
  await vi.waitFor(() => expect(mocks.invalidate).toHaveBeenCalledTimes(3))
  const afterSave = mocks.invalidate.mock.calls[2][0].predicate
  const detail = { queryKey: queryKeys.workDetails.byId('work-1'), state: { data: { erogamescapeId: 42 } } }
  expect(afterSave(detail)).toBe(true)
  expect(afterSave({ ...detail, state: { data: { erogamescapeId: 42, erogamescapeInformation: {} } } })).toBe(false)
  expect(afterSave({ ...detail, state: { data: null } })).toBe(false)
  expect(mocks.refetch).toHaveBeenCalledOnce()
})

it('外部同期の通知は紐付けがなくても購入作品を取り直す', async () => {
  await refreshPurchaseCatalog()
  expect(mocks.link).toHaveBeenCalledOnce()
  expect(mocks.refetch).toHaveBeenCalledOnce()
  expect(mocks.register).toHaveBeenCalledOnce()
})

it('追加情報の保存に失敗しても登録済みの作品は反映する', async () => {
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
  try {
    const error = new Error('保存失敗')
    mocks.register.mockRejectedValueOnce(error)

    await expect(refreshRegisteredWorks('updated')).resolves.toBeUndefined()

    expect(mocks.refetch).toHaveBeenCalledOnce()
    expect(mocks.invalidate).toHaveBeenCalledOnce()
    expect(mocks.invalidate).toHaveBeenCalledWith({ queryKey: queryKeys.workDetails.byId('updated') })
    await vi.waitFor(() => expect(warn).toHaveBeenCalledWith(expect.stringContaining('追加情報'), error))
  }
  finally {
    warn.mockRestore()
  }
})
