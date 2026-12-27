<script lang='ts'>
  import type { Readable } from 'svelte/store'
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import ZappingGameItem from '@/components/Home/ZappingGameItem.svelte'
  import { useVirtualScrollerMasonry } from '@/components/UI/virtualScrollerMasonry'

  interface Props {
    elements: Readable<SidebarWorkItem[]>
    setVirtualHeight: (v: number) => void
    contentsWidth: Readable<number>
    contentsScrollY: Readable<number>
    containerHeight: Readable<number>
  }

  const {
    elements,
    setVirtualHeight,
    contentsWidth,
    contentsScrollY,
    containerHeight,
  }: Props = $props()

  const { visibleLayouts } = useVirtualScrollerMasonry(
    elements,
    setVirtualHeight,
    contentsWidth,
    contentsScrollY,
    containerHeight,
  )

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
