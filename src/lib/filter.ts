import type { Readable } from 'svelte/store'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { derived, readable } from 'svelte/store'
import { toHiragana, toRomaji } from 'wanakana'

function searchLabels(work: SidebarWorkItem) {
  const labels = [work.title]
  for (const value of [work.gamenameRuby, work.brandname, work.brandnameRuby]) {
    if (value)
      labels.push(value, toHiragana(value), toRomaji(value))
  }
  if (work.sellday)
    labels.push(work.sellday)
  return labels.map(label => label.toLowerCase())
}

function debouncedQuery(query: Readable<string>) {
  return readable('', (set) => {
    let initial = true
    let timer: ReturnType<typeof setTimeout> | undefined
    const unsubscribe = query.subscribe((value) => {
      clearTimeout(timer)
      const keyword = value.toLowerCase()
      // ページに戻ったときは、入力済みの検索語を最初の描画から適用する。
      if (initial || !keyword)
        set(keyword)
      else
        timer = setTimeout(() => set(keyword), 200)
      initial = false
    })
    return () => {
      clearTimeout(timer)
      unsubscribe()
    }
  })
}

export function filterWorks(works: Readable<SidebarWorkItem[]>, query: Readable<string>) {
  const options = derived(works, items => items.map(work => ({ work, labels: searchLabels(work) })))
  return derived([options, debouncedQuery(query)], ([items, keyword]) =>
    items
      .filter(item => !keyword || item.labels.some(label => label.includes(keyword)))
      .map(item => item.work))
}
