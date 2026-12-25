import type { Readable } from 'svelte/store'
import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { derived } from 'svelte/store'
import { lowerBound } from '@/components/UI/virtualRows'

const minItemWidth = 256
const itemGap = 16
const placeholderHeight = 128
const buffer = 5

interface Layout {
  top: number
  left: number
  width: number
  height: number
  element: SidebarWorkItem
}

// 同じ一覧をリサイズする間は座標と列ごとの作品番号を再利用する。
// 外に渡す Layout は表示範囲の分だけ作り、過去に通知した座標は変更しない。
function createLayout(elements: SidebarWorkItem[]) {
  const tops = new Float64Array(elements.length)
  const heights = new Float64Array(elements.length)
  const ratios = new Float64Array(elements.length)
  for (let i = 0; i < elements.length; i++) {
    const size = elements[i].thumbnail
    if (size?.width && size.height)
      ratios[i] = size.height / size.width
  }
  let columns: number[][] = []

  return (containerWidth: number) => {
    if (containerWidth <= 0 || !elements.length)
      return { elements, columns: [], width: 0, tops, heights, height: 0 }

    const count = Math.max(1, Math.floor((containerWidth + itemGap) / (minItemWidth + itemGap)))
    const width = Math.floor((containerWidth - itemGap * (count - 1)) / count)
    const length = Math.min(count, elements.length)
    columns = Array.from({ length }, (_, i) => columns[i] ?? [])
    const bottoms = columns.map(() => 0)
    const sizes = columns.map(() => 0)
    for (let i = 0; i < elements.length; i++) {
      // 高さが同じ場合は左の列を優先する。
      let column = 0
      for (let j = 1; j < length; j++) {
        if (bottoms[j] < bottoms[column])
          column = j
      }
      const top = bottoms[column] ? bottoms[column] + itemGap : 0
      const height = ratios[i] ? Math.max(1, Math.floor(width * ratios[i])) : placeholderHeight
      columns[column][sizes[column]++] = i
      tops[i] = top
      heights[i] = height
      bottoms[column] = top + height
    }
    for (let i = 0; i < length; i++)
      columns[i].length = sizes[i]

    return { elements, columns, width, tops, heights, height: Math.max(...bottoms) }
  }
}

export function useVirtualScrollerMasonry(elements: Readable<SidebarWorkItem[]>, setVirtualHeight: (v: number) => void, contentsWidth: Readable<number>, contentsScrollY: Readable<number>, containerHeight: Readable<number>) {
  const calculate = derived(elements, createLayout)
  const layouts = derived([calculate, contentsWidth], ([arrange, width]) => {
    const layout = arrange(width)
    setVirtualHeight(layout.height)
    return layout
  })

  let previous: number[][] | undefined
  const starts: number[] = []
  const ends: number[] = []
  const visibleLayouts = derived<[typeof layouts, typeof contentsScrollY, typeof containerHeight], Layout[]>(
    [layouts, contentsScrollY, containerHeight],
    ([{ elements: items, columns, width, tops, heights }, scrollTop, viewport], set) => {
      let changed = previous !== columns
      for (let i = 0; i < columns.length; i++) {
        const column = columns[i]
        // 末尾を過ぎた短い列では length からバッファを取る。先頭に戻すと全件描画されてしまう。
        const start = Math.max(0, lowerBound(column, id => tops[id] + heights[id] >= scrollTop) - buffer)
        const end = Math.min(column.length, lowerBound(column, id => tops[id] >= scrollTop + viewport) + buffer + 1)
        if (starts[i] !== start || ends[i] !== end) {
          starts[i] = start
          ends[i] = end
          changed = true
        }
      }
      if (!changed)
        return

      previous = columns
      const visible: Layout[] = []
      for (let i = 0; i < columns.length; i++) {
        const left = i * (width + itemGap)
        for (let j = starts[i]; j < ends[i]; j++) {
          const id = columns[i][j]
          visible.push({ top: tops[id], left, width, height: heights[id], element: items[id] })
        }
      }
      set(visible)
    },
  )

  return { visibleLayouts }
}
