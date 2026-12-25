import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { describe, expect, it } from 'vitest'
import { filterVisibility, packVisibilityTargets } from '@/lib/workVisibility'

const parentPack = { storeId: 'pack', category: 'digital', subcategory: 'pcgame' }
function member(id: string, fields: Partial<SidebarWorkItem> = {}): SidebarWorkItem {
  return { id, title: id, dmm: { id: 1, storeId: id, category: 'digital', parentPack }, ...fields }
}

describe('ゲームの表示範囲', () => {
  const visible = member('表示中')
  const hidden = member('非表示', { isHidden: true })
  const items = [visible, hidden]

  it('非表示トグルを切り替えても元の一覧を保持する', () => {
    expect(filterVisibility(items, false)).toEqual([visible])
    expect(filterVisibility(items, true)).toEqual([hidden])
    expect(items).toEqual([visible, hidden])
  })

  it('同じ親パックの3項目が一致する作品だけを対象にして、既に非表示の作品を区別する', () => {
    const others = ['storeId', 'category', 'subcategory'].map(key =>
      member(key, { dmm: { ...visible.dmm!, parentPack: { ...parentPack, [key]: 'other' } } }))
    const works = [...items, ...others, member('お気に入り', { likeAt: '2026-01-01' }), member('インストール済み', { installAt: '2026-01-01' })]
    expect(packVisibilityTargets(works, parentPack)).toEqual({
      size: 4,
      hide: ['表示中', 'お気に入り', 'インストール済み'],
      hideExceptSaved: ['表示中'],
      restore: ['非表示'],
    })
    expect(packVisibilityTargets(works, undefined).size).toBe(0)
  })
})
