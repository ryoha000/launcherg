import type { Rating, RatingProfile } from '@/lib/ratings'
import { describe, expect, it } from 'vitest'
import { FILTER_BY_ATTRIBUTE } from '@/components/Sidebar/searchAttributes'
import { createWorkSorter } from '@/components/Sidebar/sort'
import { groupRatings, groupRecommendations, preferences, recommend, visibleRatings } from '@/lib/ratings'

const first: Rating = { id: 1, title: '春', brand: '四季', date: '2024-05-01', score: 100, median: 90, writers: [10], comment: '' }
const second = { ...first, id: 2, title: '夏', date: '2025-08-01', score: 96, median: 70 }
const third = { ...first, id: 3, title: '秋', date: '', score: 0, median: null, brand: '', writers: [] }
const ratings = [third, second, first]
const profile: RatingProfile = { username: 'テスト', ratings, writers: [{ id: 10, name: '作者', games: [1, 2, 4] }], writersIncomplete: false, updated: 0 }

describe('マイベスト', () => {
  it('100点は独立し0点も評価に含める', () => {
    expect(groupRatings(ratings, '点数順').map(([label]) => label)).toEqual(['100点', '95〜99点', '0〜4点'])
  })

  it('登録日と年を新しい順に並べ、日付なしは末尾に残す', () => {
    expect(groupRatings(ratings, '年別').map(([label]) => label)).toEqual(['2025年', '2024年', '日付不明'])
    expect(groupRatings(ratings, '登録日順').map(([label]) => label)).toEqual(['2025年08月', '2024年05月', '日付不明'])
  })

  it('自分の点数が中央値を上回る幅の大きい順に並べる', () => {
    expect(groupRatings(ratings, '中央値との差順').flatMap(([, rows]) => rows)).toEqual([second, first, third])
  })

  it('非表示作品を除外し、所持していない評価済み作品は残す', () => {
    expect(visibleRatings(ratings, [{ id: 'a', title: '春', erogamescapeId: 1, isHidden: true }])).toEqual([third, second])
  })

  it('作者とブランドで未起動作品を推薦し、評価済み・非表示・重複を除く', () => {
    const works = [1, 2, 3, 4, 5, 6, 7, 4].map((id, index) => ({
      id: String(index),
      title: `作品${id}`,
      erogamescapeId: id,
      brandname: id === 4 ? '別' : '四季',
      isHidden: id === 6,
      lastPlayAt: id === 7 ? '2026-04-01' : null,
    }))
    const { picks, threshold } = recommend(profile, works)
    expect(threshold).toBe((100 + 96 + 0) / 3)
    expect(picks.map(p => p.work.erogamescapeId)).toEqual([4, 5])
    expect(picks.map(p => p.reason.label)).toEqual(['脚本・作者', '四季'])
    expect(picks[0].reason).toMatchObject({ count: 2, average: 98 })
  })

  it('上位10件以降も残し、複数の推薦理由から同じ候補と評価の根拠をたどれる', () => {
    const works = Array.from({ length: 12 }, (_, i) => ({
      id: String(i),
      title: `作品${i}`,
      erogamescapeId: 4 + i,
      brandname: '四季',
    }))
    const { picks } = recommend(profile, works)
    expect(picks).toHaveLength(12)
    expect(picks[0].matches.map(reason => reason.key)).toEqual(['brand:四季', 'writer:10'])
    const brands = groupRecommendations(picks, 'ブランド別')
    const writers = groupRecommendations(picks, 'シナリオ担当別')
    expect(brands[0].picks).toEqual(picks)
    expect(writers[0].picks).toEqual([picks[0]])
    expect(writers[0].reason.ratings).toEqual([first, second])
  })

  it('同名の担当者はIDで分け、非表示作品を推薦理由の平均と評価一覧から除く', () => {
    const { picks } = recommend({
      ...profile,
      ratings: [first, { ...second, writers: [10, 11] }],
      writers: [...profile.writers, { id: 11, name: '作者', games: [4] }],
    }, [
      { id: 'a', title: '春', isHidden: true, erogamescapeId: 1 },
      { id: 'b', title: '新作', erogamescapeId: 4 },
    ])
    const groups = groupRecommendations(picks, 'シナリオ担当別')
    expect(groups.map(g => g.reason.key)).toEqual(['writer:10', 'writer:11'])
    expect(groups[0].reason).toMatchObject({ count: 1, average: 96, ratings: [{ id: 2 }] })
    expect(groupRecommendations(picks, 'ブランド別')).toEqual([])
  })

  it('おすすめの表示に使う基準点は本人の平均点を60〜85点に収めた値で、判定にも同じ値を使う', () => {
    for (const [score, expected] of [[50, 60], [78.5, 78.5], [95, 85]]) {
      const { threshold, favorite } = preferences([{ ...first, score }])
      expect(threshold).toBe(expected)
      expect(favorite({ count: 2, sum: expected * 2 })).toBe(true)
      expect(favorite({ count: 2, sum: expected * 2 - 1 })).toBe(false)
    }
  })

  it('サイドバーの絞り込みと再同期後の並べ替えで0点と未評価を区別する', () => {
    const items = [{ id: 'a', title: '未評価' }, { id: 'b', title: '零', myScore: 0 }, { id: 'c', title: '九十', myScore: 90 }]
    expect(FILTER_BY_ATTRIBUTE.rated(items)).toEqual(items.slice(1))
    expect(FILTER_BY_ATTRIBUTE.unrated(items)).toEqual([items[0]])
    const sort = createWorkSorter()
    expect(sort(items, 'score-desc').flatMap(g => g.elements)).toEqual([items[2], items[1], items[0]])
    expect(sort([{ ...items[0], myScore: 100 }, ...items.slice(1)], 'score-desc')[0].label).toBe('100点')
    expect(sort(items, 'score-asc').flatMap(g => g.elements)).toEqual([items[1], items[2], items[0]])
  })
})
