<script lang='ts'>
  import { onMount } from 'svelte'
  import { fly } from 'svelte/transition'
  import Header from '@/components/Sidebar/Header.svelte'
  import MinimalSidebar from '@/components/Sidebar/MinimalSidebar.svelte'
  import Search from '@/components/Sidebar/Search.svelte'
  import SubHeader from '@/components/Sidebar/SubHeader.svelte'
  import Works from '@/components/Sidebar/Works.svelte'
  import { query } from '@/store/query'
  import { showSidebar } from '@/store/showSidebar'
  import { sidebarWorks } from '@/store/sidebarWorks'

  onMount(async () => {
    await sidebarWorks.refetch()
  })

  const { shown, order, attributes, toggleEnable } = sidebarWorks
</script>

<div
  class='relative min-h-0 border-(r-1px border-primary solid) transition-all'
  class:w-80={$showSidebar}
  class:w-12={!$showSidebar}
>
  {#if $showSidebar}
    <div class='absolute inset-0' transition:fly={{ x: -40, duration: 150 }}>
      <div
        class='relative grid grid-(rows-[min-content_min-content_min-content_1fr]) h-full min-h-0 w-full'
      >
        <Header />
        <SubHeader />
        <div class='mt-2 min-w-0 w-full px-2'>
          <Search
            bind:query={$query}
            bind:order={$order}
            attributes={$attributes}
            on:toggleAttributeEnabled={e => toggleEnable(e.detail.key)}
          />
        </div>
        <div class='mt-1 min-h-0'>
          <Works works={$shown} />
        </div>
      </div>
    </div>
  {:else}
    <div class='absolute inset-0' transition:fly={{ x: 40, duration: 150 }}>
      <MinimalSidebar />
    </div>
  {/if}
</div>
