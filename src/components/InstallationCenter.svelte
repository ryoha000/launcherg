<script lang='ts'>
  import type { InstallationJob } from '@/lib/command'
  import type { InstallationState } from '@/lib/installation'
  import type { SidebarWorkItem } from '@/store/sidebarWorks'
  import { get } from 'svelte/store'
  import InstallationStatus from '@/components/InstallationStatus.svelte'
  import Button from '@/components/UI/Button.svelte'
  import WaitingInstallation from '@/components/WaitingInstallation.svelte'
  import { useIntegrationActivityQuery } from '@/lib/data/queries/integrationActivity'
  import { queryClient } from '@/lib/data/queryClient'
  import { queryKeys } from '@/lib/data/queryKeys'
  import { groupInstallations, installationState } from '@/lib/installation'
  import { updateInstallationToast } from '@/lib/toast'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { navigateToTab } from '@/router/navigation'
  import { deferredInstallations, gameAdd, showInstallations, waitingInstallations } from '@/store/gameAdd'
  import { sidebarWorks } from '@/store/sidebarWorks'
  import { buildPath } from '@/store/tabs/schema'

  const activity = useIntegrationActivityQuery(true)
  const jobs = $derived($activity.data?.jobs ?? [])
  const groups = $derived(groupInstallations(jobs, $deferredInstallations))
  const indicators = $derived([
    { count: groups.counts.blocked, label: 'ブロック', color: 'danger', icon: 'i-material-symbols-block' },
    { count: groups.counts.review, label: '要確認', color: 'warning', icon: 'i-material-symbols-error-outline-rounded' },
    { count: groups.counts.failed, label: '失敗', color: 'danger', icon: 'i-material-symbols-error-outline-rounded' },
    { count: $waitingInstallations.length, label: '開始待ち', color: 'progress', icon: 'i-material-symbols-schedule-rounded' },
    { count: groups.counts.progress, label: '進行中', color: 'progress', icon: 'i-material-symbols-download-rounded' },
  ].filter(item => item.count))
  const summary = $derived(indicators.map(item => `${item.label} ${item.count}件`).join('、'))
  const active = $derived(indicators.length > 0)
  const panelTitle = $derived(active ? 'インストール状況' : 'インストール履歴')
  let panel: HTMLDivElement
  let closeButton = $state<HTMLButtonElement>()
  let historyOpen = $state(false)

  // タイトルバー以外（ヘルプ・作品画面）からも同じポップオーバーを開く。
  $effect(() => {
    panel.togglePopover($showInstallations && !$gameAdd)
  })
  function beforeToggle(event: ToggleEvent) {
    if ($gameAdd)
      return
    const open = event.newState === 'open'
    showInstallations.set(open)
    if (!open)
      historyOpen = false
  }
  function defer(job: InstallationJob) {
    updateInstallationToast(job)
    deferredInstallations.update(items => ({ ...items, [job.id]: job.updatedAt }))
    if (!active)
      showInstallations.set(false)
  }

  const messages: Partial<Record<InstallationState, string>> = {
    downloading: 'をダウンロードしています',
    review: 'のダウンロードについてブラウザが確認を求めています',
    held: 'のダウンロードがブラウザで保留されています',
    blocked: 'のダウンロードがブロックされました',
    failed: 'のインストールに失敗しました',
    ready: 'のインストールが完了しました',
  }
  let lastStates: Map<string, InstallationState> | undefined
  // パネルを表示するか状態が変化した時だけ構築し、ジョブごとの全作品走査を避ける。
  const worksByStore = $derived.by(() => {
    const DMM = new Map<string, SidebarWorkItem>()
    const DLsite = new Map<string, SidebarWorkItem>()
    for (const work of $sidebarWorks) {
      if (work.dmm && !DMM.has(work.dmm.storeId))
        DMM.set(work.dmm.storeId, work)
      if (work.dlsite && !DLsite.has(work.dlsite.storeId))
        DLsite.set(work.dlsite.storeId, work)
    }
    return { DMM, DLsite }
  })
  function workFor(job: InstallationJob) {
    return worksByStore[job.store].get(job.storeId)
  }
  function openWork(job: InstallationJob) {
    const work = workFor(job)
    if (!work)
      return
    showInstallations.set(false)
    navigateToTab(`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'works')!, work.id)}?${new URLSearchParams({ gamename: work.title })}`)
  }
  $effect(() => {
    // 更新されたジョブやブラウザで解消した失敗のIDを、端末に残し続けない。
    const deferredCount = Object.keys($deferredInstallations).length
    if (!$activity.isSuccess || !deferredCount)
      return
    const pending = groups.history.filter(job => job.phase !== 'ready')
    if (pending.length !== deferredCount)
      deferredInstallations.set(Object.fromEntries(pending.map(job => [job.id, job.updatedAt])))
  })
  $effect(() => {
    if (!$waitingInstallations.length)
      return
    const latest = new Map<string, number>()
    for (const job of jobs) {
      const key = `${job.store}:${job.storeId}`
      latest.set(key, Math.max(latest.get(key) ?? -Infinity, job.updatedAt))
    }
    const pending = $waitingInstallations.filter(w =>
      (latest.get(`${w.store}:${w.storeId}`) ?? -Infinity) < w.requestedAt - 2000)
    if (pending.length !== $waitingInstallations.length)
      waitingInstallations.set(pending)
  })
  $effect(() => {
    if (!$activity.data)
      return
    const current = new Map<string, InstallationState>()
    let refreshWorks = false
    for (const job of jobs) {
      const state = installationState(job)
      current.set(job.id, state)
      if (!lastStates || lastStates.get(job.id) === state)
        continue
      const message = state === 'downloading' && lastStates.has(job.id) ? undefined : messages[state]
      updateInstallationToast(job, message && `「${workFor(job)?.title ?? job.storeId}」${message}`, state === 'failed' || state === 'blocked')
      if (state === 'ready')
        refreshWorks = true
    }
    lastStates = current
    if (refreshWorks) {
      void queryClient.invalidateQueries({ queryKey: queryKeys.workLnk.all() })
      void queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.all() })
      void sidebarWorks.refetch()
    }
  })
</script>

{#if active}
  <button
    type='button'
    class='summary'
    title={`インストール状況 ${summary}`}
    aria-label={`インストール状況 ${summary}`}
    popovertarget='installations'
  >
    {#each indicators as item (item.label)}
      <span class='indicator {item.color}'>
        <span aria-hidden='true' class='{item.icon} h-4 w-4 shrink-0'></span>
        {item.label} {item.count}件
      </span>
    {/each}
    {#if indicators.length > 1}
      <span class='more'>+{indicators.slice(1).reduce((total, item) => total + item.count, 0)}</span>
    {/if}
  </button>
{/if}

{#snippet jobRow(job: InstallationJob, history: boolean)}
  {@const work = workFor(job)}
  <section class='py-3 space-y-1.5'>
    <div class='flex items-center gap-2'>
      {#if job.phase === 'ready'}
        <span aria-hidden='true' class='i-material-symbols-check-rounded h-4 w-4 shrink-0 text-[#99d6ae]'></span>
      {/if}
      {#if work}
        <button class='min-w-0 truncate bg-transparent text-left font-medium hover:underline' title={work.title} onclick={() => openWork(job)}>{work.title}</button>
      {:else}
        <span class='truncate font-medium'>{job.storeId}</span>
      {/if}
      <span class='ml-auto shrink-0 text-caption text-text-primary'>{job.store}{job.phase === 'ready' ? ' ・ 完了' : ''}</span>
    </div>
    {#if job.phase !== 'ready'}
      <InstallationStatus {job} onDefer={history ? undefined : () => defer(job)} />
    {/if}
  </section>
{/snippet}

<div
  bind:this={panel}
  id='installations'
  popover='auto'
  role='dialog'
  aria-labelledby='installation-heading'
  onbeforetoggle={beforeToggle}
  ontoggle={(event) => {
    if (event.newState === 'open')
      closeButton?.focus({ preventScroll: true })
  }}
  class='panel text-(body2 text-secondary)'
>
  {#if $showInstallations && !$gameAdd}
    <div class='flex shrink-0 items-center justify-between gap-2 px-4 pt-3'>
      <h2 id='installation-heading' class='text-body font-semibold'>{panelTitle}</h2>
      <button
        bind:this={closeButton}
        type='button'
        aria-label='閉じる'
        class='grid h-7 w-7 place-items-center rounded bg-transparent text-text-primary hover:bg-bg-button-hover'
        popovertarget='installations'
        popovertargetaction='hide'
      >
        <span aria-hidden='true' class='i-iconoir-cancel h-4 w-4'></span>
      </button>
    </div>
    <div class='min-h-0 overflow-y-auto overscroll-contain px-4 pb-1 divide-y divide-border-primary'>
      {#if $activity.isError}
        <div class='py-3 space-y-2'>
          <p role='alert' class='danger break-words'>インストール状況を読み込めませんでした。{String($activity.error)}</p>
          <Button small text='もう一度確認' onclick={() => get(activity).refetch()} />
        </div>
      {:else if $activity.isPending}
        <p role='status' class='py-3'>インストール状況を読み込んでいます…</p>
      {:else if !jobs.length && !$waitingInstallations.length}
        <p class='py-3'>インストールの記録はありません。作品画面の「インストール」から開始できます。</p>
      {/if}
      {#each groups.attention as job (job.id)}
        {@render jobRow(job, false)}
      {/each}
      {#each $waitingInstallations as request (request.workId)}
        <section class='py-3 space-y-2'>
          <h3 class='break-words font-medium'>{request.title}</h3>
          <WaitingInstallation {request} />
        </section>
      {/each}
      {#each groups.progress as job (job.id)}
        {@render jobRow(job, false)}
      {/each}
      {#if groups.history.length}
        {#if active}
          <button class='w-full flex items-center gap-1.5 bg-transparent py-3 text-(body3 text-primary) hover:text-text-secondary' aria-expanded={historyOpen} onclick={() => historyOpen = !historyOpen}>
            <span aria-hidden='true' class='i-material-symbols-chevron-right-rounded h-4 w-4' class:rotate-90={historyOpen}></span>
            インストール履歴
            <span class='ml-auto tabular-nums'>{groups.history.length}件</span>
          </button>
        {/if}
        {#if !active || historyOpen}
          {#each groups.history as job (job.id)}
            {@render jobRow(job, true)}
          {/each}
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .summary {
    display: flex;
    gap: 0.75rem;
    align-items: center;
    height: 1.75rem;
    margin-inline-end: 0.25rem;
    padding: 0 0.5rem;
    border-radius: 5px;
    background: transparent;
    white-space: nowrap;
    font-size: 0.75rem;
    font-variant-numeric: tabular-nums;
  }
  .summary:hover, .summary:has(+ .panel:popover-open) { background: #ffffff16; }
  .indicator { display: inline-flex; align-items: center; gap: 0.25rem; }
  .more { display: none; }
  .warning { color: #f8cb75; }
  .danger { color: #ffaaa4; }
  .progress { color: #d0c5fa; }
  .panel {
    position: fixed;
    inset: 2.25rem clamp(8px, 100vw - 24rem - 8px, 12.75rem) auto auto;
    margin: 0;
    padding: 0;
    width: min(24rem, 100vw - 16px);
    max-height: min(30rem, 100dvh - 2.75rem);
    border: 1px solid #515b67;
    border-radius: 10px;
    background: #2d333b;
    box-shadow: 0 12px 38px #05081073, 0 2px 8px #10141950;
    overflow: hidden;
  }
  .panel:popover-open { display: flex; flex-direction: column; }
  @media (max-width: 45rem) {
    .summary:has(.indicator:nth-child(3)) .indicator:not(:first-child) { display: none; }
    .summary:has(.indicator:nth-child(3)) .more { display: inline; }
  }
  @media (max-width: 27rem) {
    .summary { gap: 0.25rem; margin: 0; padding: 0 0.25rem; }
    .indicator:not(:first-child) { display: none; }
    .more { display: inline; }
  }
</style>
