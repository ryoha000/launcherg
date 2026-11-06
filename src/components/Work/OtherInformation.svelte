<script lang='ts'>
  import type { WorkDetailsVm } from '@/lib/command'
  import { get } from 'svelte/store'
  import Modal from '@/components/UI/Modal.svelte'
  import OtherInfomationSection from '@/components/Work/OtherInfomationSection.svelte'
  import PathEntries from '@/components/Work/PathEntries.svelte'
  import { useCopyTextMutation } from '@/lib/data/queries/clipboard'
  import { showErrorToast, showInfoToast } from '@/lib/toast'

  interface Props {
    isOpen: boolean
    workDetail: WorkDetailsVm
  }

  let { isOpen = $bindable(), workDetail }: Props = $props()
  const copyWorkId = useCopyTextMutation()

  async function handleCopyWorkId() {
    if (get(copyWorkId).isPending)
      return

    try {
      await get(copyWorkId).mutateAsync(workDetail.id)
      showInfoToast('Work IDをコピーしました')
    }
    catch {
      showErrorToast('Work IDをコピーできませんでした')
    }
  }
</script>

<Modal
  {isOpen}
  onclose={() => (isOpen = false)}
  oncancel={() => (isOpen = false)}
  title='Infomation'
  autofocusCloseButton
  withFooter={false}
>
  <div class='space-y-4'>
    <OtherInfomationSection label='Work ID'>
      <button
        type='button'
        aria-label='Work IDをコピー'
        title='クリックしてWork IDをコピー'
        class='cursor-pointer appearance-none break-all border-0 rounded bg-transparent p-0 text-left text-text-secondary hover:underline focus-visible:(outline-2 outline-text-secondary outline-offset-2 outline)'
        disabled={$copyWorkId.isPending}
        onclick={handleCopyWorkId}
      >
        {workDetail.id}
      </button>
    </OtherInfomationSection>
    <OtherInfomationSection label='Title' value={workDetail.title} />
    <OtherInfomationSection label='ErogameScape ID' value={workDetail.erogamescapeId ?? 'EGS ID未連携'} />
    <OtherInfomationSection label='DMM/DLsite 購入履歴連携'>
      {#if !workDetail.dmm && !workDetail.dlsite}
        <div>購入履歴連携で登録されたゲームではありません</div>
      {:else}
        <div class='grid grid-cols-2 gap-2'>
          <div>
            <div>DMM</div>
            {#if workDetail.dmm}
              <div>{workDetail.dmm.storeId}/{workDetail.dmm.category}/{workDetail.dmm.subcategory}</div>
            {:else}
              <div>未連携</div>
            {/if}
          </div>
          <div>
            <div>DLsite</div>
            {#if workDetail.dlsite}
              <div>{workDetail.dlsite.storeId}/{workDetail.dlsite.category}</div>
            {:else}
              <div>未連携</div>
            {/if}
          </div>
        </div>
      {/if}
    </OtherInfomationSection>
    <OtherInfomationSection label='Paths'>
      <PathEntries
        items={[
          { label: 'サムネイル', path: workDetail.thumbnail?.path },
          { label: 'ダウンロード', path: workDetail.latestDownloadPath?.downloadPath },
          { label: 'ゲーム', path: workDetail.originalPath },
        ]}
      />
    </OtherInfomationSection>
  </div>
</Modal>
