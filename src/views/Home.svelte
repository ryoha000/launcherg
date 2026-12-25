<script lang='ts'>
  import { route } from '@mateothegreat/svelte5-router'
  import { derived } from 'svelte/store'
  import Button from '@/components/UI/Button.svelte'
  import VirtualScroller from '@/components/UI/VirtualScroller.svelte'
  import VirtualScrollerMasonry from '@/components/UI/VirtualScrollerMasonry.svelte'
  import { commandGetWorkDetailsByWorkId } from '@/lib/command'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { gameAdd } from '@/store/gameAdd'
  import { query } from '@/store/query'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  const memoRegex = /^smde_memo-(.+)$/
  const memoPromises = Promise.all(Object.keys(localStorage).map(v => v.match(memoRegex)?.[1] ?? '').filter(Boolean).map(v => commandGetWorkDetailsByWorkId(v)))
  const { shown, order, attributes, hiddenOnly, scoped } = sidebarWorks
  const flattenShown = derived(shown, $shown => $shown.flatMap(v => v.elements))
  const scopedIds = $derived(new Set($scoped.map(work => work.id)))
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
      {#await memoPromises then details}
        {@const memos = details.filter(detail => detail && scopedIds.has(detail.id))}
        {#if memos.length}
          <details class='text-(body2 text-secondary)'>
            <summary class='cursor-pointer'>ゲームのメモ</summary>
            <div class='mt-2 flex flex-col gap-1'>
              {#each memos as detail (detail!.id)}
                <a use:route href={`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'memos')!, detail!.id)}?${new URLSearchParams({ gamename: detail!.title })}`} class='text-text-link hover:underline'>{detail!.title}</a>
              {/each}
            </div>
          </details>
        {/if}
      {/await}
    </div>
  {/snippet}
  {#snippet children({ containerHeight, contentsWidth, contentsScrollY, setVirtualHeight, contentsScrollTo })}
    <VirtualScrollerMasonry elements={flattenShown} {scrollKey} {setVirtualHeight} {contentsScrollY} {contentsWidth} {containerHeight} {contentsScrollTo} />
  {/snippet}
</VirtualScroller>
