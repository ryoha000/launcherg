import { describe, expect, it } from 'vitest'
import { parseCatalogSearch } from '@/lib/importManually'

describe('カタログ検索', () => {
  it.each([
    [' サクラノ ', 'サクラノ'],
    ['100%!!', '100%!!'],
    ['7days', '7days'],
    [' １７９０９ ', 17909],
    ['https://erogamescape.org/~ap2/ero/toukei_kaiseki/game.php?game=17909&mode=1', 17909],
    ['http://erogamescape.dyndns.org/~ap2/ero/toukei_kaiseki/game.php?game=42#top', 42],
    ['https://erogamescape.org/game.php?game=1e2', null],
    ['https://example.com/game.php?game=42', null],
    ['https://', null],
    ['0', null],
    ['2147483648', null],
    [' ', ''],
  ])('入力「%s」を作品名・ID・無効な入力に振り分ける', (input, expected) => {
    expect(parseCatalogSearch(input)).toBe(expected)
  })
})
