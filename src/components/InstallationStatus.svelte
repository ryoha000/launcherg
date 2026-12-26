<script lang='ts'>
  import type { InstallationJob } from '@/lib/command'
  import { get } from 'svelte/store'
  import DownloadProgress from '@/components/DownloadProgress.svelte'
  import Button from '@/components/UI/Button.svelte'
  import { useRetryInstallationMutation } from '@/lib/data/queries/integrationActivity'
  import { installationGroup, installationLabels, installationState } from '@/lib/installation'
  import { deferredInstallations, gameAdd } from '@/store/gameAdd'

  interface Props {
    job: InstallationJob
    onClose?: () => void
    onDefer?: () => void
  }

  const { job, onClose, onDefer }: Props = $props()
  const retry = useRetryInstallationMutation()
  let error = $state('')
  const status = $derived(installationState(job))
  const group = $derived(installationGroup(status))
  const isError = $derived(group === 'failed' || group === 'blocked')

  async function retryInstall() {
    error = ''
    const id = job.id
    try {
      await get(retry).mutateAsync(id)
      deferredInstallations.update(({ [id]: _, ...rest }) => rest)
    }
    catch (cause) { error = String(cause) }
  }

  function setupBrowser() {
    onClose?.()
    gameAdd.set({ setup: true })
  }
</script>

<div class='min-w-0 text-(body3 text-secondary) space-y-2'>
  {#if status === 'downloading'}
    <DownloadProgress {job} />
    <p class='text-caption tabular-nums'>{job.completed} / {job.expected} ファイル完了</p>
  {:else}
    <div class='flex items-center justify-between gap-1'>
      <p role='status' class='flex items-center gap-1.5 font-medium' class:warning={group === 'review'} class:danger={isError}>
        {#if status === 'blocked'}
          <span aria-hidden='true' class='i-material-symbols-block h-4 w-4 shrink-0'></span>
        {:else if isError || group === 'review'}
          <span aria-hidden='true' class='i-material-symbols-error-outline-rounded h-4 w-4 shrink-0'></span>
        {:else if status === 'scanning'}
          <span aria-hidden='true' class='i-material-symbols-shield-outline-rounded h-4 w-4 shrink-0'></span>
        {/if}
        {installationLabels[status]}
      </p>
      {#if onClose}
        <button type='button' aria-label='閉じる' class='grid h-6 w-6 shrink-0 place-items-center rounded bg-transparent text-text-primary hover:bg-bg-button-hover' onclick={onClose}>
          <span aria-hidden='true' class='i-iconoir-cancel h-4 w-4'></span>
        </button>
      {/if}
    </div>
  {/if}
  {#if job.error && ((job.phase === 'blocked' && status !== 'disconnected') || status === 'failed')}
    <p class='[overflow-wrap:anywhere] whitespace-pre-wrap' class:file={!!job.holdReason}>{job.error}</p>
  {/if}
  {#if status === 'finishing'}
    <p>ファイルの受信は終わっています。完了しない場合は、ダウンロードに使ったブラウザで Ctrl + J を押し、表示された案内を確認してください。</p>
  {:else if job.phase === 'blocked' && status !== 'scanning' && status !== 'disconnected'}
    <p>ダウンロードに使ったブラウザで <kbd>Ctrl + J</kbd> を押し、対象ファイルの{status === 'review' ? '警告' : '詳細'}を確認してください。</p>
  {/if}
  {#if !job.connected && status !== 'ready'}
    <p>ダウンロードに使ったブラウザを開くと、状況を更新します。</p>
    <Button small text='ブラウザの設定を確認' onclick={setupBrowser} />
  {/if}
  {#if status === 'failed'}
    <p>ダウンロード済みのファイルは削除していません。</p>
  {/if}
  {#if status === 'failed' || (isError && onDefer)}
    <div class='flex flex-wrap items-center gap-2'>
      {#if status === 'failed'}
        <Button small text='再試行' leftIcon='i-material-symbols-refresh-rounded' onclick={retryInstall} disabled={$retry.isPending} />
      {/if}
      {#if onDefer}
        <Button small text='あとで' variant='invisible' onclick={onDefer} disabled={$retry.isPending} />
      {/if}
    </div>
  {/if}
  {#if error}<p role='alert' class='danger'>{error}</p>{/if}
</div>

<style>
  .warning { color: #f8cb75; }
  .danger { color: #ffaaa4; }
  .file::first-line { font-weight: 600; color: #e3eaf2; }
  kbd {
    padding: 1px 5px;
    border: 1px solid #5a6573;
    border-radius: 4px;
    background: #3a434e;
    white-space: nowrap;
    font: 600 0.75rem/1.6 system-ui;
  }
</style>
