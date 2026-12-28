import { writable } from 'svelte/store'
import { dateKey } from '@/lib/playHistory'

export function historyState(workId = '', month = dateKey(new Date()).slice(0, 7)) {
  return { workId, month: month || dateKey(new Date()).slice(0, 7), period: month ? '月' : '累計', day: '', expanded: false, scroll: 0 }
}

export const historyView = writable(historyState())
