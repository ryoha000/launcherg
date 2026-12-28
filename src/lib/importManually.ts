/** 数値はカタログID、文字列は作品名。URLらしい入力は作品名として検索しない。 */
export function parseCatalogSearch(input: string): string | number | null {
  const value = input.trim()
  const digits = value.replace(/[\uFF10-\uFF19]/g, ch => String.fromCharCode(ch.charCodeAt(0) - 0xFEE0))
  if (/^\d+$/.test(digits))
    return catalogId(digits)
  if (!/^https?:\/\//i.test(value))
    return value

  try {
    const url = new URL(value)
    if (!/^(?:www\.)?erogamescape\.(?:org|dyndns\.org)$/.test(url.hostname) || !url.pathname.endsWith('/game.php'))
      return null
    return catalogId(url.searchParams.get('game') ?? '')
  }
  catch {
    return null
  }
}

function catalogId(value: string) {
  const id = Number(value)
  return /^\d+$/.test(value) && id > 0 && id <= 2147483647 ? id : null
}
