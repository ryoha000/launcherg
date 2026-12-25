import type { EgsInfo } from '@launcherg/shared'
import type { KvCache } from '../kv-cache'
import { createKvCache } from '../kv-cache'

const BASE_COL_NUMS = 7
const BULK_CHUNK_SIZE = 200
const ONE_WEEK_MS = 1000 * 60 * 60 * 24 * 7

const BASE_SELECT_COLUMNS = `
  gamelist.id,
  gamelist.gamename,
  gamelist.furigana,
  gamelist.sellday,
  gamelist.okazu,
  brandlist.brandname,
  brandlist.brandfurigana`

interface DmmKey { storeId: string, category: string, subcategory: string }
interface DlsiteKey { storeId: string, category: string }

interface CacheEntry {
  fetchedAt: number
  value: EgsInfo | null
}

function dmmKeyToString(key: DmmKey): string {
  return [key.storeId, key.category, key.subcategory].map(encodeURIComponent).join('|')
}

function dlsiteKeyToString(key: DlsiteKey): string {
  return [key.storeId, key.category].map(encodeURIComponent).join('|')
}

function splitKeyStr(keyStr: string): string[] {
  return keyStr.split('|').map(decodeURIComponent)
}

function buildTuples(keys: string[][]): string {
  return keys.map(arr => `(${arr.map(v => `'${escapeSql(v)}'`).join(', ')})`).join(', ')
}

function toEgsInfo(row: string[]): EgsInfo {
  return {
    erogamescapeId: +row[0],
    gamename: row[1],
    gamenameRuby: row[2],
    sellday: row[3],
    isNukige: row[4]?.includes('t') ?? false,
    brandname: row[5],
    brandnameRuby: row[6],
  }
}

function dmmKeyFromRow(row: string[]): string {
  return [row[7], row[8], row[9]].map(encodeURIComponent).join('|')
}

function dlsiteKeyFromRow(row: string[]): string {
  return [row[7], row[8]].map(encodeURIComponent).join('|')
}

function createCaches() {
  const dmmCache = createKvCache<CacheEntry>('egs:dmm')
  const dlsiteCache = createKvCache<CacheEntry>('egs:dlsite')
  return { dmmCache, dlsiteCache }
}

async function resolveBulk(
  cache: KvCache<CacheEntry>,
  keys: string[],
  keyFromRow: (row: string[]) => string,
  keyColumns: number,
  buildQuery: (tuples: string) => string,
): Promise<Array<EgsInfo | null>> {
  const unique = Array.from(new Set(keys))
  const entries = await cache.getMany(unique)
  const now = Date.now()
  const missing = unique.filter((key) => {
    const cached = entries.get(key)
    return !cached || (!cached.value && now - cached.fetchedAt >= ONE_WEEK_MS)
  })

  for (let start = 0; start < missing.length; start += BULK_CHUNK_SIZE) {
    const chunk = missing.slice(start, start + BULK_CHUNK_SIZE)
    const query = buildQuery(buildTuples(chunk.map(splitKeyStr)))
    const rows = await runEgsQueryAll(query, BASE_COL_NUMS + keyColumns)
    const fetchedAt = Date.now()
    const updates = new Map<string, CacheEntry>()
    for (const key of chunk)
      updates.set(key, { fetchedAt, value: null })
    for (const row of rows) {
      const entry = updates.get(keyFromRow(row))
      if (entry && !entry.value)
        entry.value = toEgsInfo(row)
    }
    await cache.setMany(updates)
    for (const [key, entry] of updates)
      entries.set(key, entry)
  }

  // 応答順と重複の有無にかかわらず、元の購入一覧に対応する順番で返す。
  return keys.map(key => entries.get(key)?.value ?? null)
}

export function createEgsResolver() {
  const { dmmCache, dlsiteCache } = createCaches()
  async function resolveForDmm(storeId: string, category: string, subcategory: string): Promise<EgsInfo | null> {
    const key: DmmKey = { storeId, category, subcategory }
    const keyStr = dmmKeyToString(key)
    const cached = await dmmCache.get(keyStr)
    if (cached) {
      const now = Date.now()
      if (cached.value)
        return cached.value
      if (now - cached.fetchedAt < ONE_WEEK_MS)
        return null
    }
    const query = `select${BASE_SELECT_COLUMNS}
from gamelist
inner join brandlist on brandlist.id = gamelist.brandname
where dmm = '${escapeSql(storeId)}' and dmm_genre = '${escapeSql(category)}' and dmm_genre_2 = '${escapeSql(subcategory)}'
limit 1;`
    const row = await runEgsQuery(query, BASE_COL_NUMS)
    if (!row) {
      await dmmCache.set(keyStr, { fetchedAt: Date.now(), value: null })
      return null
    }
    const resolved: EgsInfo = toEgsInfo(row)
    await dmmCache.set(keyStr, { fetchedAt: Date.now(), value: resolved })
    return resolved
  }

  async function resolveForDlsite(storeId: string, category: string): Promise<EgsInfo | null> {
    const key: DlsiteKey = { storeId, category }
    const keyStr = dlsiteKeyToString(key)
    const cached = await dlsiteCache.get(keyStr)
    if (cached) {
      const now = Date.now()
      if (cached.value)
        return cached.value
      if (now - cached.fetchedAt < ONE_WEEK_MS)
        return null
    }
    const query = `select${BASE_SELECT_COLUMNS}
from gamelist
inner join brandlist on brandlist.id = gamelist.brandname
where dlsite_id = '${escapeSql(storeId)}' and dlsite_domain = '${escapeSql(category)}'
limit 1;`
    const row = await runEgsQuery(query, BASE_COL_NUMS)
    if (!row) {
      await dlsiteCache.set(keyStr, { fetchedAt: Date.now(), value: null })
      return null
    }
    const resolved: EgsInfo = toEgsInfo(row)
    await dlsiteCache.set(keyStr, { fetchedAt: Date.now(), value: resolved })
    return resolved
  }

  function resolveForDmmBulk(items: DmmKey[]) {
    return resolveBulk(dmmCache, items.map(dmmKeyToString), dmmKeyFromRow, 3, tuples => `
select distinct on (gamelist.dmm, gamelist.dmm_genre, gamelist.dmm_genre_2)
${BASE_SELECT_COLUMNS},
  gamelist.dmm,
  gamelist.dmm_genre,
  gamelist.dmm_genre_2
from gamelist
inner join brandlist on brandlist.id = gamelist.brandname
where (gamelist.dmm, gamelist.dmm_genre, gamelist.dmm_genre_2) in (${tuples})
order by gamelist.dmm, gamelist.dmm_genre, gamelist.dmm_genre_2, gamelist.id asc;`)
  }

  function resolveForDlsiteBulk(items: DlsiteKey[]) {
    return resolveBulk(dlsiteCache, items.map(dlsiteKeyToString), dlsiteKeyFromRow, 2, tuples => `
select distinct on (gamelist.dlsite_id, gamelist.dlsite_domain)
${BASE_SELECT_COLUMNS},
  gamelist.dlsite_id,
  gamelist.dlsite_domain
from gamelist
inner join brandlist on brandlist.id = gamelist.brandname
where (gamelist.dlsite_id, gamelist.dlsite_domain) in (${tuples})
order by gamelist.dlsite_id, gamelist.dlsite_domain, gamelist.id asc;`)
  }

  return { resolveForDmm, resolveForDlsite, resolveForDmmBulk, resolveForDlsiteBulk }
}

async function runEgsQuery(query: string, colNums: number): Promise<string[] | null> {
  try {
    const form = new FormData()
    form.append('sql', query)
    const res = await fetch('https://erogamescape.dyndns.org/~ap2/ero/toukei_kaiseki/sql_for_erogamer_form.php', {
      method: 'POST',
      body: form,
    })
    const text = await res.text()
    const rows = parseHtmlTable(text, colNums)
    return rows[0] ?? null
  }
  catch (e) {
    console.warn('EGS query failed', e)
    return null
  }
}

async function runEgsQueryAll(query: string, colNums: number): Promise<string[][]> {
  try {
    const form = new FormData()
    form.append('sql', query)
    const res = await fetch('https://erogamescape.dyndns.org/~ap2/ero/toukei_kaiseki/sql_for_erogamer_form.php', {
      method: 'POST',
      body: form,
    })
    const text = await res.text()
    return parseHtmlTable(text, colNums)
  }
  catch (e) {
    console.warn('EGS query failed', e)
    return []
  }
}

function parseHtmlTable(html: string, colNums: number): string[][] {
  const rows: string[][] = []
  const tableStart = html.indexOf('<table')
  if (tableStart === -1)
    return rows
  const trMatches = html.match(/<tr[\s\S]*?<\/tr>/g) || []
  for (let i = 1; i < trMatches.length; i++) {
    const tr = trMatches[i]
    const cols = [...tr.matchAll(/<td[^>]*>([\s\S]*?)<\/td>/g)].map(m => decodeHtml(m[1].trim()))
    if (cols.length >= colNums) {
      rows.push(cols.slice(0, colNums))
    }
  }
  return rows
}

function decodeHtml(s: string): string {
  return s
    .replace(/<[^>]+>/g, '')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, '\'')
}

function escapeSql(s: string): string {
  return s.replace(/'/g, '\'\'')
}
