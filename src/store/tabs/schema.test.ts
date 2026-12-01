import type { Descriptor } from '@/router/registry'
import { describe, expect, it } from 'vitest'
import { buildRoutes } from '@/router/registry'
import {
  buildPath,
  getTabActionFromLocation,
  keyedTab,
  pathParamExtractor,
  queryParamExtractor,
  singletonTab,
  stripQueryParams,
} from '@/store/tabs/schema'

function d(partial: Omit<Descriptor, 'component'>): Descriptor<any> {
  return { ...partial, component: {} }
}

describe('tabs/schema: 基本ヘルパ', () => {
  it('pathParamExtractor: パスパラメータから値を取得できる', () => {
    const ex = pathParamExtractor('id')
    expect(ex({ path: '/x', pathParams: { id: '42' } })).toBe('42')
    expect(ex({ path: '/x', pathParams: { id: 7 } })).toBe('7')
    expect(ex({ path: '/x', pathParams: {} })).toBeUndefined()
  })

  it('queryParamExtractor: クエリから値を取得できる', () => {
    const ex = queryParamExtractor('title')
    expect(ex({ path: '/x', queryParams: { title: 'ゲーム' } })).toBe('ゲーム')
    expect(ex({ path: '/x', queryParams: {} })).toBeUndefined()
  })

  it('singletonTab/keyedTab: ポリシーが正しく生成される', () => {
    const s = singletonTab('設定')
    expect(s).toEqual({ mode: 'singleton', title: '設定' })

    const k = keyedTab(pathParamExtractor('id'), queryParamExtractor('title'))
    expect(k.mode).toBe('keyed')
    if (k.mode !== 'keyed')
      throw new Error('expected keyed')
    expect(typeof k.key).toBe('function')
  })
})

describe('tabs/schema: getTabActionFromLocation', () => {
  it('mode:none のルートは none を返す', () => {
    const reg: readonly Descriptor[] = [
      d({ kind: 'home', pathTemplate: '/', tab: { mode: 'none' } }),
    ]
    const act = getTabActionFromLocation(reg, { path: '/' })
    expect(act).toEqual({ mode: 'none' })
  })

  it('singleton はタイトルとともに返る', () => {
    const reg: readonly Descriptor[] = [
      d({ kind: 'settings', pathTemplate: '/settings', tab: singletonTab('設定') }),
    ]
    const act = getTabActionFromLocation(reg, { path: '/settings' })
    expect(act).toEqual({ mode: 'singleton', type: 'settings', title: '設定' })
  })

  it('keyed: パスからキー抽出し、必要ならタイトル抽出も行う（editor あり）', () => {
    const reg: readonly Descriptor[] = [
      d({
        kind: 'works',
        pathTemplate: '/works/:id(\\d+)',
        tab: keyedTab(pathParamExtractor('id'), queryParamExtractor('gamename')),
      }),
    ]
    const act = getTabActionFromLocation(reg, {
      path: '/works/123',
      queryParams: { gamename: 'ゲームA', play: 'true' },
      href: '/works/123?gamename=%E3%82%B2%E3%83%BC%E3%83%A0A',
    })
    expect(act).toEqual({
      mode: 'keyed',
      type: 'works',
      key: '123',
      title: 'ゲームA',
      href: '/works/123?gamename=%E3%82%B2%E3%83%BC%E3%83%A0A',
    })
  })

  it('keyed: extractor 側で decode され、editor は加工のみ行う', () => {
    const reg: readonly Descriptor[] = [
      d({
        kind: 'memos',
        pathTemplate: '/memos/:id(\\d+)',
        tab: keyedTab(pathParamExtractor('id'), queryParamExtractor('gamename', v => `メモ - ${v}`)),
      }),
    ]
    const act = getTabActionFromLocation(reg, {
      path: '/memos/7',
      queryParams: { gamename: encodeURIComponent('タイトル') },
      href: '/memos/7?gamename=%E3%83%86%E3%82%BF%E3%82%A4%E3%83%88%E3%83%AB',
    })
    expect(act).toEqual({
      mode: 'keyed',
      type: 'memos',
      key: '7',
      title: 'メモ - タイトル',
      href: '/memos/7?gamename=%E3%83%86%E3%82%BF%E3%82%A4%E3%83%88%E3%83%AB',
    })
  })

  it('keyed: キーが取得できなければ none', () => {
    const reg: readonly Descriptor[] = [
      d({
        kind: 'q',
        pathTemplate: '/q',
        tab: keyedTab(({ queryParams }) => queryParams?.id as any),
      }),
    ]
    const act = getTabActionFromLocation(reg, { path: '/q' })
    expect(act).toEqual({ mode: 'none' })
  })
})

describe('tabs/schema: buildPath', () => {
  it('singleton/none はテンプレートそのまま（正規化）を返す', () => {
    const s = d({ kind: 'settings', pathTemplate: '/settings', tab: singletonTab('設定') })
    const n = d({ kind: 'home', pathTemplate: '/', tab: { mode: 'none' } })
    expect(buildPath(s)).toBe('/settings')
    expect(buildPath(n)).toBe('/')
  })

  it('keyed は :id(...) を埋めて返す', () => {
    const k = d({
      kind: 'works',
      pathTemplate: '/works/:id(\\d+)',
      tab: keyedTab(pathParamExtractor('id')),
    })
    expect(buildPath(k, '456')).toBe('/works/456')
    expect(buildPath(k)).toBe('/works/:id(\\d+)')
  })

  it('works / memos の pathTemplate で buildPath と buildRoutes と getTabActionFromLocation が整合する', () => {
    const works = d({
      kind: 'works',
      pathTemplate: '/works/:id([^?]*)',
      tab: keyedTab(pathParamExtractor('id'), queryParamExtractor('gamename')),
    })
    const memos = d({
      kind: 'memos',
      pathTemplate: '/memos/:id([^?]*)',
      tab: keyedTab(pathParamExtractor('id'), queryParamExtractor('gamename', v => `メモ - ${v}`)),
    })

    expect(buildPath(works, 'work-123')).toBe('/works/work-123')
    expect(buildPath(memos, 'work-123')).toBe('/memos/work-123')

    const routes = buildRoutes([works, memos])
    expect(routes[0]?.path).toBe('/works/(?<id>[^?]*)')
    expect(routes[1]?.path).toBe('/memos/(?<id>[^?]*)')

    const action = getTabActionFromLocation([works, memos], {
      path: buildPath(works, 'work-123'),
      queryParams: { gamename: 'テスト作品' },
    })
    expect(action).toEqual({
      mode: 'keyed',
      type: 'works',
      key: 'work-123',
      title: 'テスト作品',
      href: '/works/work-123?gamename=%E3%83%86%E3%82%B9%E3%83%88%E4%BD%9C%E5%93%81',
    })
  })

  it('named group 形式のテンプレートでも buildPath がパラメータを埋め込める', () => {
    const k = d({
      kind: 'works',
      pathTemplate: '/works/(?<id>[^?]*)',
      tab: keyedTab(pathParamExtractor('id')),
    })
    expect(buildPath(k, 'work-123')).toBe('/works/work-123')
  })
})

describe('tabs/schema: stripQueryParams', () => {
  it('指定した query param だけを除去し、他は保持する', () => {
    expect(stripQueryParams('/works/123?gamename=%E3%82%B2%E3%83%BC%E3%83%A0A&play=true#tab', ['play'])).toBe(
      '/works/123?gamename=%E3%82%B2%E3%83%BC%E3%83%A0A#tab',
    )
  })
})
