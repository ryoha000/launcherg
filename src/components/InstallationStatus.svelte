<script lang='ts'>
  import type { InstallationJob } from '@/lib/command'
  import { get } from 'svelte/store'
  import Button from '@/components/UI/Button.svelte'
  import { useRetryInstallationMutation } from '@/lib/data/queries/integrationActivity'
  import { gameAdd } from '@/store/gameAdd'

  const { job }: { job: InstallationJob } = $props()
  const retry = useRetryInstallationMutation()
  let error = $state('')
  const awaitingCompletion = $derived(job.phase === 'downloading' && job.totalBytes > 0 && job.receivedBytes >= job.totalBytes && job.completed < job.expected)
  const label = $derived.by(() => {
    if (job.retryRequested && job.phase === 'failed')
      return '再試行を受け付けました'
    switch (job.phase) {
      case 'downloading': return awaitingCompletion ? 'ブラウザでダウンロードの完了を確認しています' : 'ダウンロード中'
      case 'blocked': return 'ブラウザでダウンロードが保留されています'
      case 'extracting': return 'ダウンロードしたファイルを解凍しています'
      case 'failed': return 'インストールに失敗しました'
      case 'ready': return 'インストール完了'
      default: {
        const exhaustive: never = job.phase
        return exhaustive }
    }
  })
  const showDownloadProgress = $derived(job.phase === 'downloading' && !job.retryRequested)
  const percent = $derived(job.totalBytes > 0 && !awaitingCompletion ? Math.max(0, Math.min(100, Math.floor(job.receivedBytes / job.totalBytes * 100))) : null)
  async function retryInstall() {
    error = ''
    try {
      await get(retry).mutateAsync(job.id)
    }
    catch (cause) { error = String(cause) }
  }
</script>

<div class='min-w-0 text-text-primary space-y-2' aria-live='polite'>
  <div class='flex items-center gap-3.5'>
    {#if showDownloadProgress}
      <div class='relative grid h-[62px] w-[62px] shrink-0 place-items-center'>
        <svg class='absolute inset-0 h-full w-full' viewBox='0 0 64 64' fill='none' stroke-width='4' aria-hidden='true'>
          <circle cx='32' cy='32' r='28' stroke='#39424e' />
          {#if percent !== null && percent > 0}
            <circle cx='32' cy='32' r='28' pathLength='100' transform='rotate(-90 32 32)' stroke='#b5a4e9' stroke-linecap='round' stroke-dasharray={`${percent} 100`} class='motion-safe:transition-[stroke-dasharray] motion-safe:(duration-200 ease-out)' />
          {/if}
        </svg>
        {#if percent !== null}
          <span role='progressbar' aria-label='ダウンロードの進み具合' aria-valuenow={percent} aria-valuemin='0' aria-valuemax='100' class='inline-flex items-baseline gap-px text-xl text-text-secondary font-semibold leading-none tabular-nums'>
            {percent}<small class='text-caption font-medium'>%</small>
          </span>
        {:else}
          <span aria-hidden='true' class="h-5 w-5 text-text-tertiary {awaitingCompletion ? 'i-material-symbols-schedule-rounded' : 'i-material-symbols-download-rounded'}"></span>
        {/if}
      </div>
    {/if}
    <div class='min-w-0 space-y-0.5'>
      <p class='text-body2 font-medium' class:text-accent-error={job.phase === 'failed' && !job.retryRequested} class:text-accent-warning={job.phase === 'blocked'} class:text-accent-success={job.phase === 'ready'}>{label}</p>
      {#if showDownloadProgress}
        <p class='text-(caption text-secondary) tabular-nums'>{job.completed} / {job.expected} ファイル完了</p>
      {/if}
    </div>
  </div>
  {#if showDownloadProgress && awaitingCompletion}
    <p class='text-(body2 text-secondary)'>ファイルの受信は終わっています。ブラウザのダウンロード一覧（Ctrl+J）で、確認を求められていないか見てください。</p>
  {/if}
  {#if job.phase === 'blocked'}
    <p class='whitespace-pre-wrap break-words text-(body2 text-secondary)'>{job.error}</p>
    <p class='text-(body2 text-secondary)'>ダウンロードに使ったブラウザでCtrl+Jを押し、表示された案内を確認してください。</p>
    <p class='text-(body2 text-tertiary)'>{job.completed} / {job.expected}ファイル完了。保留が解消されると、自動で状況を更新します。</p>
  {/if}
  {#if !job.connected && job.phase !== 'ready'}
    <p class='text-(body2 text-secondary)'>ブラウザとの接続が切れています。ダウンロードに使ったブラウザを開くと、状況を更新します。</p>
    <Button text='ブラウザの設定を確認' onclick={() => gameAdd.set({ setup: true })} />
  {/if}
  {#if job.phase === 'failed'}
    <p class='whitespace-pre-wrap break-words text-(body2 text-secondary)'>{job.error}</p>
    <p class='text-(body2 text-tertiary)'>ダウンロード済みのファイルは削除していません。</p>
    <Button text={job.retryRequested ? '再試行の開始を待っています…' : '再試行'} leftIcon='i-material-symbols-refresh-rounded' onclick={retryInstall} disabled={$retry.isPending || job.retryRequested} />
  {/if}
  {#if error}<p role='alert' class='text-accent-error'>{error}</p>{/if}
</div>
