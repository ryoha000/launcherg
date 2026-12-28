import type { PlayRecord, WorkListItemVm } from '@/lib/command'
import type { Rating } from '@/lib/ratings'
import { visibleRatings } from '@/lib/ratings'

export function reviewsByDay(ratings: Rating[], works: WorkListItemVm[], work?: WorkListItemVm) {
  const days = new Map<string, Rating[]>()
  for (const rating of visibleRatings(ratings, works)) {
    if (work && work.erogamescapeId !== rating.id)
      continue
    if (!rating.comment.trim() || !/^\d{4}-\d{2}-\d{2}$/.test(rating.date))
      continue
    const reviews = days.get(rating.date)
    if (reviews)
      reviews.push(rating)
    else
      days.set(rating.date, [rating])
  }
  return days
}

export function duration(seconds: number, compact = false) {
  const m = Math.floor(seconds / 60)
  if (!m && seconds > 0)
    return compact ? '<1分' : '1分未満'
  if (m < 60)
    return `${m}分`
  const hours = Math.floor(m / 60)
  return compact ? `${hours}:${String(m % 60).padStart(2, '0')}` : `${hours}時間${m % 60 ? `${m % 60}分` : ''}`
}

export function dateKey(date: Date) {
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()].map(n => String(n).padStart(2, '0')).join('-')
}

export function shortDay(day: string) {
  return day ? `${Number(day.slice(5, 7))}/${Number(day.slice(8, 10))}` : '日付不明'
}

export function sum(rows: PlayRecord[]) {
  return rows.reduce((n, r) => n + r.seconds, 0)
}

export function interruption(r: PlayRecord) {
  const parse = (value: string) => value.split(':').reduce((n, part) => n * 60 + Number(part), 0)
  return r.first && r.last ? Math.max(0, parse(r.last) - parse(r.first) - r.seconds) : 0
}

export function summarize(records: PlayRecord[], prefix: string, workId = '') {
  const rows = records.filter(r => (!workId || r.workId === workId) && r.day.startsWith(prefix))
  const days = new Map<string, number>()
  const periods = new Map<string, number>()
  const works = new Map<string, number>()
  for (const r of rows) {
    works.set(r.workId, (works.get(r.workId) ?? 0) + r.seconds)
    if (r.day) {
      days.set(r.day, (days.get(r.day) ?? 0) + r.seconds)
      const key = r.day.slice(0, prefix ? 7 : 4)
      periods.set(key, (periods.get(key) ?? 0) + r.seconds)
    }
  }
  return {
    rows,
    days,
    periods,
    total: sum(rows),
    launches: rows.filter(r => r.started).length,
    ranking: [...works.entries()].sort((a, b) => b[1] - a[1]),
  }
}
