<script module lang='ts'>
  let saved: { key: string, top: number } | undefined
</script>
<script lang='ts'>
  import { onDestroy } from 'svelte'
  import { get } from 'svelte/store'
  import { useVirtualScroller } from '@/components/UI/virtualScroller'

  const {
    container,
    header,
    contents,
    virtualHeight,
    setVirtualHeight,
    contentsWidth,
    contentsScrollY,
    containerHeight,
    scrollTo,
    scrollY,
  } = useVirtualScroller()

  const { className, topElement, children, scrollKey } = $props<{
    className?: string
    scrollKey: string
    topElement?: import('svelte').Snippet<[]>
    children?: import('svelte').Snippet<[{
      setVirtualHeight: typeof setVirtualHeight
      contentsWidth: typeof contentsWidth
      contentsScrollY: typeof contentsScrollY
      containerHeight: typeof containerHeight
    }]>
  }>()

  // 同じ一覧に戻るときはヘッダー途中の位置も復元する。アプリの再起動時は先頭から。
  $effect(() => {
    const key = scrollKey
    scrollTo(saved && saved.key === key ? saved.top : 0)
    saved = undefined
  })
  onDestroy(() => {
    saved = { key: scrollKey, top: get(scrollY) }
  })
</script>

<div use:container class='h-full w-full overflow-y-auto {className}'>
  <div use:header class='flow-root'>
    {@render topElement?.({})}
  </div>
  <div
    use:contents
    class='backface-hidden relative transform-gpu'
    style='height: {$virtualHeight}px;'
  >
    {@render children?.({
      setVirtualHeight,
      contentsWidth,
      contentsScrollY,
      containerHeight,
    })}
  </div>
</div>
