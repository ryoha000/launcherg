import type { AllGameCacheOne } from '@/lib/types'
import { fetch } from '@tauri-apps/plugin-http'
import {
  commandGetAllGameCacheLastUpdated,
  commandGetInvalidThumbnailCacheIds,
  commandRetryMissingCatalogThumbnails,
  commandUpdateAllGameCache,
} from '@/lib/command'
import { scrapeSql } from './scrapeSql'

const STEP = 5000
const MAX_SCRAPE_COUNT = 20

const ALL_GAME_CACHE_BASE_QUERY = `SELECT id, gamename, CASE WHEN dmm_genre='digital' AND dmm_genre_2='pcgame' THEN 'https://pics.dmm.co.jp/digital/pcgame/' || dmm || '/' || dmm || 'pl.jpg'
WHEN dmm_genre='digital' AND dmm_genre_2='doujin' THEN 'https://doujin-assets.dmm.co.jp/digital/game/' || dmm || '/' || dmm || 'pr.jpg'
WHEN dmm_genre='mono' AND dmm_genre_2='pcgame' THEN 'https://pics.dmm.co.jp/mono/game/' || dmm || '/' || dmm || 'pl.jpg'
WHEN dlsite_id IS NOT NULL AND (dlsite_domain='pro' OR dlsite_domain='soft') THEN 'https://img.dlsite.jp/modpub/images2/work/professional/' || left(dlsite_id,2) || LPAD(CAST(CAST(RIGHT(LEFT(dlsite_id, LENGTH(dlsite_id)-3), LENGTH(dlsite_id)-5) AS INTEGER) + 1 AS TEXT), LENGTH(dlsite_id)-5, '0') || '000/' || dlsite_id || '_img_main.jpg'
WHEN dlsite_id IS NOT NULL THEN 'https://img.dlsite.jp/modpub/images2/work/doujin/' || left(dlsite_id,2) || LPAD(CAST(CAST(RIGHT(LEFT(dlsite_id, LENGTH(dlsite_id)-3), LENGTH(dlsite_id)-5) AS INTEGER) + 1 AS TEXT), LENGTH(dlsite_id)-5, '0') || '000/' || dlsite_id || '_img_main.jpg'
WHEN dmm IS NOT NULL THEN 'https://pics.dmm.co.jp/mono/game/' || dmm || '/' || dmm || 'pl.jpg'
WHEN surugaya_1 IS NOT NULL AND TRIM(surugaya_1::text) NOT IN ('', '0') THEN 'https://www.suruga-ya.jp/database/pics/game/' || surugaya_1 || '.jpg'
ELSE '' END AS thumbnail_url FROM gamelist`

export async function scrapeAllGameCacheOnes(ids: number[]) {
  const idGameNamePairs: AllGameCacheOne[] = []
  for (let i = 0; i < ids.length; i += STEP) {
    if (i > 0)
      await new Promise(resolve => setTimeout(resolve, 2000))
    const inQuery = ids.slice(i, i + STEP).map(v => `'${v}'`).join(',')
    const query = `${ALL_GAME_CACHE_BASE_QUERY} WHERE id IN (${inQuery});`
    const rows = await scrapeSql(query, 3)
    idGameNamePairs.push(
      ...rows.map(v => ({ id: +v[0], gamename: v[1], thumbnailUrl: v[2] })),
    )
  }

  return idGameNamePairs
}

export async function scrapeAllGame(idCursor = 0) {
  const idGameNamePairs: AllGameCacheOne[] = []
  for (let i = 0; i < MAX_SCRAPE_COUNT; i++) {
    const query = `${ALL_GAME_CACHE_BASE_QUERY} WHERE id >= ${idCursor} AND id < ${
      idCursor + STEP
    } AND model = 'PC';`
    const rows = await scrapeSql(query, 3)
    if (!rows.length) {
      break
    }
    idGameNamePairs.push(
      ...rows.map(v => ({ id: +v[0], gamename: v[1], thumbnailUrl: v[2] })),
    )
    await new Promise(resolve => setTimeout(resolve, 2000))
    idCursor += STEP
  }

  return idGameNamePairs
}

async function updateCatalogTitles() {
  let objValue: AllGameCacheOne[] = []
  try {
    const lastUpdated = await commandGetAllGameCacheLastUpdated()
    const now = new Date()
    if (now.getTime() - lastUpdated.date.getTime() > 1000 * 60 * 60 * 24 * 1) {
      objValue = await scrapeAllGame(lastUpdated.id + 1)
    }
  }
  catch (e) {
    console.warn(
      'all_game_cache の取得に失敗しました。おそらく初期化されていないため初期化します。',
    )
    console.warn(e)
    const response = await fetch(
      'https://raw.githubusercontent.com/ryoha000/launcherg/main/script/all_games.json',
      { method: 'GET' },
    )
    const initValue = (await response.json()) as AllGameCacheOne[]
    const maxId = initValue.reduce(
      (acc, cur) => (acc > cur.id ? acc : cur.id),
      0,
    )
    objValue = [...initValue, ...(await scrapeAllGame(maxId + 1))]
  }
  await commandUpdateAllGameCache(objValue)
}

export async function initializeAllGameCache(onCatalogReady?: () => Promise<void>) {
  try {
    await updateCatalogTitles()
  }
  finally {
    // オフラインでも、端末に保存済みのカタログで購入作品を照合できる。
    await onCatalogReady?.()
  }

  // 旧データの 0.jpg を最新の作品情報に置き換える。取得失敗時は次回再試行する。
  const invalidIds = await commandGetInvalidThumbnailCacheIds()
  const repairBatchSize = 500
  for (let i = 0; i < invalidIds.length; i += repairBatchSize) {
    if (i > 0)
      await new Promise(resolve => setTimeout(resolve, 2000))
    const refreshed = await scrapeAllGameCacheOnes(invalidIds.slice(i, i + repairBatchSize))
    if (refreshed.length > 0) {
      await commandUpdateAllGameCache(refreshed)
    }
  }
  return commandRetryMissingCatalogThumbnails()
}
