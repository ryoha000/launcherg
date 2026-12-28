<script lang='ts'>
  import { goto } from '@mateothegreat/svelte5-router'
  import { usePlayRecords } from '@/lib/data/queries/play'
  import { duration, shortDay, sum } from '@/lib/playHistory'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { historyState, historyView } from '@/store/playHistory'
  import { buildPath } from '@/store/tabs/schema'

  const { id, lastPlayAt }: { id: string, lastPlayAt?: string | null } = $props()
  const query = usePlayRecords(id)
  const rows = $derived($query.data ?? [])
  const last = $derived(rows.find(r => r.active) ?? rows[0])
  const session = $derived(last && !last.legacy ? rows.filter(r => r.session === last.session) : [])
  function open() {
    historyView.set(historyState(id, (last?.day ?? lastPlayAt ?? '').slice(0, 7)))
    void goto(buildPath(ROUTE_REGISTRY.find(r => r.kind === 'play-history')!))
  }
</script>

{#if last || lastPlayAt || $query.isError}
  <button class='w-full flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg bg-bg-secondary p-3 text-(body2 text-secondary) hover:brightness-120' onclick={open}>
    <span>自分の記録</span>
    {#if $query.isError}
      <span>記録を読み込めませんでした</span>
    {:else if last}
      <span class='text-text-primary'>累計 {duration(sum(rows))}</span>
      {#if session.length}
        <span>{last.active ? '今回' : `前回 ${shortDay(last.day)}・`}{duration(sum(session))}</span>
      {:else if last.day}
        <span>最終記録 {shortDay(last.day)}</span>
      {/if}
    {:else if lastPlayAt}
      <span>最終起動 {shortDay(lastPlayAt)}</span>
    {/if}
    <span class='i-material-symbols-chevron-right-rounded ml-auto h-5 w-5'></span>
  </button>
{/if}
