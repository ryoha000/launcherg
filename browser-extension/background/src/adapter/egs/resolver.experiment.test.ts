import { afterEach, describe, expect, it, vi } from 'vitest'
import { createEgsResolver } from './resolver'

describe('一時的な通信失敗の負のキャッシュ比較', () => {
  afterEach(() => vi.restoreAllMocks())

  for (const skipFailedWrite of [false, true]) {
    it(`${skipFailedWrite ? '失敗時は保存しない' : '現行'}: 通信回復後に同じ作品を再照会する`, async () => {
      const memory: Record<string, unknown> = {}
      let transientFailure = false
      vi.mocked(chrome.storage.local.get).mockImplementation(((keys: string[], callback: (items: Record<string, unknown>) => void) => {
        callback(Object.fromEntries(keys.map(key => [key, memory[key]])))
      }) as typeof chrome.storage.local.get)
      vi.mocked(chrome.storage.local.set).mockImplementation(((items: Record<string, unknown>, callback?: () => void) => {
        // 改善案を隔離ストレージで模擬する。アプリ本体の設定・保存領域は使わない。
        if (!(skipFailedWrite && transientFailure))
          Object.assign(memory, items)
        callback?.()
      }) as typeof chrome.storage.local.set)
      const rows = ['29245', 'Fixture', 'Fixture', '2020-04-10', 't', 'Brand', 'Brand', 'RJ278019', 'maniax']
      const body = `<table><tr><th>header</th></tr><tr>${rows.map(col => `<td>${col}</td>`).join('')}</tr></table>`
      const request = vi.spyOn(globalThis, 'fetch').mockImplementation(async () => {
        if (!transientFailure) {
          transientFailure = true
          throw new Error('simulated offline')
        }
        transientFailure = false
        return { text: async () => body } as Response
      })
      const resolver = createEgsResolver()
      const items = [{ storeId: 'RJ278019', category: 'maniax' }]
      expect(await resolver.resolveForDlsiteBulk(items)).toEqual([null])
      const retry = await resolver.resolveForDlsiteBulk(items)
      expect(request).toHaveBeenCalledTimes(skipFailedWrite ? 2 : 1)
      expect(retry[0]?.erogamescapeId ?? null).toBe(skipFailedWrite ? 29245 : null)
    })

    it(`${skipFailedWrite ? '失敗時は保存しない' : '現行'}: 正常な未検出はキャッシュする`, async () => {
      const memory: Record<string, unknown> = {}
      vi.mocked(chrome.storage.local.get).mockImplementation(((keys: string[], callback: (items: Record<string, unknown>) => void) => {
        callback(Object.fromEntries(keys.map(key => [key, memory[key]])))
      }) as typeof chrome.storage.local.get)
      vi.mocked(chrome.storage.local.set).mockImplementation(((items: Record<string, unknown>, callback?: () => void) => {
        Object.assign(memory, items)
        callback?.()
      }) as typeof chrome.storage.local.set)
      const request = vi.spyOn(globalThis, 'fetch').mockResolvedValue({ text: async () => '<table><tr><th>header</th></tr></table>' } as Response)
      const resolver = createEgsResolver()
      const items = [{ storeId: 'RJ278019', category: 'maniax' }]
      expect(await resolver.resolveForDlsiteBulk(items)).toEqual([null])
      expect(await resolver.resolveForDlsiteBulk(items)).toEqual([null])
      expect(request).toHaveBeenCalledTimes(1)
    })
  }
})
