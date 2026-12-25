<script lang='ts'>
  import { derived } from 'svelte/store'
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
  const scrollKey = $derived(JSON.stringify([$hiddenOnly, $query, $order, $attributes.filter(attr => attr.enabled).map(attr => attr.key)]))
</script>
<VirtualScroller className='p-8'>
  {#snippet topElement()}
    <div class='mb-6 space-y-6'>
      <div class='flex items-center justify-between gap-4'>
        <div>
          <h1 class='text-(h2 text-primary) font-semibold'>{$hiddenOnly ? '非表示のゲーム' : 'ゲーム一覧'}</h1>
          <p class='mt-1 text-(body2 text-secondary)'>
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
      {#if hasMemos}
        <details bind:open={showMemos} class='text-(body2 text-secondary)'>
          <summary class='cursor-pointer'>ゲームのメモ</summary>
          {#if showMemos}
            <MemoLinks {memos} />
          {/if}
        </details>
      {/if}
    </div>
  {/snippet}
  {#snippet children({ containerHeight, contentsWidth, contentsScrollY, setVirtualHeight, contentsScrollTo })}
    <VirtualScrollerMasonry elements={flattenShown} {scrollKey} {setVirtualHeight} {contentsScrollY} {contentsWidth} {containerHeight} {contentsScrollTo} />
  {/snippet}
</VirtualScroller>
