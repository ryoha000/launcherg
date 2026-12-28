<script lang='ts'>
  import type { Attribute, AttributeKey } from '@/components/Sidebar/searchAttributes'
  import type { SortOrder } from '@/components/Sidebar/sort'
  import { createEventDispatcher } from 'svelte'
  import SearchAttribute from '@/components/Sidebar/SearchAttribute.svelte'
  import { ATTRIBUTE_LABELS } from '@/components/Sidebar/searchAttributes'
  import SearchAttrributeControl from '@/components/Sidebar/SearchAttrributeControl.svelte'
  import SearchInput from '@/components/Sidebar/SearchInput.svelte'
  import SortPopover from '@/components/Sidebar/SortPopover.svelte'
  import APopover from '@/components/UI/APopover.svelte'
  import ButtonBase from '@/components/UI/ButtonBase.svelte'
  import { ratingProfile } from '@/lib/data/queries/ratings'
  import { sidebarWorks } from '@/store/sidebarWorks'

  const { hiddenOnly } = sidebarWorks

  interface Props {
    query: string
    order: SortOrder
    attributes: Attribute[]
  }

  let { query = $bindable(), order = $bindable(), attributes }: Props = $props()

  const dispatcher = createEventDispatcher<{
    toggleAttributeEnabled: { key: AttributeKey }
  }>()

  let scrollable: HTMLDivElement
  let viewportWidth = $state(0)
  let contentWidth = $state(0)
  let scrollLeft = $state(0)
  // 表示倍率によってスクロール位置に小数が残るため、1px 以内は端として扱う。
  const isShowBack = $derived(scrollLeft > 1)
  const isShowForward = $derived(contentWidth - viewportWidth - scrollLeft > 1)

  function scrollByWheel(event: WheelEvent) {
    if (!event.ctrlKey && Math.abs(event.deltaY) > Math.abs(event.deltaX))
      scrollable.scrollBy({ left: event.deltaY * 5, behavior: 'smooth' })
  }
</script>

<div class='w-full space-y-1'>
  <div class='flex items-center gap-2'>
    <div class='flex-1'>
      <SearchInput
        bind:value={query}
        placeholder='Filter by title, brand and more'
      />
    </div>
    <APopover align='end'>
      {#snippet button({ open })}
        <ButtonBase
          appendClass='h-8 w-8 flex items-center justify-center'
          tooltip={open
            ? undefined
            : {
              content: 'ゲームの並べ替え',
              placement: 'bottom',
              theme: 'default',
              delay: 1000,
            }}
        >
          <div
            class='i-material-symbols-sort-rounded h-5 w-5 color-ui-tertiary'
          ></div>
        </ButtonBase>
      {/snippet}
      {#snippet children({ close })}
        <SortPopover bind:value={order} onclose={close} />
      {/snippet}
    </APopover>
  </div>
  <div class='relative min-w-0' onwheel={scrollByWheel}>
    <div
      bind:this={scrollable}
      bind:clientWidth={viewportWidth}
      class='[scrollbar-width:none] w-full overflow-x-auto'
      role='group'
      aria-label='絞り込み条件'
      onscroll={() => scrollLeft = scrollable.scrollLeft}
    >
      <div bind:clientWidth={contentWidth} class='w-max flex items-center gap-2 pb-1'>
        {#if $hiddenOnly}
          <SearchAttribute label='非表示' enabled onclick={() => $hiddenOnly = false} />
        {/if}
        {#each attributes.filter(a => $ratingProfile || (a.key !== 'rated' && a.key !== 'unrated')) as attribute (attribute.key)}
          <SearchAttribute
            label={ATTRIBUTE_LABELS[attribute.key]}
            enabled={attribute.enabled}
            onclick={() =>
              dispatcher('toggleAttributeEnabled', { key: attribute.key })}
          />
        {/each}
        {#if !$hiddenOnly}
          <SearchAttribute
            label='非表示'
            enabled={false}
            onclick={() => {
              $hiddenOnly = true
              scrollable.scrollTo({ left: 0, behavior: 'smooth' })
            }}
          />
        {/if}
      </div>
    </div>
    <SearchAttrributeControl
      appendClass='left-0'
      back
      show={isShowBack}
      onclick={() => scrollable.scrollBy({ left: -100, behavior: 'smooth' })}
    />
    <SearchAttrributeControl
      appendClass='right-0'
      show={isShowForward}
      onclick={() => scrollable.scrollBy({ left: 100, behavior: 'smooth' })}
    />
  </div>
</div>
