<script lang='ts'>
  import type { InstallationJob } from '@/lib/command'
  import { goto } from '@mateothegreat/svelte5-router'
  import { get } from 'svelte/store'
  import InstallationStatus from '@/components/InstallationStatus.svelte'
  import Button from '@/components/UI/Button.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import WaitingInstallation from '@/components/WaitingInstallation.svelte'
  import { useIntegrationActivityQuery } from '@/lib/data/queries/integrationActivity'
  import { queryClient } from '@/lib/data/queryClient'
  import { queryKeys } from '@/lib/data/queryKeys'
  import { showErrorToast, showInfoToast } from '@/lib/toast'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { gameAdd, showInstallations, waitingInstallations } from '@/store/gameAdd'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  const activity = useIntegrationActivityQuery(true)
  const jobs = $derived($activity.data?.jobs ?? [])
  const activeCount = $derived(jobs.filter(j => j.phase !== 'ready').length + $waitingInstallations.length)
  const phaseMessages = {
    downloading: 'をダウンロードしています',
    blocked: 'のダウンロードがブラウザで保留されています',
    extracting: 'のファイルを解凍しています',
    failed: 'のインストールに失敗しました',
    ready: 'のインストールが完了しました',
  } satisfies Record<InstallationJob['phase'], string>
  const lastPhases = new Map<string, InstallationJob['phase']>()
  let hasSnapshot = false
  function workFor(job: InstallationJob) {
    return $sidebarWorks.find(w => job.store === 'DMM' ? w.dmm?.storeId === job.storeId : w.dlsite?.storeId === job.storeId)
  }
  function openWork(job: InstallationJob) {
    const work = workFor(job)
    if (!work)
      return
    showInstallations.set(false)
    void goto(`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, work.id)}?${new URLSearchParams({ gamename: work.title })}`)
  }
  $effect(() => {
    const matched = $waitingInstallations.filter(w => jobs.some(j => j.store === w.store && j.storeId === w.storeId && j.updatedAt >= w.requestedAt - 2000))
    if (matched.length)
      waitingInstallations.update(items => items.filter(i => !matched.includes(i)))
  })
  $effect(() => {
    if (!$activity.data)
      return
    let refreshWorks = false
    for (const job of jobs) {
      if (lastPhases.get(job.id) === job.phase)
        continue
      lastPhases.set(job.id, job.phase)
      if (hasSnapshot) {
        const notify = job.phase === 'failed' ? showErrorToast : showInfoToast
        notify(`「${workFor(job)?.title ?? job.storeId}」${phaseMessages[job.phase]}`)
      }
      if (job.phase === 'ready')
        refreshWorks = true
    }
    hasSnapshot = true
    if (refreshWorks) {
      void queryClient.invalidateQueries({ queryKey: queryKeys.workLnk.all() })
      void queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.all() })
      void sidebarWorks.refetch()
    }
  })
</script>

<Button text={`インストール状況${activeCount ? ` (${activeCount})` : ''}`} appendClass='w-46 tabular-nums' leftIcon='i-material-symbols-download-rounded' onclick={() => showInstallations.set(true)} />
<Modal isOpen={$showInstallations && !$gameAdd} title='インストール状況' withFooter={false} onclose={() => showInstallations.set(false)} fullmodal maxWidth='max-h-112 max-w-160'>
  <div class='divide-y divide-border-primary'>
    {#if $activity.isError}
      <p role='alert' class='text-accent-error'>インストール状況を読み込めませんでした。{String($activity.error)}</p>
      <Button text='もう一度確認' onclick={() => get(activity).refetch()} />
    {:else if !jobs.length && !$waitingInstallations.length}
      <p class='text-(body2 text-secondary)'>インストール中のゲームはありません。追加したゲームを選び、「インストール」から開始できます。</p>
    {/if}
    {#each $waitingInstallations as request (request.workId)}
      <section class='py-4 space-y-3 first:pt-0 last:pb-0'>
        <h3 class='font-semibold'>{request.title}</h3>
        <WaitingInstallation {request} />
      </section>
    {/each}
    {#each jobs as job (job.id)}
      <section class='py-4 space-y-3 first:pt-0 last:pb-0'>
        <div class='flex items-start justify-between gap-3'>
          <div><h3 class='font-semibold'>{workFor(job)?.title ?? job.storeId}</h3><p class='text-(body2 text-tertiary)'>{job.store}</p></div>
          {#if workFor(job)}<Button text='詳細を見る' onclick={() => openWork(job)} />{/if}
        </div>
        <InstallationStatus {job} />
      </section>
    {/each}
  </div>
</Modal>
