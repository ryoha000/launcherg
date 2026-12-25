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
  import OtherInformation from '@/components/Work/OtherInformation.svelte'
  import PlayButton from '@/components/Work/PlayButton.svelte'
  import SettingPopover from '@/components/Work/SettingPopover.svelte'

  import { commandOpenFolder } from '@/lib/command'
  import { useUpdateWorkCatalogMutation } from '@/lib/data/queries/integrationActivity'
  import { useSetWorksHiddenMutation, useUpdateWorkLikeMutation } from '@/lib/data/queries/workDetails'
  import { useWorkLnkQuery } from '@/lib/data/queries/workLnk'

  interface Props {
    workDetail: WorkDetailsVm
    id: string
    autoPlay?: boolean
  }

  const { workDetail, id, autoPlay = false }: Props = $props()

  const isLike = $derived(!!workDetail.likeAt)
  const favorite = useUpdateWorkLikeMutation()
  const toggleLike = () => {
    get(favorite).mutate({ workId: workDetail.id, isLike: !isLike })
  }

  const visibility = useSetWorksHiddenMutation()
  const workLnkQuery = useWorkLnkQuery(id)
  const lnkPath = $derived($workLnkQuery.data?.[0]?.[1])

  const openGameFolder = () => {
    const path = workDetail.originalPath ?? lnkPath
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
      ariaLabel={isLike ? 'お気に入りから外す' : 'お気に入りに追加'}
      disabled={$favorite.isPending}
      onclick={toggleLike}
    />
    <APopover align='end'>
      {#snippet button()}
        <ButtonIcon icon='i-material-symbols-menu-rounded' ariaLabel='ゲームのオプション' />
      {/snippet}
      {#snippet children({ close })}
        <SettingPopover
          {workDetail}
          onVisibilityChange={(workIds, hidden) => $visibility.mutate({ workIds, hidden })}
          onclose={() => close()}
          onselectChange={() => (isOpenImportManually = true)}
          onselectDelete={() => (isOpenDelete = true)}
          onselectOpen={openGameFolder}
          onselectOtherInfomation={() => (isOpenOtherInformation = true)}
        />
      {/snippet}
    </APopover>
  </div>
</div>
<ImportManually
  bind:isOpen={isOpenImportManually}
  idInput={`${workDetail.erogamescapeId ?? ''}`}
  withInputPath={false}
  busy={$updateCatalog.isPending}
  errorMessage={catalogError}
  path={lnkPath ?? ''}
  onconfirm={onChangeGame}
  oncancel={() => (isOpenImportManually = false)}
/>
<DeleteElement bind:isOpen={isOpenDelete} {workDetail} />
<OtherInformation bind:isOpen={isOpenOtherInformation} {workDetail} />
