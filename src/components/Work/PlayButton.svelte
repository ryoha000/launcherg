<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import APopover from '@/components/UI/APopover.svelte'
  import Button from '@/components/UI/Button.svelte'
  import ButtonBase from '@/components/UI/ButtonBase.svelte'
  import InstallationAction from '@/components/Work/InstallationAction.svelte'
  import InstallPopover from '@/components/Work/InstallPopover.svelte'
  import PlayPopover from '@/components/Work/PlayPopover.svelte'
  import { useIntegrationActivityQuery } from '@/lib/data/queries/integrationActivity'
  import { useLaunchWorkMutation, useWorkLnkQuery } from '@/lib/data/queries/workLnk'
  import { installationForWork } from '@/lib/installation'
  import { installationRequest, showInstallations, waitingInstallations } from '@/store/gameAdd'
  import { stripQueryParams } from '@/store/tabs/schema'

  interface Props {
    workDetail: WorkDetailsVm
    autoPlay?: boolean
  }

  let { workDetail, autoPlay = false }: Props = $props()

  const workLnkQuery = useWorkLnkQuery(workDetail.id)
  const activity = useIntegrationActivityQuery()
  const waiting = $derived($waitingInstallations.find(w => w.workId === workDetail.id))
  const job = $derived(installationForWork($activity.data?.jobs ?? [], workDetail))
  const isNotInstalled = $derived(!$workLnkQuery.data?.length)

  const launch = useLaunchWorkMutation()
  function start(runAs: 'admin' | 'user' | 'default') {
    if (!$launch.isPending)
      $launch.mutate({ workId: workDetail.id, runAs })
  }
  let autoPlayHandled = $state(false)

  const consumeAutoPlayQuery = () => {
    const nextHref = stripQueryParams(window.location.href, ['play'])
    window.history.replaceState({}, '', nextHref)
  }

  const maybeAutoPlay = () => {
    if (!autoPlay || autoPlayHandled || isNotInstalled) {
      return
    }
    autoPlayHandled = true
    consumeAutoPlayQuery()
    void start('default')
  }

  $effect(() => {
    maybeAutoPlay()
  })

  const dmmUrlForInstall = $derived.by<string | null>(() => {
    const dmm = workDetail.dmm
    if (!dmm) {
      return null
    }
    const payload = {
      type: 'download',
      value: {
        game: {
          storeId: dmm.storeId,
          category: dmm.category,
          subcategory: dmm.subcategory,
        },
        parentPack: dmm.parentPack ?? undefined,
      },
    }
    const url = new URL('https://dlsoft.dmm.co.jp/library/')
    url.hash = new URLSearchParams({ launcherg: JSON.stringify(payload) }).toString()
    return url.toString()
  })
  const dlsiteUrlForInstall = $derived.by(() => {
    const dlsite = workDetail.dlsite
    if (!dlsite) {
      return null
    }
    const payload = {
      type: 'download',
      value: {
        game: { storeId: dlsite.storeId, category: dlsite.category },
      },
    }
    const url = new URL(`https://play.dlsite.com/work/${encodeURIComponent(dlsite.storeId)}/tree`)
    url.searchParams.set('launcherg', JSON.stringify(payload))
    return url.toString()
  })

  const installOptions = $derived.by(() => {
    const options: { store: 'DMM' | 'DLsite', installUrl: string }[] = []
    if (dmmUrlForInstall) {
      options.push({ store: 'DMM', installUrl: dmmUrlForInstall })
    }
    if (dlsiteUrlForInstall) {
      options.push({ store: 'DLsite', installUrl: dlsiteUrlForInstall })
    }
    return options
  })

  const installPopoverOptions = $derived(installOptions.map(option => option.store))

  const install = (url: string) => {
    if (waiting || job) {
      showInstallations.set(true)
      return
    }
    const option = installOptions.find(o => o.installUrl === url)
    if (!option)
      return
    const storeId = option.store === 'DMM' ? workDetail.dmm?.storeId : workDetail.dlsite?.storeId
    if (storeId)
      installationRequest.set({ workId: workDetail.id, title: workDetail.title, store: option.store, storeId, url })
  }
</script>

<div class='h-8 min-w-0 flex items-center'>
  {#if isNotInstalled}
    {#if waiting}
      <Button
        leftIcon='i-material-symbols-schedule-rounded'
        text='開始待ち'
        rightIcon='i-material-symbols-keyboard-arrow-down-rounded'
        onclick={() => showInstallations.set(true)}
      />
    {:else if job}
      <InstallationAction {job} />
    {:else if installOptions.length > 0}
      <Button
        appendClass='rounded-r-0'
        leftIcon='i-material-symbols-download-rounded'
        text='インストール'
        disabled={$workLnkQuery.isPending}
        onclick={() => install(installOptions[0].installUrl)}
      />
      <APopover>
        {#snippet button({ open })}
          <ButtonBase
            ariaLabel='インストール元の選択'
            appendClass='h-8 w-8 flex items-center justify-center rounded-l-0'
            tooltip={open
              ? undefined
              : {
                content: 'インストール元の選択',
                placement: 'bottom',
                theme: 'default',
                delay: 1000,
              }}
          >
            <div
              class='i-material-symbols-arrow-drop-down h-5 w-5 color-ui-tertiary'
              class:rotate-180={open}
            ></div>
          </ButtonBase>
        {/snippet}
        {#snippet children({ close })}
          <InstallPopover
            close={close}
            options={installPopoverOptions}
            install={(store) => {
              const url = installOptions.find(option => option.store === store)?.installUrl
              if (url) {
                install(url)
              }
            }}
          />
        {/snippet}
      </APopover>
    {/if}
  {:else}
    <Button
      appendClass='rounded-r-0'
      leftIcon='i-material-symbols-power-rounded'
      text={$launch.isPending ? '起動準備中…' : 'プレイ'}
      disabled={$launch.isPending}
      variant='success'
      onclick={() => start('default')}
    />
    <APopover>
      {#snippet button({ open })}
        <ButtonBase
          ariaLabel='起動オプション'
          appendClass='h-8 w-8 flex items-center justify-center rounded-l-0'
          tooltip={open
            ? undefined
            : {
              content: 'このゲームの設定',
              placement: 'bottom',
              theme: 'default',
              delay: 1000,
            }}
          variant='success'
        >
          <div
            class='i-material-symbols-arrow-drop-down h-5 w-5 color-text-white'
            class:rotate-180={open}
          ></div>
        </ButtonBase>
      {/snippet}
      {#snippet children({ close })}
        <PlayPopover
          close={close}
          play={() => {
            start('user')
          }}
          playAdmin={() => {
            start('admin')
          }}
          install={(store) => {
            const url = installOptions.find(option => option.store === store)?.installUrl
            if (url) {
              install(url)
            }
          }}
          installOptions={installPopoverOptions}
        />
      {/snippet}
    </APopover>
  {/if}
</div>
