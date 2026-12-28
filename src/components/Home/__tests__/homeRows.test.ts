import { expect, it } from 'vitest'
import { recommend } from '@/lib/ratings'
import { fitCovers, homeCandidates, homeRecommendations, rowCounts } from '../homeRows'

const now = new Date('2026-12-26T12:00:00').getTime()
const game = (id: string, date: string) => ({ id, title: id, registeredAt: date, lastPlayAt: date })

it('起動順は登録日と独立し、非表示・未起動作品を除く。最近の追加には未インストールも含む', () => {
  const works = [
    { ...game('隠す', '2026-12-26 11:00:00'), isHidden: true },
    { ...game('購入のみ', '2026-12-25 11:00:00'), lastPlayAt: null },
    game('先週', '2026-12-19 10:00:00'),
    { ...game('旧作', '2020-02-01 10:00:00'), lastPlayAt: '2026-12-26 09:00:00' },
    game('以前', '2026-11-26 11:59:59'),
    game('昨日', '2026-12-25 09:00:00'),
  ]
  const { played, added } = homeCandidates(works, '', now)
  expect(played.map(item => item.id)).toEqual(['旧作', '昨日', '先週'])
  expect(added.map(item => item.id)).toEqual(['購入のみ', '昨日', '先週'])
})

it('初回一括分を除外し、重複除去に必要な直近8本だけを保持する', () => {
  const works = Array.from({ length: 15 }, (_, i) => game(String(i), `2026-12-${10 + i} 10:00:00`))
  expect(homeCandidates(works, works[12].registeredAt, now).added.map(w => w.id)).toEqual(['14', '13'])
  const { played, added } = homeCandidates(works, '', now)
  expect(added).toHaveLength(8)
  expect(added.filter(w => !played.includes(w)).map(w => w.id)).toEqual(['11', '10', '9', '8', '7'])
})

it('横長・縦長・画像なしの高さを揃え、横幅を超えずに縮小する', () => {
  const works = [
    { id: 'a', title: '横', thumbnail: { path: 'a', width: 1600, height: 900 } },
    { id: 'b', title: '縦', thumbnail: { path: 'b', width: 300, height: 400 } },
    { id: 'c', title: '仮' },
  ]
  expect(fitCovers(works, 900, 144).map(c => c.width)).toEqual([256, 108, 192])
  const cards = fitCovers(works, 400, 112)
  expect(new Set(cards.map(c => c.height)).size).toBe(1)
  expect(cards[0].height).toBeLessThan(112)
  expect(cards.reduce((n, c) => n + c.width, 24)).toBeLessThanOrEqual(400)
})

it('ホームは推薦理由ごとに最上位の1本を選び、10位より下の理由も表示する', () => {
  const works = Array.from({ length: 15 }, (_, i) => ({
    id: String(i),
    title: String(i),
    erogamescapeId: i + 1,
    brandname: i < 11 ? '春' : i < 13 ? '夏' : '秋',
  }))
  const { picks } = recommend({
    username: 'テスト',
    updated: 0,
    ratings: ['春', '夏'].map((brand, i) => ({
      id: i + 100,
      title: brand,
      brand,
      score: 95,
      median: null,
      date: '',
      comment: '',
      writers: [1],
    })),
    writers: [{ id: 1, name: '作者', games: [14, 15] }],
    writersIncomplete: false,
  }, works)
  // 同点では評価本数の多い作者が先頭。ブランドごとの候補は元の順位を保つ。
  expect(homeRecommendations(picks, [], 5).map(p => p.work.id)).toEqual(['13', '0', '11'])
  expect(homeRecommendations(picks, [works[0]], 2).map(p => p.work.id)).toEqual(['13', '1'])
  expect(picks).toHaveLength(15)
})

it('コンテンツ幅に従って表示本数を制限する', () => {
  expect([780, 779, 609, 444, 289].map(rowCounts)).toEqual([
    { played: 3, added: 5 },
    { played: 3, added: 4 },
    { played: 2, added: 3 },
    { played: 2, added: 2 },
    { played: 1, added: 2 },
  ])
})
