<script lang='ts'>
  import { tick } from 'svelte'
  import { derived, get } from 'svelte/store'
  import HomeRows from '@/components/Home/HomeRows.svelte'
  import MemoLinks from '@/components/Home/MemoLinks.svelte'
  import Button from '@/components/UI/Button.svelte'
  import VirtualScroller from '@/components/UI/VirtualScroller.svelte'
  import VirtualScrollerMasonry from '@/components/UI/VirtualScrollerMasonry.svelte'
  import { gameAdd } from '@/store/gameAdd'
  import { query } from '@/store/query'
  import { sidebarWorks } from '@/store/sidebarWorks'

  const memoIds = Object.keys(localStorage).filter(key => key.startsWith('smde_memo-')).map(key => key.slice('smde_memo-'.length))
  const ids = new Set(memoIds)
  const { shown, order, attributes, hiddenOnly, scoped } = sidebarWorks
  const hasMemos = $derived(ids.size > 0 && $scoped.some(work => ids.has(work.id)))
  const flattenShown = derived(shown, $shown => $shown.length === 1 ? $shown[0].elements : $shown.flatMap(v => v.elements))
  let showMemos = $state(false)
  const memos = $derived.by(() => {
    const byId = new Map($scoped.filter(work => ids.has(work.id)).map(work => [work.id, work]))
    return memoIds.map(id => byId.get(id)).filter(work => work !== undefined)
  })
  const filtered = $derived($hiddenOnly || !!$query.trim() || $attributes.some(attr => attr.enabled))
  let heading: HTMLDivElement
  let previousOrder = get(order)
  $effect(() => {
    if (previousOrder !== $order) {
      previousOrder = $order
      void tick().then(() => heading?.scrollIntoView({ block: 'start' }))
    }
  })

  const scrollKey = $derived(JSON.stringify([$hiddenOnly, $query, $order, $attributes.filter(attr => attr.enabled).map(attr => attr.key)]))
</script>
<VirtualScroller {scrollKey} className='p-8'>
  {#snippet topElement()}
    {#if !filtered && $scoped.length}
      <HomeRows works={$scoped} />
    {/if}
    <div class='mb-4 space-y-3'>
      <div bind:this={heading} class='flex flex-wrap scroll-mt-5 items-center justify-between gap-2'>
        <div class='flex flex-wrap items-baseline gap-x-3'>
          <h1 class='text-(h3 text-primary) font-semibold'>{$hiddenOnly ? '非表示のゲーム' : filtered ? 'ゲーム一覧' : 'すべてのゲーム'}</h1>
          <p class='text-(body2 text-secondary)'>
            {#if $flattenShown.length < $scoped.length}
              全{$scoped.length}本中{$flattenShown.length}本
            {:else}
              {$scoped.length}本のゲーム
            {/if}
          </p>
        </div>
        <Button text='ゲームを追加' leftIcon='i-material-symbols-add-rounded' onclick={() => gameAdd.set({})} />
      </div>
      {#if $sidebarWorks.length === 0}
        <div class='mx-auto max-w-160 border border-border-primary rounded-xl bg-bg-secondary px-8 py-12 text-center space-y-5'>
          <div class='i-material-symbols-sports-esports-outline-rounded mx-auto h-12 w-12 text-text-secondary'></div>
          <h2 class='text-(h2 text-primary) font-semibold'>遊びたいゲームを、ここに。</h2>
          <p class='text-(body text-secondary)'>インストール済みのゲームや、DMM/DLsiteで購入したゲームをLaunchergに追加できます。</p>
          <div class='flex justify-center'><Button text='最初のゲームを追加' leftIcon='i-material-symbols-add-rounded' onclick={() => gameAdd.set({})} /></div>
        </div>
      {:else if !$scoped.length}
        <p class='text-(body text-secondary)'>
          {$hiddenOnly ? '非表示のゲームはありません。' : 'すべてのゲームが非表示です。'}
          <button class='ml-2 bg-transparent text-text-secondary underline' onclick={() => $hiddenOnly = !$hiddenOnly}>
            {$hiddenOnly ? 'ゲーム一覧に戻る' : '非表示のゲームを見る'}
          </button>
        </p>
      {:else if !$flattenShown.length}
        <p class='text-(body text-secondary)'>条件に一致するゲームがありません。</p>
      {/if}
      {#if hasMemos && !filtered}
        <details bind:open={showMemos} class='text-(body2 text-secondary)'>
          <summary class='cursor-pointer'>ゲームのメモ</summary>
          {#if showMemos}
            <MemoLinks {memos} />
          {/if}
        </details>
      {/if}
    </div>
  {/snippet}
  {#snippet children({ containerHeight, contentsWidth, contentsScrollY, setVirtualHeight })}
    <VirtualScrollerMasonry elements={flattenShown} {setVirtualHeight} {contentsScrollY} {contentsWidth} {containerHeight} />
  {/snippet}
</VirtualScroller>
