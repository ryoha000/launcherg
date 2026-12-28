import type { Rating, RatingProfile } from '@/lib/ratings'
import { describe, expect, it } from 'vitest'
import { groupRecommendations, recommend, recommendationCards } from '@/lib/ratings'
import { indexCatalog } from '@/lib/recommendationCatalog'

function rating(id: number, score: number, extra: Partial<Rating> = {}): Rating {
  return {
    id,
    score,
    median: 75,
    title: `評価済み${id}`,
    brand: '春',
    writers: [10],
    date: '',
    comment: '',
    ...extra,
  }
}
const work = (id: number, brandname = '春', title = `作品${id}`) => ({ id: String(id), title, erogamescapeId: id, brandname })
const profile: RatingProfile = {
  username: 'テスト',
  updated: 0,
  writersIncomplete: false,
  ratings: [rating(1, 95), rating(2, 85), rating(3, 50, { brand: '秋', writers: [20] })],
  writers: [{ id: 10, name: '脚本家', games: [4] }, { id: 20, name: '別の脚本家', games: [7] }],
}
const catalog = indexCatalog({
  scores: [['4:80:100,5:80:100,6:80:5,7:80:100,8:81:100,9:81:100,10:81:100,11:81:100,12:81:100,13:81:100,14:81:100']],
  series: [['1', '春シリーズ', '1:20100101,8:20120101'], ['2', '夏シリーズ', '9:20130101,10:20140101'], ['3', '秋シリーズ', '3:20150101,11:20160101']],
  povs: [['1', '学園', '1,2,12'], ['2', '成長', '1,2,12'], ['3', '冒険', '1,12'], ['4', '家族', '2,13']],
})

describe('公開統計を使ったおすすめ', () => {
  it('同じ評価をブランドと脚本で二重加点せず、同じ中央値なら票数の多い作品を優先する', () => {
    const { picks } = recommend(profile, [work(6), work(5), work(4)], catalog)
    expect(picks.map(p => p.work.erogamescapeId)).toEqual([4, 5, 6])
    expect(picks[0].rank).toBe(picks[1].rank)
    expect(picks[1].rank).toBeGreaterThan(picks[2].rank)
    expect(groupRecommendations(picks, '積んでいる名作')[0].picks).toEqual(picks.slice(0, 2))
  })

  it('低評価の脚本はマイナスに反映し、推薦理由に出さない', () => {
    const { picks } = recommend(profile, [work(7), work(5)], catalog)
    expect(picks[0].rank).toBeGreaterThan(picks[1].rank)
    expect(groupRecommendations(picks, 'シナリオ担当別')).toEqual([])
  })

  it('高評価作品の続編と、前作をまだ遊んでいない続編を区別する', () => {
    const { picks } = recommend(profile, [work(8), work(9), work(10)], catalog)
    expect(groupRecommendations(picks, '好きなシリーズの続き')[0].reason.ratings).toEqual([profile.ratings[0]])
    expect(picks[0].work.erogamescapeId).toBe(8)
    expect(picks[1].work.erogamescapeId).toBe(9)
    expect(picks[2]).toMatchObject({ work: { erogamescapeId: 10 }, waiting: true })
    const after = recommend(profile, [{ ...work(9), lastPlayAt: '2026-01-01' }, work(10)], catalog)
    expect(after.picks[0].work.erogamescapeId).toBe(10)
    expect(after.picks[0].waiting).toBe(false)
    expect(after.picks[0].rank).toBeGreaterThan(picks[2].rank)
  })

  it('低評価でシリーズが苦手と明記した感想は、同じシリーズにだけ使う', () => {
    const ratings = [rating(1, 95), rating(3, 72, { comment: 'このシリーズは自分の好みに合わない' })]
    const { picks } = recommend({ ...profile, ratings }, [work(11), work(5)], catalog)
    expect(picks.map(p => p.work.erogamescapeId)).toEqual([5])
  })

  it('高評価作の共通POVと複数本の傾向を分け、未開拓ブランドからも提案する', () => {
    const { picks } = recommend(profile, [work(12, '冬'), work(13, '冬')], catalog)
    const similar = groupRecommendations(picks, '好きな作品に似ている')
    expect(similar).toHaveLength(1)
    // 「冒険」は「学園」「成長」よりも珍しいため、共通点の先頭に出る。
    expect(similar[0].picks[0].sharedPovs).toEqual(['冒険', '学園', '成長'])
    expect(groupRecommendations(picks, '好みに合うPOV').map(g => g.reason.count)).toEqual([2, 2])
    expect(groupRecommendations(picks, '未開拓のブランド')[0].picks).toHaveLength(2)
  })

  it('同じ作品が複数のPOVに一致しても1枚にまとめ、絞り込むと別の理由を表示する', () => {
    const { picks } = recommend(profile, [work(12), work(5)], catalog)
    const cards = recommendationCards(picks, '好みに合うPOV')
    expect(cards).toHaveLength(1)
    expect(cards[0].pick.work.erogamescapeId).toBe(12)
    for (const key of ['pov:1', 'pov:2']) {
      const filtered = recommendationCards(picks, '好みに合うPOV', key)
      expect(filtered).toHaveLength(1)
      expect(filtered[0].reason?.key).toBe('similar:1')
    }
    expect(recommendationCards(picks, 'おすすめ順').map(c => c.pick)).toEqual(picks)
  })

  it('頻出POVが4つ重なる作品より、特徴的な組み合わせを共有する作品を類似元にする', () => {
    const common = '1,2,12,20,21,22,23,24,25,26,27,28,29'
    const stats = indexCatalog({
      scores: [['12:80:100']],
      series: [['1', '別シリーズ', '20:20100101,21:20120101']],
      povs: [
        ['1', '世界観', common],
        ...['シナリオ', '音楽', 'CG'].map((label, i) => [String(i + 2), label, common.replace(',2,', ',')]),
        ['5', '戦闘', '2,12'],
        ['6', 'SF', '2,12'],
      ],
    })
    const { picks } = recommend(profile, [work(12)], stats)
    expect(picks[0].sharedPovs).toEqual(['戦闘', 'SF', '世界観'])
    expect(groupRecommendations(picks, '好きな作品に似ている')[0].reason.key).toBe('similar:2')
  })

  it('同一シリーズの上位を離し、シリーズ別では両方を残す', () => {
    const others = Array.from({ length: 8 }, (_, i) => work(i + 20, '冬'))
    const stats = indexCatalog({
      scores: [['8:85:100,14:84:100'], ...others.map(w => [`${w.erogamescapeId}:84:100`])],
      series: [['1', '春シリーズ', '1:20100101,8:20120101,14:20130101']],
      povs: [['1', '学園', '1,8,14']],
    })
    const { picks } = recommend(profile, [work(8), work(14), ...others], stats)
    expect(picks[0].work.erogamescapeId).toBe(8)
    expect(picks[8].work.erogamescapeId).toBe(14)
    expect(recommendationCards(picks, '好きなシリーズの続き', 'series:1').map(c => c.pick.work.erogamescapeId)).toEqual([8, 14])
    expect(recommend(profile, [work(8), work(14)], stats).picks).toHaveLength(2)
  })

  it('類似元が同じ作品の間に別の作品を挟む', () => {
    const stats = indexCatalog({
      scores: [['12:85:100,13:84:100,14:81:100']],
      series: [['1', '別シリーズ', '20:20100101,21:20120101']],
      povs: ['学園', '成長', '冒険'].map((label, i) => [String(i + 1), label, '1,12,13']),
    })
    const { picks } = recommend(profile, [work(12), work(13), work(14)], stats)
    expect(picks.map(p => p.work.erogamescapeId)).toEqual([12, 14, 13])
  })

  it('個人の評価が後押しする候補を少数混ぜ、票数不足や大差のある作品は押し上げない', () => {
    const others = Array.from({ length: 10 }, (_, i) => work(i + 20, '冬'))
    function position(median: number, votes: number) {
      const stats = indexCatalog({
        scores: [[`5:${median}:${votes}`], ...others.map(w => [`${w.erogamescapeId}:85:100`])],
        series: [['1', '別シリーズ', '30:20100101,31:20120101']],
        povs: [['1', '学園', '1,2']],
      })
      const { picks } = recommend(profile, [work(5), ...others], stats)
      return picks.findIndex(p => p.work.erogamescapeId === 5) + 1
    }
    expect(position(77, 100)).toBe(8)
    expect(position(77, 9)).toBe(11)
    expect(position(70, 100)).toBe(11)
  })

  it('同一ブランドの別版・プレイ済みの別ID・特典やパッチを除く', () => {
    const { picks } = recommend(profile, [
      work(4, '春', '評価済み１ DL版'),
      work(5, '春', '同名'),
      work(6, '春', '同名【通常版】'),
      work(7, '春', '追加パッチ'),
      work(8, '春', '特典ディスク'),
      { ...work(9, '春', '起動済み'), lastPlayAt: '2026-01-01' },
      work(14, '春', '起動済み'),
    ], catalog)
    expect(picks.map(p => p.work.erogamescapeId)).toEqual([5])
  })

  it('非表示しかないときは集計からの推測で推薦を作らない', () => {
    const works = [...profile.ratings.map(r => ({ ...work(r.id), isHidden: true })), work(12)]
    expect(recommend(profile, works, catalog).picks).toEqual([])
  })
})
