<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import OptionButton from '@/components/UI/OptionButton.svelte'

  import { packVisibilityTargets } from '@/lib/workVisibility'
  import { sidebarWorks } from '@/store/sidebarWorks'

  let { workDetail, onVisibilityChange, onclose, onselectChange, onselectDelete, onselectOpen, onselectOtherInfomation }: {
    workDetail: WorkDetailsVm
    onVisibilityChange: (workIds: string[], hidden: boolean) => void
    onclose: () => void
    onselectChange: () => void
    onselectDelete: () => void
    onselectOpen: () => void
    onselectOtherInfomation: () => void
  } = $props()

  const pack = $derived(packVisibilityTargets($sidebarWorks, workDetail.dmm?.parentPack))
  let keepSaved = $state(true)
  const canKeepSaved = $derived(pack.hideExceptSaved.length > 0 && pack.hideExceptSaved.length < pack.hide.length)
  const hideIds = $derived(canKeepSaved && keepSaved ? pack.hideExceptSaved : pack.hide)

  function changeVisibility(ids: string[], hidden: boolean) {
    onclose()
    onVisibilityChange(ids, hidden)
  }
</script>

<div>
  <div
    class='flex items-center gap-4 p-(y-2 l-4 r-2) text-(body3 text-primary) font-bold'
  >
    <div class='whitespace-nowrap'>ゲームのオプション</div>
    <button
      onclick={onclose}
      class='i-iconoir-cancel ml-auto h-5 w-5 color-text-tertiary transition-all hover:color-text-primary'
      aria-label='閉じる'
    ></button>
  </div>
  <OptionButton
    text='ゲームのフォルダーを開く'
    onclick={() => {
      onclose()
      onselectOpen()
    }}
  />
  <OptionButton
    text='違うゲームに変更する'
    onclick={() => {
      onclose()
      onselectChange()
    }}
  />
  <OptionButton
    text={workDetail.isHidden ? 'このゲームの非表示を解除する' : 'このゲームを非表示にする'}
    onclick={() => changeVisibility([workDetail.id], !workDetail.isHidden)}
  />
  {#if pack.size > 1}
    {#if hideIds.length}
      <OptionButton
        text={`同じセットの${hideIds.length}本を非表示にする`}
        onclick={() => changeVisibility(hideIds, true)}
      />
      {#if canKeepSaved}
        <label class='flex cursor-pointer items-center gap-2 px-4 pb-2 text-(caption text-secondary)'>
          <input type='checkbox' bind:checked={keepSaved} />
          お気に入り・インストール済みを残す
        </label>
      {/if}
    {/if}
    {#if pack.restore.length}
      <OptionButton
        text={`同じセットの${pack.restore.length}本の非表示を解除する`}
        onclick={() => changeVisibility(pack.restore, false)}
      />
    {/if}
  {/if}
  <OptionButton
    text='登録したゲームから削除する'
    onclick={() => {
      onclose()
      onselectDelete()
    }}
  />
  <OptionButton
    text='その他の情報'
    onclick={() => {
      onclose()
      onselectOtherInfomation()
    }}
  />
</div>
