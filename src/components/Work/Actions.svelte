<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import type { AllGameCacheOne } from '@/lib/types'
  import { goto } from '@mateothegreat/svelte5-router'
  import { get } from 'svelte/store'
  import ImportManually from '@/components/Sidebar/ImportManually.svelte'
  import APopover from '@/components/UI/APopover.svelte'
  import Button from '@/components/UI/Button.svelte'
  import ButtonCancel from '@/components/UI/ButtonCancel.svelte'
  import ButtonIcon from '@/components/UI/ButtonIcon.svelte'
  import DeleteElement from '@/components/Work/DeleteElement.svelte'
  import Installation from '@/components/Work/Installation.svelte'
  import OtherInformation from '@/components/Work/OtherInformation.svelte'
  import PlayButton from '@/components/Work/PlayButton.svelte'
  import SettingPopover from '@/components/Work/SettingPopover.svelte'

  import {
    commandGetWorkPaths,
    commandOpenFolder,
    commandUpdateWorkLike,
  } from '@/lib/command'
  import { useUpdateWorkCatalogMutation } from '@/lib/data/queries/integrationActivity'
  import { sidebarWorks } from '@/store/sidebarWorks'

  interface Props {
    workDetail: WorkDetailsVm
    id: string
    autoPlay?: boolean
  }

  const { workDetail, id, autoPlay = false }: Props = $props()

  let isLike = $state(!!workDetail.likeAt)

  const toggleLike = async () => {
    await commandUpdateWorkLike(workDetail.id, !isLike)
    isLike = !isLike
    sidebarWorks.updateLike(id, isLike)
  }

  const lnksPromise = $derived((async () => {
    const { lnks } = await commandGetWorkPaths(workDetail.id)
    return lnks
  })())

  const openGameFolder = (fallbackLnkPath?: string) => {
    const path = workDetail.originalPath ?? fallbackLnkPath
    if (path) {
      void commandOpenFolder(path)
    }
  }

  let isOpenImportManually = $state(false)
  const updateCatalog = useUpdateWorkCatalogMutation()
  let catalogError = $state('')
  const onChangeGame = async (
    _exePath: string | null,
    _lnkPath: string | null,
    gameCache: AllGameCacheOne,
  ) => {
    catalogError = ''
    try {
      await get(updateCatalog).mutateAsync({ workId: workDetail.id, gameCache })
      isOpenImportManually = false
    }
    catch (cause) { catalogError = String(cause) }
  }

  let isOpenDelete = $state(false)
  let isOpenOtherInformation = $state(false)
</script>

{#await lnksPromise then lnks}
  <div class='min-w-0 w-full flex flex-wrap items-center gap-4'>
    <PlayButton workDetail={workDetail} autoPlay={autoPlay} />
    <Button
      leftIcon='i-material-symbols-drive-file-rename-outline'
      text='メモ'
      onclick={() => goto(`/memos/${id}?gamename=${workDetail.title}`)}
    />
    <div class='ml-auto flex items-center gap-2'>
      <ButtonCancel
        icon={isLike
          ? 'i-material-symbols-favorite-rounded'
          : 'i-material-symbols-favorite-outline-rounded'}
        onclick={toggleLike}
      />
      <APopover panelClass='right-0'>
        {#snippet button()}
          <ButtonIcon icon='i-material-symbols-menu-rounded' />
        {/snippet}
        {#snippet children({ close })}
          <SettingPopover
            onclose={() => close()}
            onselectChange={() => (isOpenImportManually = true)}
            onselectDelete={() => (isOpenDelete = true)}
            onselectOpen={() => openGameFolder(lnks[0]?.lnkPath)}
            onselectOtherInfomation={() => (isOpenOtherInformation = true)}
          />
        {/snippet}
      </APopover>
    </div>
  </div>
  <Installation {workDetail} />
  <ImportManually
    bind:isOpen={isOpenImportManually}
    idInput={`${workDetail.erogamescapeId ?? ''}`}
    withInputPath={false}
    busy={$updateCatalog.isPending}
    errorMessage={catalogError}
    path={(lnks[0]?.lnkPath ?? '')}
    onconfirm={onChangeGame}
    oncancel={() => (isOpenImportManually = false)}
  />
  <DeleteElement bind:isOpen={isOpenDelete} {workDetail} />
  <OtherInformation bind:isOpen={isOpenOtherInformation} {workDetail} />
{/await}
