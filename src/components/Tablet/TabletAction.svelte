<script lang='ts'>
  import type { TabletOrder } from '@/lib/command'
  import { useTabletAction, useTabletStatus } from '@/lib/data/queries/tablet'
  import { bytes, installation, orderLabel, saveLabel, tabletJobs } from '@/lib/tablet'
  import { showTablet } from '@/store/tablet'

  const { workId, linkId }: { workId: string, linkId?: number } = $props()
  const status = useTabletStatus(workId)
  const action = useTabletAction()
  const pc = $derived($status.data)
  const item = $derived(installation(pc, linkId))
  const installed = $derived(!!item?.syncGameId && pc?.report?.installed.includes(item.syncGameId))
  const transfer = $derived(tabletJobs(pc).find(value => value.id === item?.id))
  const full = $derived(item && pc?.report && item.bytes > 0 && item.bytes + 256 * 1024 ** 2 > pc.report.free)
  function send(value: TabletOrder) {
    if (item)
      $action.mutate({ op: 'order', id: item.id, action: value })
  }
  function manage() {
    showTablet.set(true)
  }
</script>

{#if pc && (pc.ok || pc.installed || pc.paired)}
  <div class='tablet-line'>
    <span class='device i-material-symbols-tablet-android-outline-rounded' aria-hidden='true'></span>
    {#if !pc.ok || !pc.paired}
      <button onclick={manage}>{pc.paired ? 'タブレット連携を再開' : 'タブレットを追加'}</button>
    {:else if transfer}
      {@const job = transfer.job}
      <button onclick={manage}>
        {transfer.order ? orderLabel(transfer.order) : job?.message}
        {#if job?.total && job.received}
          {Math.floor(job.received * 100 / job.total)}%
        {/if}
      </button>
      {#if job?.state === 'paused' || job?.state === 'failed'}
        <button class='minor' disabled={$action.isPending} onclick={() => send('resume')}>再開</button>
      {:else if !job && transfer.order === 'download'}
        <button class='minor' disabled={$action.isPending} onclick={() => send('cancel')}>取り消す</button>
      {/if}
    {:else if installed && item}
      {@const save = saveLabel(pc, item)}
      <button onclick={manage}>タブレットにあり</button>
      <span class:warn={save.warning} class='detail' title={item.save?.message}>{save.text}</span>
    {:else if item?.available}
      <button disabled={$action.isPending} onclick={() => send('download')}>タブレットに入れる</button>
      <span class='detail' class:warn={!!full}>
        {item.bytes ? bytes(item.bytes) : ''}{full ? ' · 空き容量不足' : !pc.online ? ' · 次の接続時に転送' : ''}
      </span>
    {:else}
      <button class='minor' onclick={manage}>タブレット連携</button>
      <span class='detail'>{pc.total ? '転送できる起動先がありません' : 'ライブラリを確認中'}</span>
    {/if}
  </div>
{/if}

<style>
  .tablet-line {
    display: flex; align-items: center; margin-top: 0.5rem; min-height: 1.75rem;
    gap: 0.45rem; font-size: 0.8125rem; flex-wrap: wrap; color: #a7d9fe;
  }
  button { border: 0; padding: 0.25rem 0; background: none; color: inherit; font-weight: 500; }
  button:hover { text-decoration: underline; }
  .device { width: 1.1rem; height: 1.1rem; }
  .minor, .detail { color: #98a7b8; font-size: 0.75rem; }
  .warn { color: #f8cb75; }
</style>
