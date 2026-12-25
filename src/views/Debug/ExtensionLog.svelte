<script lang='ts'>
  import type { HostLogItem } from '@/lib/command'
  import { onMount } from 'svelte'
  import Button from '@/components/UI/Button.svelte'
  import { fetchHostLogPage } from '@/lib/data/queries/hostLogs'
  import LongLogMessage from './LongLogMessage.svelte'

  const LEVELS = [
    { value: -1, label: 'すべて' },
    { value: 0, label: 'Debug' },
    { value: 1, label: 'Info' },
    { value: 2, label: 'Warn' },
    { value: 3, label: 'Error' },
  ]
  const TYPES = [
    { value: -1, label: 'すべて' },
    { value: 0, label: 'Unknown' },
    { value: 1, label: 'ReceiveDmmSyncGamesRequest' },
    { value: 2, label: 'ReceiveDlsiteSyncGamesRequest' },
    { value: 10, label: 'ImageQueueWorkerStarted' },
    { value: 11, label: 'ImageQueueWorkerFinished' },
    { value: 20, label: 'ImageQueueItemStarted' },
    { value: 21, label: 'ImageQueueItemSucceeded' },
    { value: 22, label: 'ImageQueueItemFailed' },
    { value: 30, label: 'ReceiveRequest' },
    { value: 31, label: 'Response' },
    { value: 32, label: 'EndProcessImageQueue' },
  ]

  let items = $state.raw<HostLogItem[]>([])
  let total = $state(0)
  let limit = $state(50)
  let offset = $state(0)
  let levelFilter = $state(-1) // -1=All
  let typeFilter = $state(-1) // -1=All
  let loading = $state(false)

  const levelBadgeClass = (lv: number) => {
    switch (lv) {
      case 0: return 'text-gray-600'
      case 1: return 'text-blue-600'
      case 2: return 'text-yellow-600'
      case 3: return 'text-red-600'
      default: return 'text-gray-600'
    }
  }
  const levels = new Map(LEVELS.map(({ value, label }) => [value, label]))
  const types = new Map(TYPES.map(({ value, label }) => [value, label]))
  const time = new Intl.DateTimeFormat('ja-JP', {
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    second: '2-digit',
  })

  const reload = async () => {
    loading = true
    try {
      offset = 0
      const res = await fetchHostLogPage({
        limit,
        offset,
        level: levelFilter === -1 ? undefined : levelFilter,
        typ: typeFilter === -1 ? undefined : typeFilter,
      })
      items = res.items
      total = res.total
    }
    finally {
      loading = false
    }
  }

  const loadMore = async () => {
    if (items.length >= total)
      return
    loading = true
    try {
      const nextOffset = offset + limit
      const res = await fetchHostLogPage({
        limit,
        offset: nextOffset,
        level: levelFilter === -1 ? undefined : levelFilter,
        typ: typeFilter === -1 ? undefined : typeFilter,
      })
      items = [...items, ...res.items]
      offset = nextOffset
      total = res.total
    }
    finally {
      loading = false
    }
  }

  onMount(reload)
</script>

<div class='mx-auto h-full max-w-5xl overflow-y-auto p-6'>
  <div class='mb-4 flex items-end gap-3'>
    <div>
      <div class='mb-1 text-(sm text-secondary)'>レベル</div>
      <select bind:value={levelFilter} class='border border-(border-primary) rounded bg-(bg-primary) p-2 text-(text-primary)'>
        {#each LEVELS as lv}
          <option value={lv.value}>{lv.label}</option>
        {/each}
      </select>
    </div>
    <div>
      <div class='mb-1 text-(sm text-secondary)'>タイプ</div>
      <select bind:value={typeFilter} class='min-w-72 border border-(border-primary) rounded bg-(bg-primary) p-2 text-(text-primary)'>
        {#each TYPES as tp}
          <option value={tp.value}>{tp.label}</option>
        {/each}
      </select>
    </div>
    <Button text='更新' onclick={reload} disabled={loading} />
    <div class='ml-auto text-(sm text-secondary)'>合計 {total} 件</div>
  </div>

  <div class='border border-(border-primary) rounded bg-(bg-secondary)'>
    {#if items.length === 0}
      <div class='p-6 text-(center text-secondary)'>ログがありません</div>
    {:else}
      <div class='max-h-[70vh] overflow-y-auto divide-(y border-primary)'>
        {#each items as it}
          <div class='log-entry p-3 transition-colors hover:bg-(bg-tertiary)'>
            <div class='mb-1 flex items-center gap-3'>
              <span class='text-(xs text-tertiary) font-mono'>{time.format(new Date(it.created_at))}</span>
              <span class={`text-(xs font-medium) ${levelBadgeClass(it.level)}`}>{levels.get(it.level) ?? it.level}</span>
              <span class='rounded bg-(bg-primary) px-1 text-(xs text-secondary)'>{types.get(it.typ) ?? it.typ}</span>
              <span class='text-(xs text-tertiary)'>#{it.id}</span>
            </div>
            {#if it.truncated}
              {#key it.id}
                <LongLogMessage id={it.id} preview={it.message} />
              {/key}
            {:else}
              <div class='whitespace-pre-wrap break-words text-(sm text-primary) font-mono'>{it.message}</div>
            {/if}
          </div>
        {/each}
      </div>
      {#if items.length < total}
        <div class='border-(t border-primary) p-3 text-center'>
          <Button text={loading ? '読み込み中...' : 'もっと読む'} onclick={loadMore} disabled={loading} />
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .log-entry {
    content-visibility: auto;
    contain-intrinsic-block-size: auto 5rem;
  }
</style>
