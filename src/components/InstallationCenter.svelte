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
  import { ROUTE_REGISTRY } from '@/router/const'
  import { showInstallations, waitingInstallations } from '@/store/gameAdd'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  const activity = useIntegrationActivityQuery(true)
  const jobs = $derived($activity.data?.jobs ?? [])
  const activeCount = $derived(jobs.filter(j => j.phase !== 'ready').length + $waitingInstallations.length)
  const finished = new Set<string>()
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
    let refreshPending = false
    const matched = $waitingInstallations.filter(w => jobs.some(j => j.store === w.store && j.storeId === w.storeId && j.updatedAt >= w.requestedAt - 2000))
    if (matched.length)
      waitingInstallations.update(items => items.filter(i => !matched.includes(i)))
    for (const job of jobs) {
      if (job.phase !== 'ready' || finished.has(job.id))
        continue
      finished.add(job.id)
      refreshPending = true
    }
    if (refreshPending) {
      refreshPending = false
      void queryClient.invalidateQueries({ queryKey: queryKeys.workLnk.all() })
      void queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.all() })
      void sidebarWorks.refetch()
    }
  })
</script>

<Button text={`インストール状況${activeCount ? ` (${activeCount})` : ''}`} leftIcon='i-material-symbols-download-rounded' onclick={() => showInstallations.set(true)} />
<Modal isOpen={$showInstallations} title='インストール状況' withFooter={false} onclose={() => showInstallations.set(false)} maxWidth='max-w-160'>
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
