import { expect, it } from 'vitest'
import { toHiragana, toRomaji } from 'wanakana'
import { createWorkFilter } from '@/lib/filter'
import { createReadingConverter } from '@/lib/readings'

it('文字種や末尾の続編番号にかかわらず元の読み変換と一致する', () => {
  const reading = createReadingConverter()
  for (const title of ['ひらがな', 'まほうのぼうけん', 'がっこう', 'チューン', 'スキップっ', 'っ', 'ゔぁ', 'ー', 'ニャー', 'ん', 'ﾟ', 'Aゲーム', 'Test12', '1っ2', '漢字', '']) {
    for (const suffix of ['', '1', '0123', '２', ' 123', '1.5']) {
      const value = title + suffix
      expect(reading(value), value).toEqual([toHiragana(value).toLowerCase(), toRomaji(value).toLowerCase()])
    }
  }
})

it('読みの組み合わせを変えても促音・拗音・長音が単語単位の変換と一致する', () => {
  const reading = createReadingConverter()
  const kana = 'ぁあいうえおぃぅぇぉかきくけこしじちにひみりんゔゃゅょやゆよっー12ゕゖチキカアオウィョッヴン'
  let seed = 42
  for (let i = 0; i < 2500; i++) {
    let value = ''
    for (let j = 0; j < 10; j++) {
      seed = seed * 16807 % 2147483647
      value += kana[seed % kana.length]
    }
    expect(reading(value), value).toEqual([toHiragana(value).toLowerCase(), toRomaji(value).toLowerCase()])
  }
})

it('促音の変換で隣り合う数字やローマ字を含む読みでも検索結果を変えない', () => {
  for (const gamenameRuby of ['1っ2', 'テスト2', 'さくひん00045', 'けっか', '続編2', 'ぱーと１２']) {
    const work = { id: 'a', title: '', gamenameRuby }
    const filter = createWorkFilter([work])
    const variants = [gamenameRuby, toHiragana(gamenameRuby), toRomaji(gamenameRuby)]
    for (const value of variants) {
      const keyword = value.toLowerCase()
      expect(filter.search(keyword).matches(work), value).toBe(true)
    }
  }
})
