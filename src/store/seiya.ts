import type { SeiyaDataPair } from '@/lib/types'
import { commandGetNearestKeyAndDistance } from '@/lib/command'
import { getSeiyaDataPairs } from '@/lib/scrape/scrapeSeiya'
import { createLocalStorageCache } from '@/lib/utils'

// Rust 側のタイトル照合と同じく、全角英数字を半角に変換してから小文字化する。
function normalize(value: string) {
  return value.replace(/[\uFF10-\uFF19\uFF21-\uFF3A]/giu, c => String.fromCharCode(c.charCodeAt(0) - 0xFEE0)).toLowerCase()
}

function createSeiya() {
  const getter = createLocalStorageCache<'master', SeiyaDataPair[]>(
    'seiya-cache',
    getSeiyaDataPairs,
  )

  let current: SeiyaDataPair[] | undefined
  const exact = new Map<string, string>()
  const results = new Map<string, Promise<string>>()
  const getUrl = async (gamename: string) => {
    const pairs = await getter('master')
    if (pairs !== current) {
      current = pairs
      results.clear()
      exact.clear()
      for (const [name, url] of pairs) {
        const key = normalize(name)
        if (!exact.has(key))
          exact.set(key, url)
      }
    }
    const key = normalize(gamename)
    const link = exact.get(key)
    if (link !== undefined)
      return normalize(link)
    const cached = results.get(key)
    if (cached)
      return cached

    // 同じ作品の詳細を再表示するたびに攻略一覧を丸ごと IPC に渡さない。
    const request = commandGetNearestKeyAndDistance(gamename, pairs).then(([url]) => url)
    results.set(key, request)
    try {
      return await request
    }
    catch (error) {
      if (results.get(key) === request)
        results.delete(key)
      throw error
    }
  }

  return {
    getUrl,
  }
}

export const seiya = createSeiya()
