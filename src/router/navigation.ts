import { goto } from '@mateothegreat/svelte5-router'
import { stripQueryParams } from '@/store/tabs/schema'

export function isCurrentTab(href: string) {
  // タブはパスで識別する。作品名のエンコードの違いで同じタブの履歴を増やさない。
  return new URL(href, window.location.href).pathname === window.location.pathname
}

export function navigateToTab(href: string) {
  if (!isCurrentTab(href))
    goto(href)
}

export function onTabLinkClick(event: MouseEvent & { currentTarget: HTMLAnchorElement }) {
  event.preventDefault()
  navigateToTab(event.currentTarget.href)
}

interface TabNavigation {
  currentEntry: NavigationHistoryEntry | null
  entries: () => NavigationHistoryEntry[]
}

function tabHistoryOffset(direction: -1 | 1) {
  // 作品名と起動指示は除外し、同じタブ内での絞り込みやダイアログは区別する。
  const { navigation } = window as Window & { navigation?: TabNavigation }
  const current = navigation?.currentEntry
  if (!navigation || !current)
    return direction

  const entries = navigation.entries()
  const ignored = ['gamename', 'play']
  const here = stripQueryParams(window.location.href, ignored)
  for (let index = current.index + direction; index >= 0 && index < entries.length; index += direction) {
    const href = entries[index].url
    if (href && stripQueryParams(href, ignored) !== here)
      return index - current.index
  }
}

function moveInHistory(event: Event, direction: -1 | 1) {
  if (event.defaultPrevented)
    return

  // WebView 標準の履歴移動との二重実行を防ぐ。
  event.preventDefault()
  const offset = tabHistoryOffset(direction)
  if (offset)
    window.history.go(offset)
}

export function onHistoryMouseUp(event: MouseEvent) {
  if (event.button === 3)
    moveInHistory(event, -1)
  else if (event.button === 4)
    moveInHistory(event, 1)
}

export function onHistoryKeyDown(event: KeyboardEvent) {
  if (event.isComposing || event.ctrlKey || event.metaKey || event.shiftKey)
    return

  if (event.key === 'BrowserBack' || (event.altKey && event.key === 'ArrowLeft'))
    moveInHistory(event, -1)
  else if (event.key === 'BrowserForward' || (event.altKey && event.key === 'ArrowRight'))
    moveInHistory(event, 1)
}
