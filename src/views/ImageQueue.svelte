<script lang='ts'>
  import { get, writable } from 'svelte/store'
  import Button from '@/components/UI/Button.svelte'
  import { useImageQueueQuery } from '@/lib/data/queries/imageQueue'

  const showFinished = writable(false)
  let showOnlyError = $state(false)
  const queue = useImageQueueQuery(showFinished)
  const items = $derived($queue.data ?? [])
  const viewItems = $derived(showOnlyError ? items.filter(it => it.lastError) : items)

  function refresh() {
    void get(queue).refetch()
  }
  function fmtType(t: number) {
    if (t === 1)
      return 'URL'
    if (t === 2)
      return 'PATH'
    if (t === 3)
      return 'EXE'
    if (t === 4)
      return 'SHORTCUT'
    return String(t)
  }
  function fmtPreprocess(p: number) {
    if (p === 0)
      return 'None'
    if (p === 1)
      return 'Square256'
    if (p === 2)
      return 'W400'
    return String(p)
  }
</script>

<div class='h-full overflow-y-auto p-4'>
  <div class='mb-3 flex items-center gap-2'>
    <h2 class='text-(lg text-primary) font-semibold'>画像保存キュー</h2>
    <div class='ml-auto'>
      <Button variant='normal' onclick={refresh} text='更新' />
    </div>
  </div>

  <div class='mb-3 flex items-center gap-3'>
    <label class='flex items-center gap-2 text-(sm text-secondary)'>
      <input type='checkbox' bind:checked={$showFinished}>
      完了済みを表示
    </label>
    <label class='flex items-center gap-2 text-(sm text-secondary)'>
      <input type='checkbox' bind:checked={showOnlyError}>
      エラーのみ
    </label>
  </div>

  {#if $queue.isLoading}
    <div class='text-(text-secondary)'>読み込み中...</div>
  {:else if $queue.isError}
    <div class='text-text-danger'>読み込みに失敗しました</div>
  {:else}
    <div class='min-w-144 text-sm space-y-2'>
      <div class='queue-row text-text-secondary'>
        <div>ID</div>
        <div>SRC</div>
        <div>種別</div>
        <div>加工</div>
        <div>出力先</div>
      </div>
      {#each viewItems as it (it.id)}
        <div class='queue-row queue-item text-text-primary'>
          <div>{it.id}</div>
          <div>{it.src}</div>
          <div>{fmtType(it.srcType)}</div>
          <div>{fmtPreprocess(it.preprocess)}</div>
          <div>{it.dstPath}</div>
          {#if it.lastError}
            <div class='text-text-danger col-span-full'>エラー: {it.lastError}</div>
          {/if}
        </div>
      {/each}
      {#if viewItems.length === 0}
        <div class='text-text-secondary'>
          {#if showOnlyError}
            フィルタに一致するエラー項目はありません
          {:else}
            {$showFinished ? '完了済みのキューはありません' : '未完了のキューはありません'}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .queue-row {
    display: grid;
    grid-template-columns: 4.5rem minmax(0, 1fr) 5rem 5rem minmax(0, 1fr);
    gap: 0.5rem 0.75rem;
    align-items: center;
    overflow-wrap: anywhere;
  }

  /* 長いURLやエラーを含む行も、表示に近づいた時だけ折り返し位置を計算する。 */
  .queue-item {
    content-visibility: auto;
    contain-intrinsic-block-size: auto 4rem;
  }
</style>
