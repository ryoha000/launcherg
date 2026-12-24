<script module lang='ts'>
  let lastScrollKey: string | undefined
</script>

<script lang='ts'>
  import type { Readable } from 'svelte/store'
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { onDestroy } from 'svelte'
  import ZappingGameItem from '@/components/Home/ZappingGameItem.svelte'
  import { useVirtualScrollerMasonry } from '@/components/UI/virtualScrollerMasonry'

  interface Props {
    elements: Readable<SidebarWorkItem[]>
    scrollKey: string
    setVirtualHeight: (v: number) => void
    contentsWidth: Readable<number>
    contentsScrollY: Readable<number>
    containerHeight: Readable<number>
    contentsScrollTo: (v: number) => void
  }

  const {
    elements,
    scrollKey,
    setVirtualHeight,
    contentsWidth,
    contentsScrollY,
    containerHeight,
    contentsScrollTo,
  }: Props = $props()

  const { visibleLayouts } = useVirtualScrollerMasonry(
    elements,
    setVirtualHeight,
    contentsWidth,
    contentsScrollY,
    containerHeight,
  )

  const LAST_CONTENTS_SCROLL_Y_KEY = 'lastContentsScrollY'
  $effect(() => {
    const restore = lastScrollKey === undefined || lastScrollKey === scrollKey
    lastScrollKey = scrollKey
    contentsScrollTo(restore ? Number(localStorage.getItem(LAST_CONTENTS_SCROLL_Y_KEY)) : 0)
  })
  onDestroy(() => {
    localStorage.setItem(LAST_CONTENTS_SCROLL_Y_KEY, `${$contentsScrollY}`)
  })
</script>

<div>
  {#each $visibleLayouts as { top, left, width, height, element } (element.id)}
    <div
      class='absolute'
      style='left: {left}px; top: {top}px; width: {width}px; height: {height}px;'
    >
      <ZappingGameItem work={element} />
    </div>
  {/each}
</div>
