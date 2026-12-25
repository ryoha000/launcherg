<script lang='ts'>
  import type { SidebarWorkItemsWithLabel } from '@/store/sidebarWorks'
  import { SvelteMap } from 'svelte/reactivity'
  import { HEADER_HEIGHT, layoutGroups, visibleGroups, WORK_HEIGHT } from '@/components/Sidebar/virtualGroups'
  import WorkItem from '@/components/Sidebar/WorkItem.svelte'

  const { works }: { works: SidebarWorkItemsWithLabel[] } = $props()
  const id = $props.id()
  const open = new SvelteMap<string, boolean>()
  let scrollTop = $state(0)
  let viewport = $state(0)
  const layout = $derived(layoutGroups(works, open))
  const visible = $derived(visibleGroups(layout, scrollTop, viewport))
</script>

<div class='h-full min-h-0 pt-2'>
  <div
    role='region'
    aria-label='ゲームの一覧'
    class='h-full overflow-y-auto'
    bind:clientHeight={viewport}
    onscroll={event => scrollTop = Math.floor(event.currentTarget.scrollTop / HEADER_HEIGHT) * HEADER_HEIGHT}
  >
    <div class='relative' style:height={`${layout.height}px`}>
      {#each visible as group (group.label)}
        <div class='absolute w-full' style:top={`${group.top}px`}>
          <button
            class='w-full flex items-center gap-4 rounded bg-transparent px-4 transition-colors hover:bg-bg-button-hover'
            style:height={`${HEADER_HEIGHT}px`}
            aria-expanded={group.expanded}
            aria-controls={`${id}-group-${group.index}`}
            onclick={() => open.set(group.label, !group.expanded)}
          >
            <span class='truncate text-(body2 text-primary)' title={group.label}>{group.label}</span>
            <span
              class='i-material-symbols-arrow-drop-down ml-auto h-5 w-5 shrink-0 color-text-primary transition-transform'
              class:rotate-180={group.expanded}
            ></span>
          </button>
          <div id={`${id}-group-${group.index}`} hidden={!group.expanded} style:padding-top={`${group.offset}px`}>
            {#each group.items as work (work.id)}
              <WorkItem {work} height={WORK_HEIGHT} />
            {/each}
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>
