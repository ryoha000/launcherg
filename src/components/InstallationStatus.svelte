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
  const percent = $derived(job.totalBytes > 0 ? Math.min(100, Math.floor(job.receivedBytes / job.totalBytes * 100)) : null)
  async function retryInstall() {
    error = ''
    try {
      await get(retry).mutateAsync(job.id)
    }
    catch (cause) { error = String(cause) }
  }
</script>

<div class='min-w-0 text-text-primary space-y-2' aria-live='polite'>
  <p class='text-body2 font-medium' class:text-accent-error={job.phase === 'failed' && !job.retryRequested} class:text-accent-warning={job.phase === 'blocked'} class:text-accent-success={job.phase === 'ready'}>{label}</p>
  {#if job.phase === 'downloading' && !job.retryRequested}
    {#if percent !== null && !awaitingCompletion}<progress class='h-2 w-full' max='100' value={percent} aria-label='ダウンロードの進み具合'></progress>{/if}
    <p class='text-(body2 text-secondary)'>{job.completed} / {job.expected}ファイル完了{percent !== null && !awaitingCompletion ? ` · ${percent}%` : ''}</p>
    {#if awaitingCompletion}<p class='text-(body2 text-secondary)'>ファイルの受信は終わっています。ブラウザのダウンロード一覧（Ctrl+J）で、確認を求められていないか見てください。</p>{/if}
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
