import type { Attribute } from '@/components/Sidebar/searchAttributes'
import type { SortOrder } from '@/components/Sidebar/sort'
import type { Reading } from '@/lib/readings'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { derived, get, writable } from 'svelte/store'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createSidebarSearch } from '@/components/Sidebar/search'
import { createReadingConverter } from '@/lib/readings'

const alpha = { id: '1', title: 'Alpha', likeAt: '2026-01-01' }
const beta = { id: '2', title: 'Beta', brandname: 'テスト', brandnameRuby: 'てすと' }
const sequel = { id: '3', title: 'Alpha 2' }

function setup(keyword = '') {
  const works = writable<SidebarWorkItem[]>([alpha, beta])
  const query = writable(keyword)
  const attributes = writable<Attribute[]>([])
  const order = writable<SortOrder>('gamename-asc')
  const shown = createSidebarSearch(works, query, attributes, order)
  const ids = derived(shown, groups => groups.flatMap(group => group.elements.map(work => work.id)))
  return { works, query, attributes, order, ids }
}

function setupLargeList() {
  const workers: MockWorker[] = []
  class MockWorker {
    words: string[] = []
    onmessage: ((event: MessageEvent<Reading[]>) => void) | null = null
    onerror: (() => void) | null = null
    terminate = vi.fn()

    constructor() {
      workers.push(this)
    }

    postMessage(words: string[]) {
      this.words = words
    }

    complete() {
      this.onmessage?.({ data: this.words.map(createReadingConverter()) } as MessageEvent<Reading[]>)
    }
  }
  vi.stubGlobal('Worker', MockWorker)
  const stores = setup()
  const items = Array.from({ length: 2000 }, (_, i) => ({
    id: String(i),
    title: String(i).padStart(4, '0'),
    brandname: '共通',
    gamenameRuby: i < 2 ? 'ひみつ' : `かたろぐ${i}`,
  }))
  stores.works.set(items)
  return { ...stores, items, workers }
}

describe('サイドバーとホームの作品検索', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('変換中の並べ替えでは処理を共有し、一覧の更新後も既知の読みを再利用する', async () => {
    const { items, works, query, order, ids, workers } = setupLargeList()
    const unsubscribe = ids.subscribe(() => {})
    query.set('himitsu')
    vi.runAllTimers()
    expect(workers).toHaveLength(1)
    expect(workers[0].words.filter(word => word === '共通')).toHaveLength(1)
    order.set('gamename-desc')
    workers[0].complete()
    await Promise.resolve()
    expect(get(ids)).toEqual(['1', '0'])
    expect(workers[0].terminate).toHaveBeenCalledOnce()
    works.set(items.map(item => ({ ...item, likeAt: '2026-01-01' })))
    expect(get(ids)).toEqual(['1', '0'])
    expect(workers).toHaveLength(1)
    unsubscribe()
  })

  it('検索語を消した後に変換が終わっても全件表示を維持する', async () => {
    const { items, query, ids, workers } = setupLargeList()
    const unsubscribe = ids.subscribe(() => {})
    query.set('himitsu')
    vi.runAllTimers()
    query.set('')
    workers[0].complete()
    await Promise.resolve()
    expect(get(ids)).toHaveLength(items.length)
    unsubscribe()
  })

  it('作品の差し替えと購読解除で不要になった変換を終了する', async () => {
    const { items, works, query, ids, workers } = setupLargeList()
    const unsubscribe = ids.subscribe(() => {})
    query.set('himitsu')
    vi.runAllTimers()
    works.set([beta])
    workers[0].complete()
    await Promise.resolve()
    expect(get(ids)).toEqual([])
    expect(workers[0].terminate).toHaveBeenCalledOnce()
    works.set(items)
    unsubscribe()
    expect(workers[1].terminate).toHaveBeenCalledOnce()
  })

  it('worker に失敗してもローマ字と数字を含む読みを検索できる', async () => {
    const { query, ids, workers } = setupLargeList()
    const unsubscribe = ids.subscribe(() => {})
    query.set('katarogu1')
    vi.runAllTimers()
    expect(workers).toHaveLength(1)
    workers[0].onerror?.()
    await Promise.resolve()
    expect(get(ids)).toContain('1000')
    expect(get(ids)).not.toContain('0')
    unsubscribe()
  })

  it('検索中に一覧を再取得しても、全件表示を挟まず最新の一致作品だけを表示する', () => {
    const { works, query, ids } = setup()
    const results: string[][] = []
    const unsubscribe = ids.subscribe(value => results.push(value))
    query.set('ALPHA')
    vi.advanceTimersByTime(200)
    works.set([alpha, beta, sequel])
    works.set([beta, sequel])
    vi.runAllTimers()
    expect(results).toEqual([['1', '2'], ['1'], ['1', '3'], ['3']])
    unsubscribe()
  })

  it('ホームを離れて条件を変えても、戻った瞬間からサイドバーと同じ検索結果になる', () => {
    const { works, query, attributes, order, ids } = setup('Beta')
    const sidebar = vi.fn()
    const leaveSidebar = ids.subscribe(sidebar)
    const leaveHome = ids.subscribe(() => {})
    leaveHome()
    query.set('alpha')
    works.set([alpha, beta, sequel])
    order.set('gamename-desc')
    vi.advanceTimersByTime(200)
    expect(get(ids)).toEqual(['3', '1'])
    attributes.set([{ key: 'like', enabled: true }])
    expect(sidebar).toHaveBeenLastCalledWith(['1'])
    expect(get(ids)).toEqual(['1'])
    leaveSidebar()
  })

  it('最後の画面を閉じたら入力待ちを解除し、再表示時は現在の検索語を使う', () => {
    const { query, ids } = setup()
    const unsubscribe = ids.subscribe(() => {})
    query.set('Alpha')
    query.set('Beta')
    expect(vi.getTimerCount()).toBe(1)
    unsubscribe()
    expect(vi.getTimerCount()).toBe(0)
    expect(get(ids)).toEqual(['2'])
    query.set('')
    expect(get(ids)).toEqual(['1', '2'])
  })

  it('作品詳細のブランド名、ひらがな、ローマ字で同じ作品が見つかる', () => {
    const { query, ids } = setup()
    for (const value of ['テスト', 'てすと', 'tesuto']) {
      query.set(value)
      expect(get(ids)).toEqual(['2'])
    }
  })
})
