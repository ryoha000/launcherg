<script lang='ts'>
  import type { InstallationJob } from '@/lib/command'
  import DownloadProgress from '@/components/DownloadProgress.svelte'
  import InstallationStatus from '@/components/InstallationStatus.svelte'
  import APopover from '@/components/UI/APopover.svelte'
  import { installationGroup, installationLabels, installationState } from '@/lib/installation'

  const { job }: { job: InstallationJob } = $props()
  const status = $derived(installationState(job))
  const group = $derived(installationGroup(status))
  const action = $derived.by(() => {
    switch (status) {
      case 'review':
      case 'held': return 'ブラウザで確認'
      case 'blocked': return 'ブロックの詳細'
      case 'paused': return '一時停止中'
      case 'failed': return 'インストール失敗'
      case 'disconnected': return '接続待ち'
      case 'finishing': return '完了待ち'
      case 'scanning':
      case 'extracting':
      case 'retrying':
      case 'downloading':
      case 'ready': return null
      default: {
        const _exhaustive: never = status
        return _exhaustive
      }
    }
  })
</script>

{#if status === 'downloading'}
  <div class='max-w-53 min-w-0 w-full'>
    <DownloadProgress {job} />
  </div>
{:else if action}
  <APopover>
    {#snippet button({ open })}
      <span
        class='details'
        class:warning={group === 'review'}
        class:danger={group === 'failed' || group === 'blocked'}
      >
        <span aria-hidden='true' class="h-4 w-4 shrink-0 {status === 'finishing' ? 'i-material-symbols-schedule-rounded' : status === 'blocked' ? 'i-material-symbols-block' : 'i-material-symbols-error-outline-rounded'}"></span>
        {action}
        <span class='i-material-symbols-keyboard-arrow-down-rounded h-4 w-4 shrink-0' class:rotate-180={open} aria-hidden='true'></span>
      </span>
    {/snippet}
    {#snippet children({ close })}
      <div role='dialog' tabindex='-1' aria-label={action} class='max-w-full w-86 p-3.5' onkeydown={(event) => {
        if (event.key === 'Escape')
          close()
      }}>
        <InstallationStatus {job} onClose={() => close()} />
      </div>
    {/snippet}
  </APopover>
{:else}
  <div role='status' class='flex items-center gap-1.5 text-(body3 text-secondary)'>
    <span aria-hidden='true' class="h-4 w-4 shrink-0 text-[#c6b7ff] {status === 'scanning' ? 'i-material-symbols-shield-outline-rounded' : 'i-material-symbols-schedule-rounded'}"></span>
    {status === 'retrying' ? '再試行の開始待ち' : installationLabels[status]}
  </div>
{/if}

<style>
  .details {
    display: flex;
    cursor: pointer;
    align-items: center;
    gap: 0.375rem;
    height: 2rem;
    padding: 0 0.625rem;
    border: 1px solid #4e5865;
    border-radius: 5px;
    color: #cdd9e5;
    background: #373e47;
    font-size: 0.8125rem;
    font-weight: 500;
    white-space: nowrap;
  }
  .details:hover { filter: brightness(1.15); }
  .warning { background: #3a3329; border-color: #896a38; color: #f8cb75; }
  .danger { background: #3d2d30; border-color: #85534e; color: #ffaaa4; }
</style>
