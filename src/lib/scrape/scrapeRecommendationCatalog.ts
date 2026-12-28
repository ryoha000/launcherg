import { scrapeSql } from './scrapeSql'

export interface CatalogRows {
  scores: string[][]
  series: string[][]
  povs: string[][]
}

// 全利用者に共通の3クエリ。所持作品のIDやユーザー名は含めない。
// 得点は100 IDずつ束ね、POVはAを2票、Bを1票として上位から作品の特徴を抽出する。
export async function scrapeRecommendationCatalog(): Promise<CatalogRows> {
  const pause = () => new Promise(resolve => setTimeout(resolve, 1500))
  const scores = await scrapeSql(`SELECT string_agg(id::text || ':' || median || ':' || count2, ',' ORDER BY id)
 FROM gamelist WHERE median BETWEEN 0 AND 100 AND count2 > 0 GROUP BY id / 100 ORDER BY id / 100`, 1, true)
  await pause()
  const series = await scrapeSql(`SELECT l.id,l.name,string_agg(g.id::text || ':' || to_char(g.sellday,'YYYYMMDD'), ',' ORDER BY g.sellday,g.id)
 FROM gamegrouplist l JOIN belong_to_gamegroup_list b ON b.gamegroup=l.id JOIN gamelist g ON g.id=b.game
 WHERE l.name LIKE '%シリーズ%' AND g.sellday IS NOT NULL GROUP BY l.id,l.name HAVING count(*)>1 ORDER BY l.id`, 3, true)
  await pause()
  const povs = await scrapeSql(`SELECT p.id,coalesce(nullif(p.system_title,''),p.title),string_agg(q.game::text,',' ORDER BY q.game)
 FROM (SELECT game,pov,row_number() OVER (PARTITION BY game ORDER BY sum(CASE WHEN rank='A' THEN count*2 ELSE count END) DESC,pov) AS n
 FROM povgroups_toukei WHERE rank IN ('A','B') GROUP BY game,pov HAVING sum(count)>=3) q
 JOIN povlist p ON p.id=q.pov WHERE q.n<=18 AND p.system_group IN ('ジャンル','背景','シナリオ','傾向','主人公','女の子キャラクター','キャラクター','ここがいい','音','グラフィック','ゲーム性') GROUP BY p.id,p.title,p.system_title ORDER BY p.id`, 3, true)
  return { scores, series, povs }
}
