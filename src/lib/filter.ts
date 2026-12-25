import type { Readable } from 'svelte/store'
import type { Reading } from '@/lib/readings'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { readable } from 'svelte/store'
import { createReadingConverter } from '@/lib/readings'

export function createWorkFilter(items: SidebarWorkItem[], readings = new Map<string, Reading>()) {
  // お気に入り等で配列が変わっても同じ読みは再利用する。大量入れ替え後は旧データを保持しない。
  if (readings.size > Math.max(3000, items.length * 3))
    readings.clear()
  const reading = createReadingConverter()
  let cancel: (() => void) | undefined
  let building: Promise<void> | undefined
  let ready = false

  // 大きな一覧で初めて読み検索をしたときだけ、変換を別スレッドに移す。
  function prepare(literals: string[]) {
    if (ready || items.length < 1500 || typeof Worker === 'undefined')
      return
    if (building)
      return building
    // 漢字や数字で候補が十分に絞られるなら、該当語だけをその場で変換する。
    if (literals.length) {
      let candidates = 0
      const needsConversion = (value?: string) => value && !readings.has(value) && literals.every(c => value.includes(c))
      for (const work of items) {
        if (needsConversion(work.gamenameRuby) || needsConversion(work.brandname) || needsConversion(work.brandnameRuby)) {
          if (++candidates >= 1000)
            break
        }
      }
      if (candidates < 1000)
        return
    }
    const unique = new Set<string>()
    for (const work of items) {
      if (work.gamenameRuby)
        unique.add(work.gamenameRuby)
      if (work.brandname)
        unique.add(work.brandname)
      if (work.brandnameRuby)
        unique.add(work.brandnameRuby)
    }
    const words = Array.from(unique).filter(value => !readings.has(value))
    if (words.length < 1000) {
      ready = true
      return
    }
    building = new Promise<void>((resolve) => {
      let worker: Worker | undefined
      const finish = () => {
        if (worker) {
          worker.onmessage = worker.onerror = worker.onmessageerror = null
          worker.terminate()
        }
        cancel = undefined
        ready = true
        resolve()
      }
      cancel = finish
      try {
        worker = new Worker(new URL('./readings.worker.ts', import.meta.url), { type: 'module' })
        worker.onmessage = (event: MessageEvent<Reading[]>) => {
          for (let i = 0; i < words.length; i++)
            readings.set(words[i], event.data[i])
          finish()
        }
        // Worker を使えない環境では、必要な値を従来通り検索時に変換する。
        worker.onerror = finish
        worker.onmessageerror = finish
        worker.postMessage(words)
      }
      catch {
        finish()
      }
    })
    return building
  }

  function search(keyword: string) {
    // かな・ローマ字変換で漢字や数字は新しく生じない。促音の変換で隣接し得るので1文字ずつ照合。
    const literals = Array.from(new Set(keyword.match(/[\p{Script=Han}0-9]/gu)))
    const matchesReading = (value?: string) => {
      if (!value)
        return false
      for (const literal of literals) {
        if (!value.includes(literal))
          return false
      }
      if (value.toLowerCase().includes(keyword))
        return true

      let converted = readings.get(value)
      if (!converted) {
        converted = reading(value)
        readings.set(value, converted)
      }
      return converted[0].includes(keyword) || converted[1].includes(keyword)
    }
    const matches = (work: SidebarWorkItem) => work.title.toLowerCase().includes(keyword)
      || work.sellday?.toLowerCase().includes(keyword)
      || matchesReading(work.gamenameRuby)
      || matchesReading(work.brandname)
      || matchesReading(work.brandnameRuby)
    return { matches, pending: keyword && keyword !== literals[0] ? prepare(literals) : undefined }
  }

  return { search, destroy: () => cancel?.() }
}

export function debouncedQuery(query: Readable<string>) {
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
        timer = setTimeout(() => set(keyword), 60)
      initial = false
    })
    return () => {
      clearTimeout(timer)
      unsubscribe()
    }
  })
}
