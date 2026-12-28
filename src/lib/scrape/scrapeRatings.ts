import type { Rating, Writer } from '@/lib/ratings'
import { scrapeSql } from './scrapeSql'

const batch = 500
const pause = () => new Promise(resolve => setTimeout(resolve, 1500))

function parseIds(value: string) {
  return value.split(',').map(Number).filter(id => Number.isSafeInteger(id) && id > 0)
}

export async function scrapeRatings(username: string) {
  if (!username || username.includes('\\') || /\p{Cc}/u.test(username))
    throw new Error('ユーザー名を確認してください。')
  const uid = username.replaceAll('\'', '\'\'')
  const ratings: Rating[] = []
  let total = 0
  do {
    if (ratings.length)
      await pause()
    const rows = await scrapeSql(`SELECT g.id, g.gamename, g.median, b.brandname, u.tokuten,
      coalesce(u.tourokubi::date, u.play_tourokubi::date, u.timestamp::date), u.hitokoto,
      (SELECT string_agg(distinct s.creater::text, ',') FROM shokushu s
        WHERE s.game=g.id AND s.shubetu=2) AS writers, count(*) over()
      FROM userreview u JOIN gamelist g ON g.id=u.game LEFT JOIN brandlist b ON b.id=g.brandname
      WHERE u.tokuten BETWEEN 0 AND 100 AND u.uid='${uid}'
      ORDER BY u.game LIMIT ${batch} OFFSET ${ratings.length}`, 9, true)
    if (!rows.length && !ratings.length)
      throw new Error('公開されている点数が見つかりません。批評空間のユーザー名を確認してください。')
    total ||= Number(rows[0]?.[8])
    if (!Number.isSafeInteger(total) || total <= 0 || rows.length !== Math.min(batch, total - ratings.length))
      throw new Error('評価をすべて取得できませんでした。時間をおいて再度同期してください。')
    for (const [id, title, median, brand, score, date, comment, writers, count] of rows) {
      if (!Number.isSafeInteger(+id) || +id < 1 || !title || !score || !Number.isInteger(+score) || +score < 0 || +score > 100 || +count !== total)
        throw new Error('評価データの形式を確認できませんでした。')
      ratings.push({ id: +id, title, median: median === '' ? null : +median, brand, score: +score, date, comment, writers: parseIds(writers) })
    }
  } while (ratings.length < total)
  if (new Set(ratings.map(r => r.id)).size !== total)
    throw new Error('同期中に評価が変更されました。もう一度お試しください。')

  // 所持作品の一覧は送信せず、低評価を含む全ライターの担当作品をまとめて取得する。
  const ids = [...new Set(ratings.flatMap(r => r.writers))]
  const writers: Writer[] = []
  let writersIncomplete = false
  try {
    for (let i = 0; i < ids.length; i += batch) {
      await pause()
      const rows = await scrapeSql(`SELECT c.id, c.name, string_agg(distinct s.game::text, ',')
        FROM shokushu s JOIN createrlist c ON c.id=s.creater
        WHERE s.shubetu=2 AND s.creater IN (${ids.slice(i, i + batch).join(',')})
        GROUP BY c.id,c.name`, 3, true)
      for (const [id, name, games] of rows)
        writers.push({ id: +id, name, games: parseIds(games) })
    }
    writersIncomplete = writers.length < ids.length
  }
  catch {
    writersIncomplete = true
  }
  return { username, updated: Date.now(), ratings, writers, writersIncomplete }
}
