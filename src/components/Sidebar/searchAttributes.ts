import type { SidebarWorkItem } from '@/store/sidebarWorks'
import { createLocalStorageWritable } from '@/lib/utils'

export const ATTRIBUTES = {
  DMM: 'dmm',
  DLSITE: 'dlsite',
  INSTALL: 'install',
  NUKIGE: 'nukige',
  NOT_NUKIGE: 'not_nukige',
  LIKE: 'like',
  RATED: 'rated',
  UNRATED: 'unrated',
  EXIST_PATH: 'exist_path',
} as const

export const ATTRIBUTE_LABELS: { [key in AttributeKey]: string } = {
  dmm: 'DMM',
  dlsite: 'DLsite',
  install: 'インストール済み',
  nukige: '抜きゲー',
  not_nukige: '非抜きゲー',
  like: 'お気に入り',
  rated: '評価済み',
  unrated: '未評価',
  exist_path: 'パスが存在',
} as const

export type AttributeKey = (typeof ATTRIBUTES)[keyof typeof ATTRIBUTES]
const INITIAL_ATTRIBUTES = Object.values(ATTRIBUTES).map(v => ({
  key: v,
  enabled: false,
}))

export interface Attribute { key: AttributeKey, enabled: boolean }

export function mergeMissingAttributes(attrs: Attribute[]) {
  const seen = new Set<AttributeKey>()
  const normalized = attrs.filter((attr) => {
    if (seen.has(attr.key)) {
      return false
    }
    seen.add(attr.key)
    return true
  })

  for (const attr of INITIAL_ATTRIBUTES) {
    if (!seen.has(attr.key)) {
      normalized.push(attr)
      seen.add(attr.key)
    }
  }

  return normalized
}

export function searchAttributes() {
  const [attributes, _] = createLocalStorageWritable<Attribute[]>(
    'search-attributes',
    INITIAL_ATTRIBUTES,
  )

  attributes.update(mergeMissingAttributes)

  const toggleEnable = (key: AttributeKey) => {
    attributes.update((attrs) => {
      if (key === 'rated' || key === 'unrated') {
        attrs = attrs.map(attr => (attr.key === 'rated' || attr.key === 'unrated') && attr.key !== key ? { ...attr, enabled: false } : attr)
      }
      const prevIndex = attrs.findIndex(v => v.key === key)
      if (prevIndex < 0) {
        const val = { key, enabled: true }
        // enable: true の最後に追加
        const index = attrs.findLastIndex(v => v.enabled)
        if (index < 0) {
          return [val, ...attrs]
        }
        return [...attrs.slice(0, index), val, ...attrs.slice(index)]
      }

      const val = { key, enabled: !attrs[prevIndex].enabled }
      const removedSelfAttrs = [
        ...attrs.slice(0, prevIndex),
        ...attrs.slice(prevIndex + 1),
      ]
      // enable: true の最後に追加
      const index = removedSelfAttrs.findLastIndex(v => v.enabled)
      if (index < 0) {
        return [val, ...removedSelfAttrs]
      }
      return [
        ...removedSelfAttrs.slice(0, index + 1),
        val,
        ...removedSelfAttrs.slice(index + 1),
      ]
    })
  }

  return {
    attributes: {
      subscribe: attributes.subscribe,
    },
    clearRatingFilters: () => attributes.update(attrs => attrs.map(attr =>
      attr.key === 'rated' || attr.key === 'unrated' ? { ...attr, enabled: false } : attr)),
    toggleEnable,
  }
}

export const FILTER_BY_ATTRIBUTE: { [key in AttributeKey]: (src: SidebarWorkItem[]) => SidebarWorkItem[] } = {
  dmm: src => src.filter(v => v.dmm),
  dlsite: src => src.filter(v => v.dlsite),
  install: src => src.filter(v => v.installAt),
  nukige: src => src.filter(v => v.isNukige === true),
  not_nukige: src => src.filter(v => v.isNukige === false),
  exist_path: src => src.filter(v => v.hasPath),
  rated: src => src.filter(v => v.myScore != null),
  unrated: src => src.filter(v => v.myScore == null),
  like: src => src.filter(v => v.likeAt),
}
