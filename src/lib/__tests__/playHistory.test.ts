import type { PlayRecord } from '../command'
import { expect, it } from 'vitest'
import { duration, interruption, summarize } from '../playHistory'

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
