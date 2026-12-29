<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import type { AllGameCacheOne } from '@/lib/types'
  import { goto } from '@mateothegreat/svelte5-router'
  import { get } from 'svelte/store'
  import ImportManually from '@/components/Sidebar/ImportManually.svelte'
  import TabletAction from '@/components/Tablet/TabletAction.svelte'
  import APopover from '@/components/UI/APopover.svelte'
  import ButtonIcon from '@/components/UI/ButtonIcon.svelte'
  import DeleteElement from '@/components/Work/DeleteElement.svelte'
  import OtherInformation from '@/components/Work/OtherInformation.svelte'
  import PlayButton from '@/components/Work/PlayButton.svelte'
  import SettingPopover from '@/components/Work/SettingPopover.svelte'

  import { commandOpenFolder } from '@/lib/command'
  import { useUpdateWorkCatalogMutation } from '@/lib/data/queries/integrationActivity'
  import { useSetWorksHiddenMutation, useUpdateWorkLikeMutation } from '@/lib/data/queries/workDetails'
  import { useWorkLnkQuery } from '@/lib/data/queries/workLnk'
  import { ROUTE_REGISTRY } from '@/router/const'
  import { buildPath } from '@/store/tabs/schema'

  interface Props {
    workDetail: WorkDetailsVm
    id: string
    autoPlay?: boolean
  }

  const { workDetail, id, autoPlay = false }: Props = $props()
  const memoHref = $derived(`${buildPath(ROUTE_REGISTRY.find(r => r.kind === 'memos')!, id)}?${new URLSearchParams({ gamename: workDetail.title })}`)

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

<div class='actions min-w-0 w-full'>
  <div class='action-row'>
    <PlayButton workDetail={workDetail} autoPlay={autoPlay} />
    <div class='secondary flex items-center justify-end gap-1'>
      <button
        class='memo h-8 flex items-center justify-center gap-1.5 rounded bg-transparent px-2 text-(body2 text-primary) hover:bg-bg-button-hover'
        aria-label='メモ'
        title='メモ'
        onclick={() => goto(memoHref)}
      >
        <span class='i-material-symbols-drive-file-rename-outline h-4 w-4' aria-hidden='true'></span>
        <span class='memo-text'>メモ</span>
      </button>
      <ButtonIcon
        variant='invisible'
        iconClass={isLike ? 'color-[#ef91ac]' : 'color-text-primary'}
        icon={isLike
          ? 'i-material-symbols-favorite-rounded'
          : 'i-material-symbols-favorite-outline-rounded'}
        ariaLabel={isLike ? 'お気に入りから外す' : 'お気に入りに追加'}
        disabled={$favorite.isPending}
        onclick={toggleLike}
      />
      <APopover align='end'>
        {#snippet button()}
          <ButtonIcon icon='i-material-symbols-menu-rounded' ariaLabel='ゲームのオプション' variant='invisible' iconClass='color-text-primary' />
        {/snippet}
        {#snippet children({ close })}
          <SettingPopover
            {workDetail}
            onVisibilityChange={(workIds, hidden) => $visibility.mutate({ workIds, hidden })}
            onclose={() => close()}
            onselectChange={() => {
              catalogError = ''
              isOpenImportManually = true
            }}
            onselectDelete={() => (isOpenDelete = true)}
            onselectOpen={openGameFolder}
            onselectOtherInfomation={() => (isOpenOtherInformation = true)}
          />
        {/snippet}
      </APopover>
    </div>
  </div>
  {#if lnkPath}
    {#key id}
      <TabletAction workId={id} linkId={$workLnkQuery.data?.[0]?.[0]} />
    {/key}
  {/if}
</div>
<ImportManually
  bind:isOpen={isOpenImportManually}
  currentId={workDetail.erogamescapeId}
  currentTitle={workDetail.title}
  withInputPath={false}
  busy={$updateCatalog.isPending}
  errorMessage={catalogError}
  path={lnkPath ?? workDetail.originalPath ?? ''}
  onconfirm={onChangeGame}
  oncancel={() => (isOpenImportManually = false)}
/>
<DeleteElement bind:isOpen={isOpenDelete} {workDetail} />
<OtherInformation bind:isOpen={isOpenOtherInformation} {workDetail} />

<style>
  .actions { container-type: inline-size; }
  .action-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.75rem;
  }
  @container (max-width: 21rem) {
    .memo-text { display: none; }
    .memo { width: 2rem; padding: 0; }
    .secondary { gap: 0; }
    .action-row { gap: 0.5rem; }
  }
  @container (max-width: 17rem) {
    .action-row { grid-template-columns: minmax(0, 1fr); }
  }
</style>
