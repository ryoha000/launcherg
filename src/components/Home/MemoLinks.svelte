<script lang='ts'>
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { route } from '@mateothegreat/svelte5-router'
  import { visibleRows } from '@/components/UI/virtualRows'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'

  const { memos }: { memos: SidebarWorkItem[] } = $props()
  const memoRoute = ROUTE_REGISTRY.find(r => r.kind === 'memos')!
  const rowHeight = 28
  let scrollTop = $state(0)
  let viewport = $state(0)
  const virtual = $derived(memos.length > 64)
  const range = $derived(virtual
    ? visibleRows(memos.length, rowHeight, scrollTop, viewport)
    : { start: 0, end: memos.length })
  const visible = $derived(memos.slice(range.start, range.end))
</script>

<div
  class={['mt-2', virtual && 'max-h-[45vh] overflow-y-auto']}
  bind:clientHeight={viewport}
  onscroll={event => scrollTop = Math.floor(event.currentTarget.scrollTop / rowHeight) * rowHeight}
>
  <ul
    aria-label='ゲームのメモ一覧'
    class={['m-0 list-none px-0', !virtual && 'space-y-1']}
    style:padding-top={`${range.start * rowHeight}px`}
    style:padding-bottom={`${(memos.length - range.end) * rowHeight}px`}
  >
    {#each visible as detail, index (detail.id)}
      <li aria-posinset={range.start + index + 1} aria-setsize={memos.length} style:height={virtual ? `${rowHeight}px` : undefined}>
        <a
          use:route
          href={`${buildPath(memoRoute, detail.id)}?${new URLSearchParams({ gamename: detail.title })}`}
          class={['block text-text-link hover:underline', virtual && 'truncate']}
          title={detail.title}
          style:line-height={virtual ? `${rowHeight}px` : undefined}
        >{detail.title}</a>
      </li>
    {/each}
  </ul>
</div>
