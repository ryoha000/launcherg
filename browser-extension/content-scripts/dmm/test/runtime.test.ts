import type { DmmLibraryHookMessageData } from '../src/api'
import type { DmmExtractedGame } from '../src/types'
import { describe, expect, it, vi } from 'vitest'
import { createDmmRuntime } from '../src/runtime'

function createHookEvent(payload: DmmLibraryHookMessageData): MessageEvent<unknown> {
  const event = new MessageEvent('message', { data: payload })
  Object.defineProperty(event, 'source', { value: window })
  return event
}

describe('dmm runtime', () => {
  it.each([false, true])('セット本体を除外し収録作品と通常作品を同期する（通常作品あり: %s）', async (includeSingle) => {
    const parentPack = { storeId: 'cveaa_0113pack', category: 'digital', subcategory: 'pcgame' }
    const children: DmmExtractedGame[] = ['cveaa_0041', 'cveaa_0045', 'cveaa_0049', 'cveaa_0062'].map(storeId => ({
      storeId,
      category: 'digital',
      subcategory: 'pcgame',
      title: storeId,
      imageUrl: '',
      parentPack,
    }))
    const processPacks = vi.fn(async () => children)
    const syncDmmGames = vi.fn(async (_games: DmmExtractedGame[]) => {})
    const runtime = createDmmRuntime({
      initialUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      processPacks,
      syncDmmGames,
      showErrorNotification: vi.fn(),
    })
    runtime.handleHookMessage(createHookEvent({
      source: 'launcherg',
      type: 'launcherg:dmm-library-response',
      pageUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      requestUrl: 'https://dlsoft.dmm.co.jp/ajax/v1/library?page=1',
      payload: {
        error: null,
        body: { library: [
          { productId: parentPack.storeId, libraryProductType: 'set', floor: 'Apcgame', title: '超お得！厳選アトリエかぐやおすすめセット' },
          ...(includeSingle ? [{ productId: 'single', libraryProductType: 'single', floor: 'Apcgame', title: '通常作品' }] : []),
        ] },
      },
    }))

    await runtime.syncLatest()

    expect(processPacks).toHaveBeenCalledTimes(1)
    expect(processPacks).toHaveBeenCalledWith([expect.objectContaining({ ...parentPack, isPack: true })])
    expect(syncDmmGames).toHaveBeenCalledTimes(1)
    expect(syncDmmGames.mock.calls[0][0]).toEqual([
      ...(includeSingle ? [{ storeId: 'single', category: 'digital', subcategory: 'pcgame', title: '通常作品', imageUrl: '' }] : []),
      ...children,
    ])
  })

  it('セット展開の失敗を同期済みにせず同じ購入一覧を再試行する', async () => {
    const processPacks = vi.fn<() => Promise<DmmExtractedGame[]>>()
      .mockRejectedValueOnce(new Error('取得失敗'))
      .mockResolvedValue([{ storeId: 'child', category: 'digital', subcategory: 'pcgame', title: '収録作品', imageUrl: '' }])
    const syncDmmGames = vi.fn(async () => {})
    const showErrorNotification = vi.fn()
    const runtime = createDmmRuntime({ initialUrl: 'https://dlsoft.dmm.co.jp/mylibrary/', processPacks, syncDmmGames, showErrorNotification })
    runtime.handleHookMessage(createHookEvent({
      source: 'launcherg',
      type: 'launcherg:dmm-library-response',
      pageUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      requestUrl: 'https://dlsoft.dmm.co.jp/ajax/v1/library',
      payload: { error: null, body: { library: [{ productId: 'pack', libraryProductType: 'set', floor: 'Apcgame', title: 'セット' }] } },
    }))
    await vi.waitFor(() => expect(showErrorNotification).toHaveBeenCalledTimes(1))
    expect(syncDmmGames).not.toHaveBeenCalled()

    await expect(runtime.syncLatest()).resolves.toMatchObject({ success: true })
    expect(processPacks).toHaveBeenCalledTimes(2)
    expect(syncDmmGames).toHaveBeenCalledTimes(1)
  })

  it('payload 未取得時は再読み込みを促して失敗する', async () => {
    const runtime = createDmmRuntime({
      initialUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      processPacks: vi.fn(async () => []),
      syncDmmGames: vi.fn(async () => {}),
      showErrorNotification: vi.fn(),
    })

    await expect(runtime.syncLatest()).resolves.toEqual({
      success: false,
      message: 'DMM: APIレスポンス未取得。ページを再読み込みしてください',
      error: 'DMM: APIレスポンス未取得。ページを再読み込みしてください',
    })
  })

  it('hook で受けた payload を一度だけ同期する', async () => {
    const syncDmmGames = vi.fn(async () => {})
    const runtime = createDmmRuntime({
      initialUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      processPacks: vi.fn(async () => []),
      syncDmmGames,
      showErrorNotification: vi.fn(),
    })
    const payload: DmmLibraryHookMessageData = {
      source: 'launcherg',
      type: 'launcherg:dmm-library-response',
      pageUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      requestUrl: 'https://dlsoft.dmm.co.jp/ajax/v1/library?page=1',
      payload: {
        error: null,
        body: {
          library: [{
            contentId: 'ncpy_0007',
            productId: 'ncpy_0007',
            libraryProductType: 'single',
            floor: 'Apcgame',
            title: 'Monkeys!',
            packageImageUrl: 'https://pics.dmm.co.jp/digital/pcgame/ncpy_0007/ncpy_0007ps.jpg',
          }],
        },
      },
    }

    runtime.handleHookMessage(createHookEvent(payload))
    await vi.waitFor(() => {
      expect(syncDmmGames).toHaveBeenCalledTimes(1)
    })

    await expect(runtime.syncLatest()).resolves.toEqual({
      success: true,
      message: 'DMM: 最新のAPIレスポンスは同期済みです',
    })
  })

  it('uRL変更時に cache をリセットする', async () => {
    const runtime = createDmmRuntime({
      initialUrl: 'https://dlsoft.dmm.co.jp/mylibrary/?page=1',
      processPacks: vi.fn(async () => []),
      syncDmmGames: vi.fn(async () => {}),
      showErrorNotification: vi.fn(),
    })

    runtime.handleHookMessage(createHookEvent({
      source: 'launcherg',
      type: 'launcherg:dmm-library-response',
      pageUrl: 'https://dlsoft.dmm.co.jp/mylibrary/?page=1',
      requestUrl: 'https://dlsoft.dmm.co.jp/ajax/v1/library?page=1',
      payload: { error: null, body: { library: [] } },
    }))

    runtime.handleUrlChange('https://dlsoft.dmm.co.jp/mylibrary/?page=2')

    await expect(runtime.syncLatest()).resolves.toEqual({
      success: false,
      message: 'DMM: APIレスポンス未取得。ページを再読み込みしてください',
      error: 'DMM: APIレスポンス未取得。ページを再読み込みしてください',
    })
  })
  it('同期中に届いた別ページのレスポンスも順番に同期する', async () => {
    let release!: () => void
    const first = new Promise<void>((resolve) => {
      release = resolve
    })
    const sync = vi.fn().mockImplementationOnce(() => first).mockResolvedValue(undefined)
    const runtime = createDmmRuntime({
      initialUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      processPacks: async () => [],
      syncDmmGames: sync,
      showErrorNotification: vi.fn(),
    })
    const payload = (id: string): DmmLibraryHookMessageData => ({
      source: 'launcherg',
      type: 'launcherg:dmm-library-response',
      pageUrl: 'https://dlsoft.dmm.co.jp/mylibrary/',
      requestUrl: `https://example.test/?page=${id}`,
      payload: { error: null, body: { library: [{ contentId: id, productId: id, libraryProductType: 'single', floor: 'Apcgame', title: id, packageImageUrl: '' }] } },
    })
    runtime.handleHookMessage(createHookEvent(payload('RJ1')))
    await vi.waitFor(() => expect(sync).toHaveBeenCalledTimes(1))
    runtime.handleHookMessage(createHookEvent(payload('RJ2')))
    runtime.handleHookMessage(createHookEvent(payload('RJ3')))
    release()
    await runtime.syncLatest()
    expect(sync).toHaveBeenCalledTimes(3)
    expect(sync.mock.calls.map(call => call[0][0].storeId)).toEqual(['RJ1', 'RJ2', 'RJ3'])
  })
})
