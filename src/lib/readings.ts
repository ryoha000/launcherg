import { toHiragana, toRomaji } from 'wanakana'

export type Reading = [hiragana: string, romaji: string]

export function createReadingConverter() {
  // 促音・拗音・「ん」直後の母音は、前後でローマ字が変わるのでまとめて変換する。
  // 対応する音節だけをキャッシュし、単語ごとの変換規則は wanakana に委ねる。
  const syllables = new Map<string, string>()
  function syllable(text: string) {
    let converted = syllables.get(text)
    if (converted === undefined) {
      converted = toRomaji(text).toLowerCase()
      syllables.set(text, converted)
    }
    return converted
  }
  return (value: string): Reading => {
    const hiragana = /^[\u3041-\u3096ー0-9]+$/u.test(value) ? value : toHiragana(value).toLowerCase()
    // カタカナの長音はローマ字化とひらがな化で母音が異なる場合がある。
    if (/^[\u3041-\u3096\u30A1-\u30F4ー0-9]+$/u.test(value) && !/[\u30A1-\u30F4]ー/u.test(value) && !hiragana.includes('っっ')) {
      const romaji = hiragana.replace(/っ?(?:ん[あいうえおやゆよ]|[\u3041-\u3096][ぁぃぅぇぉゃゅょ]?|[0-9ー])/gu, syllable)
      return [hiragana, romaji]
    }
    return [hiragana, toRomaji(value).toLowerCase()]
  }
}
