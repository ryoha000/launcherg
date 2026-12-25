// 昇順の配列で条件が初めて真になる位置。該当なしの場合は末尾の次を返す。
export function lowerBound<T>(rows: readonly T[], matches: (row: T) => boolean) {
  let low = 0
  let high = rows.length
  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    if (matches(rows[middle]))
      high = middle
    else
      low = middle + 1
  }
  return low
}

// end は範囲外。絞り込み直後は DOM 側の scrollTop がまだ前の値なので先に丸める。
export function visibleRows(count: number, height: number, scrollTop: number, viewport: number, buffer = 5) {
  const top = Math.max(0, Math.min(scrollTop, count * height - viewport))
  const start = Math.max(0, Math.floor(top / height) - buffer)
  const end = Math.min(count, Math.ceil((top + viewport) / height) + buffer)
  return { start, end }
}
