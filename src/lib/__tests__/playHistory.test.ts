import type { PlayRecord } from '../command'
import { expect, it } from 'vitest'
import { duration, interruption, reviewsByDay, summarize } from '../playHistory'

const record: PlayRecord = {
  workId: 'a',
  session: '1',
  seconds: 39,
  day: '2026-12-31',
  first: '23:59:21',
  last: '24:00:00',
  started: true,
  active: false,
  legacy: false,
}
const rows = [
  record,
  { ...record, day: '2027-01-01', started: false, first: '00:00:00', last: '00:00:39' },
  { ...record, day: '2027-01-01', workId: 'b', session: '2', seconds: 67 },
  { ...record, day: '', started: false, legacy: true, session: '3', seconds: 120 },
]

const review = { id: 1, title: '春', score: 0, brand: '', median: null, writers: [], comment: '一言', date: '2026-02-14' }
const games = [
  { id: 'a', title: '春', erogamescapeId: 1 },
  { id: 'b', title: '夏', erogamescapeId: 2, isHidden: true },
  { id: 'c', title: '秋' },
]

it('一言感想を日付別にまとめ、非表示作品・日付なし・点数のみの評価を除く', () => {
  const unowned = { ...review, id: 3, title: '冬' }
  const indexed = reviewsByDay([
    review,
    { ...review, id: 2 },
    unowned,
    { ...review, id: 4, date: '' },
    { ...review, id: 5, comment: '  ' },
  ], games)
  expect([...indexed]).toEqual([[review.date, [review, unowned]]])
})

it('作品別のカレンダーにはその作品の感想だけを出す', () => {
  const ratings = [review, { ...review, id: 3 }]
  expect(reviewsByDay(ratings, games, games[0]).get(review.date)).toEqual([review])
  expect(reviewsByDay(ratings, games, games[2]).size).toBe(0)
})

it('日をまたぐプレイは開始日に一度だけ数え、秒数を足してから分にする', () => {
  const stats = summarize(rows, '2027-01')
  expect(stats.launches).toBe(1)
  expect(stats.days.size).toBe(1)
  expect(stats.ranking).toEqual([['b', 67], ['a', 39]])
  expect(summarize(rows, '2027', 'a').launches).toBe(0)
  expect(duration(stats.total)).toBe('1分')
  expect(duration(record.seconds)).toBe('1分未満')
})

it('日付不明の旧記録を累計だけに含める', () => {
  const stats = summarize(rows, '', 'a')
  expect(stats.days.size).toBe(2)
  expect(stats.total).toBe(198)
  expect(stats.launches).toBe(1)
  expect(stats.periods.get('2026')).toBe(39)
  expect(interruption({ ...record, first: '23:57:21' })).toBe(120)
})
