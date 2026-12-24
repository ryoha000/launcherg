<script lang='ts'>
  import { autoUpdate, computePosition, flip, offset, shift, size } from '@floating-ui/dom'
  import { createPopover } from 'svelte-headlessui'
  import { fade } from 'svelte/transition'

  interface Props {
    align?: 'start' | 'end'
    button?: import('svelte').Snippet<[{ open: boolean, close: (v?: null) => void }]>
    children?: import('svelte').Snippet<[{ open: boolean, close: (v?: null) => void }]>
  }

  const {
    align = 'start',
    button,
    children,
  }: Props = $props()

  const popover = createPopover({})
  let trigger: HTMLDivElement

  function positionPanel(panel: HTMLDivElement) {
    // タイトルバーを除いたアプリ領域を基準にし、作品詳細のスクロール枠には制限しない。
    const bounds = { boundary: trigger.closest('[data-popover-boundary]') ?? document.documentElement, padding: 8 }
    const destroy = autoUpdate(trigger, panel, async () => {
      const { x, y } = await computePosition(trigger, panel, {
        strategy: 'fixed',
        placement: `bottom-${align}`,
        middleware: [
          offset(8),
          flip({ ...bounds, crossAxis: false, flipAlignment: false }),
          shift(bounds),
          size({
            ...bounds,
            apply({ availableWidth, availableHeight }) {
              panel.style.maxWidth = `${Math.max(0, availableWidth)}px`
              panel.style.maxHeight = `${Math.max(0, availableHeight)}px`
            },
          }),
        ],
      })
      panel.style.left = `${x}px`
      panel.style.top = `${y}px`
    })
    return { destroy }
  }
</script>

<div>
  <div bind:this={trigger} use:popover.button>
    {@render button?.({ open: $popover.expanded, close: popover.close })}
  </div>
  {#if $popover.expanded}
    <div
      use:popover.panel
      use:positionPanel
      transition:fade={{ duration: 150 }}
      class='fixed left-0 top-0 z-10000 w-max overflow-auto overscroll-contain border border-(border-primary solid) rounded bg-bg-secondary'
    >
      {@render children?.({ open: $popover.expanded, close: popover.close })}
    </div>
  {/if}
</div>
