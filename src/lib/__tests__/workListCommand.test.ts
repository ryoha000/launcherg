import { invoke } from '@tauri-apps/api/core'
import { expect, it, vi } from 'vitest'
import { commandGetWorkList } from '@/lib/command'
import sharedRow from '../../../src-tauri/src/interface/models/fixtures/work-list-row.json'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('rust と同じ一覧の項目順で日付、購入情報、画像と寸法を復元する', async () => {
  vi.mocked(invoke).mockResolvedValueOnce({
    items: [sharedRow],
    icons: [{ directory: 'D:\\画像\\', extension: 'png' }],
    thumbnails: [{ directory: 'D:/現在/', extension: 'webp' }, { directory: 'D:/現在/', extension: 'png' }],
  })

  const [work] = await commandGetWorkList()

  expect(work).toEqual({
    id: 'work-1',
    title: '日本語の作品',
    isHidden: true,
    hasPath: false,
    registeredAt: '2025-01-02 03:04:05',
    dmm: { storeId: 'DMM1', parentPack: { storeId: 'PACK', category: 'digital', subcategory: 'pcgame' } },
    dlsite: { storeId: 'RJ00001' },
    erogamescapeId: 103,
    gamenameRuby: 'にほんごのさくひん',
    brandname: 'ブランド名',
    brandnameRuby: 'ぶらんどめい',
    sellday: '2025-02-14',
    isNukige: false,
    likeAt: '2025-01-03 04:05:06',
    installAt: '2025-01-04 05:06:07',
    lastPlayAt: '2025-01-05 06:07:08',
    icon: { path: 'D:\\画像\\work-1.png' },
    thumbnail: { path: 'D:/現在/work-1.png', width: 400, height: 240 },
  })
})

it('一覧の新旧保存先を区別し、画像がない作品と寸法不明の画像を保持する', async () => {
  const empty = Array.from({ length: 11 }).fill(null)
  vi.mocked(invoke).mockResolvedValueOnce({
    items: [
      ['work-1', '新しい保存先', false, false, '', ...empty, 0, 0, 400, 240],
      ['work-2', '旧保存先', false, false, '', ...empty, 1, 3, null, null],
      ['work-3', '未取得', false, false, '', ...empty, null, null, null, null],
    ],
    icons: [{ directory: 'D:\\画像\\', extension: 'png' }, { directory: 'C:\\従来\\', extension: 'png' }],
    thumbnails: ['D:/現在/', 'C:/従来/'].flatMap(directory => ['webp', 'png'].map(extension => ({ directory, extension }))),
  })

  const items = await commandGetWorkList()

  expect(items[0].icon?.path).toBe('D:\\画像\\work-1.png')
  expect(items[0].thumbnail).toEqual({ path: 'D:/現在/work-1.webp', width: 400, height: 240 })
  expect(items[1].icon?.path).toBe('C:\\従来\\work-2.png')
  expect(items[1].thumbnail?.path).toBe('C:/従来/work-2.png')
  expect(items[1].thumbnail?.width).toBeUndefined()
  expect(items[2].icon).toBeUndefined()
  expect(items[2].thumbnail).toBeUndefined()
  expect(items[2].dmm).toBeUndefined()
  expect(items[2].isNukige).toBeUndefined()
})
