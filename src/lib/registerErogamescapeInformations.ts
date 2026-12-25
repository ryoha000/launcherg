import { commandGetNotRegisteredErogamescapeInformationIds, commandUpsertErogamescapeInformation } from '@/lib/command'
import { workList } from '@/lib/data/queries/workList'
import { scrapeSql } from '@/lib/scrape/scrapeSql'

const batchSize = 5000
let active: Promise<number> | undefined
let requested = false

async function registerMissing() {
  const attempted = new Set<number>()
  let count = 0
  let sent = false
  try {
    do {
      requested = false
      const missing = await commandGetNotRegisteredErogamescapeInformationIds()
      const ids = missing.filter(id => !attempted.has(id))
      for (let start = 0; start < ids.length; start += batchSize) {
        // カタログ取得と同じ単位で分割し、連続したリクエストの間だけ待つ。
        if (sent)
          await new Promise(resolve => setTimeout(resolve, 2000))
        const batch = ids.slice(start, start + batchSize)
        for (const id of batch)
          attempted.add(id)
        const query = `select gamelist.id, gamelist.furigana, gamelist.sellday, gamelist.okazu, brandlist.brandname, brandlist.brandfurigana from gamelist inner join brandlist on brandlist.id = gamelist.brandname where gamelist.id IN (${batch.join(',')});`
        sent = true
        const rows = await scrapeSql(query, 6)
        if (!rows.length)
          continue
        const details = rows.map(row => ({
          erogamescapeId: +row[0],
          gamenameRuby: row[1],
          sellday: row[2],
          isNukige: row[3].includes('t'),
          brandname: row[4],
          brandnameRuby: row[5],
        }))
        await commandUpsertErogamescapeInformation(details)
        workList.applyInformation(details)
        count += rows.length
      }
    } while (requested)
    return count
  }
  finally {
    active = undefined
  }
}

export function registerErogamescapeInformations() {
  // 起動と取り込み完了が重なった場合も、取得中に増えたIDだけを後から補う。
  requested = true
  active ??= Promise.resolve().then(registerMissing)
  return active
}
