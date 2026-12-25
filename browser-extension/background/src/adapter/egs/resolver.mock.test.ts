import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createEgsResolver } from './resolver'

function htmlTable(rows: string[][]): string {
  const header = '<tr><th>h1</th></tr>'
  const body = rows.map(cols => `<tr>${cols.map(c => `<td>${c}</td>`).join('')}</tr>`).join('')
  return `<html><body><table>${header}${body}</table></body></html>`
}

afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

describe('eGS リゾルバ（モック）', () => {
  beforeEach(() => {
    const mem: Record<string, any> = {}
    ;(chrome.storage.local.get as any).mockImplementation((keys: any, cb: (items: Record<string, any>) => void) => {
      if (Array.isArray(keys)) {
        const res: Record<string, any> = {}
        for (const k of keys)
          res[k] = mem[k]
        cb(res)
      }
      else if (typeof keys === 'string') {
        cb({ [keys]: mem[keys] })
      }
      else {
        cb(mem)
      }
    })
    ;(chrome.storage.local.set as any).mockImplementation((items: Record<string, any>, cb?: () => void) => {
      Object.assign(mem, items)
      cb && cb()
    })
  })
  it('dMM: resolveForDmm は HTML を解析して EgsInfo を返す', async () => {
    const row = ['21641', '妹のセイイキ', 'イモウトノセイイキ', '2015-08-28', 't', 'feng', 'フォン']
    vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable([row]),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const result = await resolver.resolveForDmm('feng_0004', 'digital', 'pcgame')

    const expected = {
      erogamescapeId: 21641,
      gamename: '妹のセイイキ',
      gamenameRuby: 'イモウトノセイイキ',
      brandname: 'feng',
      brandnameRuby: 'フォン',
      sellday: '2015-08-28',
      isNukige: true,
    }
    expect(result).toEqual(expected)
    expect(globalThis.fetch).toHaveBeenCalledTimes(1)
  })

  it('dLsite: resolveForDlsite は HTML を解析して EgsInfo を返す', async () => {
    const row = ['29245', 'MECHANICA -うさぎと水星のバラッド-', 'メカニカウサギトスイセイノバラッド', '2020-04-10', 't', 'Loser/s', 'ルーザーハイフンエス']
    vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable([row]),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const result = await resolver.resolveForDlsite('RJ278019', 'maniax')

    const expected = {
      erogamescapeId: 29245,
      gamename: 'MECHANICA -うさぎと水星のバラッド-',
      gamenameRuby: 'メカニカウサギトスイセイノバラッド',
      brandname: 'Loser/s',
      brandnameRuby: 'ルーザーハイフンエス',
      sellday: '2020-04-10',
      isNukige: true,
    }
    expect(result).toEqual(expected)
    expect(globalThis.fetch).toHaveBeenCalledTimes(1)
  })

  it('dMM: resolveForDmmBulk は複数キーの結果を配列順で返す（ヒット/ミス混在）', async () => {
    const rows = [[
      '21641',
      '妹のセイイキ',
      'イモウトノセイイキ',
      '2015-08-28',
      't',
      'feng',
      'フォン',
      'feng_0004',
      'digital',
      'pcgame',
    ]]
    vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable(rows),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const items = [
      { storeId: 'feng_0004', category: 'digital', subcategory: 'pcgame' },
      { storeId: 'dummy', category: 'digital', subcategory: 'pcgame' },
    ]
    const results = await resolver.resolveForDmmBulk!(items)

    const expected0 = {
      erogamescapeId: 21641,
      gamename: '妹のセイイキ',
      gamenameRuby: 'イモウトノセイイキ',
      brandname: 'feng',
      brandnameRuby: 'フォン',
      sellday: '2015-08-28',
      isNukige: true,
    }

    expect(results).toHaveLength(2)
    expect(results[0]).toEqual(expected0)
    expect(results[1]).toBeNull()
    expect(globalThis.fetch).toHaveBeenCalledTimes(1)
  })

  it('dLsite: resolveForDlsiteBulk は複数キーの結果を配列順で返す（ヒット/ミス混在）', async () => {
    const rows = [[
      '29245',
      'MECHANICA -うさぎと水星のバラッド-',
      'メカニカウサギトスイセイノバラッド',
      '2020-04-10',
      't',
      'Loser/s',
      'ルーザーハイフンエス',
      'RJ278019',
      'maniax',
    ]]
    vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable(rows),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const items = [
      { storeId: 'RJ278019', category: 'maniax' },
      { storeId: 'RJ000000', category: 'maniax' },
    ]
    const results = await resolver.resolveForDlsiteBulk!(items)

    const expected0 = {
      erogamescapeId: 29245,
      gamename: 'MECHANICA -うさぎと水星のバラッド-',
      gamenameRuby: 'メカニカウサギトスイセイノバラッド',
      brandname: 'Loser/s',
      brandnameRuby: 'ルーザーハイフンエス',
      sellday: '2020-04-10',
      isNukige: true,
    }

    expect(results).toHaveLength(2)
    expect(results[0]).toEqual(expected0)
    expect(results[1]).toBeNull()
    expect(globalThis.fetch).toHaveBeenCalledTimes(1)
  })

  it('dMM: キャッシュヒット時は fetch を呼ばない', async () => {
    const row = ['21641', '妹のセイイキ', 'イモウトノセイイキ', '2015-08-28', 't', 'feng', 'フォン']
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable([row]),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const key = { storeId: 'feng_0004', category: 'digital', subcategory: 'pcgame' }
    const first = await resolver.resolveForDmm(key.storeId, key.category, key.subcategory)
    expect(first).not.toBeNull()

    // 2 回目はキャッシュから返ってくるので fetch は呼ばれない
    const second = await resolver.resolveForDmm(key.storeId, key.category, key.subcategory)
    expect(second).toEqual(first)
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('dMM: 未ヒットはネガティブキャッシュされ1週間以内は再フェッチしない', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2024-01-01T00:00:00Z'))
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable([]),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const key = { storeId: 'not_found', category: 'digital', subcategory: 'pcgame' }
    const first = await resolver.resolveForDmm(key.storeId, key.category, key.subcategory)
    expect(first).toBeNull()
    expect(fetchMock).toHaveBeenCalledTimes(1)

    // 6日後（1週間未満）
    vi.setSystemTime(new Date('2024-01-07T00:00:00Z'))
    const second = await resolver.resolveForDmm(key.storeId, key.category, key.subcategory)
    expect(second).toBeNull()
    // ネガティブキャッシュから返るため fetch は増えない
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('dMM: 未ヒットでも1週間後は再フェッチする', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2024-02-01T00:00:00Z'))
    // 1回目はヒットなし
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable([]),
    } as unknown as Response)
    const resolver = createEgsResolver()
    const key = { storeId: 'not_found_2', category: 'digital', subcategory: 'pcgame' }
    const first = await resolver.resolveForDmm(key.storeId, key.category, key.subcategory)
    expect(first).toBeNull()
    expect(fetchMock).toHaveBeenCalledTimes(1)

    // 8日後、今度はヒットするように差し替え
    vi.setSystemTime(new Date('2024-02-09T00:00:00Z'))
    fetchMock.mockResolvedValueOnce({
      text: async () => htmlTable([[
        '21641',
        '妹のセイイキ',
        'イモウトノセイイキ',
        '2015-08-28',
        't',
        'feng',
        'フォン',
      ]]),
    } as unknown as Response)

    const second = await resolver.resolveForDmm(key.storeId, key.category, key.subcategory)
    expect(second).not.toBeNull()
    expect(fetchMock).toHaveBeenCalledTimes(2)
  })

  it('dMM: Bulk の未返却キーはネガティブキャッシュされ2回目は fetch を呼ばない', async () => {
    const rows = [[
      '21641',
      '妹のセイイキ',
      'イモウトノセイイキ',
      '2015-08-28',
      't',
      'feng',
      'フォン',
      'feng_0004',
      'digital',
      'pcgame',
    ]]
    const fetchMock = vi.spyOn(globalThis, 'fetch').mockResolvedValue({
      text: async () => htmlTable(rows),
    } as unknown as Response)

    const resolver = createEgsResolver()
    const items = [
      { storeId: 'feng_0004', category: 'digital', subcategory: 'pcgame' },
      { storeId: 'missing', category: 'digital', subcategory: 'pcgame' },
    ]
    const results1 = await resolver.resolveForDmmBulk!(items)
    expect(results1[0]).not.toBeNull()
    expect(results1[1]).toBeNull()
    expect(fetchMock).toHaveBeenCalledTimes(1)

    // 2回目。同じ入力で fetch は呼ばれない（ヒットはポジティブキャッシュ、未ヒットはネガティブキャッシュ）
    const results2 = await resolver.resolveForDmmBulk!(items)
    expect(results2[0]).not.toBeNull()
    expect(results2[1]).toBeNull()
    expect(fetchMock).toHaveBeenCalledTimes(1)
  })

  it('購入一覧1000件を入力順で返し、重複とキャッシュをまとめて処理する', async () => {
    const items = Array.from({ length: 1000 }, (_, i) => ({ storeId: `RJ-${i}`, category: 'maniax' }))
    items.push(items[0], items[750])
    let page = 0
    const request = vi.spyOn(globalThis, 'fetch').mockImplementation(async () => {
      const start = page++ * 200
      const rows = items.slice(start, start + 200).map((item, index) => [
        String(1 + start + index),
        '作品',
        'さくひん',
        '2026-01-01',
        'f',
        'ブランド',
        'ぶらんど',
        item.storeId,
        item.category,
      ])
      return { text: async () => htmlTable(rows.reverse()) } as Response
    })
    const resolver = createEgsResolver()
    vi.mocked(chrome.storage.local.get).mockClear()
    vi.mocked(chrome.storage.local.set).mockClear()

    const cold = await resolver.resolveForDlsiteBulk(items)
    const warm = await resolver.resolveForDlsiteBulk(items)

    expect(request).toHaveBeenCalledTimes(5)
    expect(cold.map(row => row?.erogamescapeId)).toEqual(items.map(item => Number(item.storeId.slice(3)) + 1))
    expect(warm).toEqual(cold)
    expect(chrome.storage.local.get).toHaveBeenCalledTimes(2)
    expect(chrome.storage.local.set).toHaveBeenCalledTimes(5)
  })
})
