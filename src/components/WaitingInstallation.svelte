<script lang='ts'>
  import type { InstallationRequest } from '@/store/gameAdd'
  import { get } from 'svelte/store'
  import Button from '@/components/UI/Button.svelte'
  import CopyField from '@/components/UI/CopyField.svelte'
  import { useOpenUrlMutation } from '@/lib/data/queries/integrationActivity'
  import { gameAdd, waitingInstallations } from '@/store/gameAdd'

  const { request }: { request: InstallationRequest } = $props()
  const open = useOpenUrlMutation()
  let error = $state('')
  async function reopen() {
    try {
      error = ''
      await get(open).mutateAsync(request.url)
    }
    catch (cause) { error = String(cause) }
  }
</script>
<div class='text-text-primary space-y-2'>
  <p class='text-body2 font-medium'>ダウンロードの開始を待っています</p>
  <p class='text-(body2 text-secondary)'>{request.store}の画面でログインや確認が求められていないか確認してください。ダウンロードが始まると、ここに進み具合を表示します。</p>
  <div class='flex flex-wrap gap-2'>
    <Button text='ストアをもう一度開く' onclick={reopen} disabled={$open.isPending} />
    <Button text='ブラウザの設定を確認' onclick={() => gameAdd.set({ setup: true })} />
    <Button text='この表示を閉じる' onclick={() => waitingInstallations.update(items => items.filter(i => i.workId !== request.workId))} />
  </div>
  <p class='text-(body2 text-tertiary)'>この表示を閉じても、ブラウザで始まったダウンロードは続きます。</p>
  <details class='text-(body2 text-secondary)'>
    <summary class='cursor-pointer'>別のブラウザで開いた場合</summary>
    <p class='my-2'>URLをコピーして、Launchergの拡張機能を追加したブラウザで開いてください。</p>
    <CopyField value={request.url} label='ダウンロードページのURL' />
  </details>
  {#if error}<p role='alert' class='text-accent-error'>{error}</p>{/if}
</div>
