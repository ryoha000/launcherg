import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { expect, it } from 'vitest'
import { createWorkSorter, sort } from '@/components/Sidebar/sort'

const works: SidebarWorkItem[] = [
  { id: 'a', title: '青', gamenameRuby: 'あお', brandname: 'ブランド', sellday: '2000-12-01', registeredAt: '2001-02-05' },
  { id: 'b', title: '赤', gamenameRuby: 'あか', brandname: 'ブランド', sellday: '2000-02-01', registeredAt: '2001-04-05' },
  { id: 'c', title: 'Black', brandname: 'Alpha', sellday: '2020-12-01', registeredAt: '2015-02-01' },
  { id: 'd', title: 'White' },
]

it.each([
  ['gamename-asc', ['cdab']],
  ['gamename-desc', ['badc']],
  ['brandname-asc', ['c', 'ba', 'd']],
  ['brandname-desc', ['ba', 'c', 'd']],
  ['sellyear-asc', ['ba', 'c', 'd']],
  ['sellyear-desc', ['c', 'ab', 'd']],
  ['registered-asc', ['ab', 'c', 'd']],
  ['registered-desc', ['c', 'ba', 'd']],
  ['install-asc', ['abcd']],
  ['last_play-desc', ['abcd']],
] as const)('%s で読みと日付の順序を保ち、不明なグループを末尾に置く', (order, expected) => {
  const groups = sort(works, order)
  expect(groups.map(group => group.elements.map(work => work.id).join(''))).toEqual(expected)
  expect(works.map(w => w.id).join('')).toBe('abcd')
})

it('お気に入りの変更は該当グループだけに反映し、更新前の配列を変更しない', () => {
  const orderBy = createWorkSorter()
  const original = orderBy(works, 'brandname-asc')
  const liked = works.map(work => work.id === 'a' ? { ...work, likeAt: '2026-12-01' } : work)
  const changed = orderBy(liked, 'brandname-asc')
  expect(changed).toEqual(sort(liked, 'brandname-asc'))
  expect(changed[0]).toBe(original[0])
  expect(changed[1]).not.toBe(original[1])
  expect(changed[2]).toBe(original[2])
  expect(original).toEqual(sort(works, 'brandname-asc'))
  expect(orderBy(works, 'brandname-asc')).toEqual(original)
})

it('項目、読み、日付、所属、一覧の順序や件数が変われば最新の順に並び直す', () => {
  const orderBy = createWorkSorter()
  for (const order of ['gamename-asc', 'brandname-desc', 'sellyear-asc', 'registered-desc', 'last_play-asc', 'install-desc'] as const) {
    for (const items of [
      works,
      [{ ...works[0], title: 'A' }, ...works.slice(1)],
      [{ ...works[0], gamenameRuby: 'わ' }, ...works.slice(1)],
      [{ ...works[0], brandname: 'B' }, ...works.slice(1)],
      [{ ...works[0], sellday: '2026-01-01', registeredAt: '2026-02-03' }, ...works.slice(1)],
      [{ ...works[0], installAt: '2026-01-01', lastPlayAt: '2026-12-01' }, ...works.slice(1)],
      [...works].reverse(),
      works.slice(1),
      [],
    ]) {
      expect(orderBy(items, order)).toEqual(sort(items, order))
    }
  }
})

it('ブランド名がオブジェクトのプロパティ名や整数と同じ場合も区別する', () => {
  const names = ['__proto__', 'constructor', '3', '3']
  const groups = sort(names.map((brandname, i) => ({ ...works[i], brandname })), 'brandname-asc')
  expect(groups).toHaveLength(3)
  expect(groups.find(group => group.label === '3')?.elements).toHaveLength(2)
})
