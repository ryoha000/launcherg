<script lang='ts'>
  import { get } from 'svelte/store'
  import ExtensionSetup from '@/components/ExtensionSetup.svelte'
  import Button from '@/components/UI/Button.svelte'
  import InputPath from '@/components/UI/InputPath.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import { useIntegrationActivityQuery, useOpenUrlMutation } from '@/lib/data/queries/integrationActivity'
  import { useStorageSettingsMutation, useStorageSettingsQuery } from '@/lib/data/queries/storagePaths'
  import { queryClient } from '@/lib/data/queryClient'
  import { queryKeys } from '@/lib/data/queryKeys'
  import { updateInstallationToast } from '@/lib/toast'
  import { installationRequest, waitingInstallations } from '@/store/gameAdd'

  const activity = useIntegrationActivityQuery()
  const storage = useStorageSettingsQuery()
  const saveStorage = useStorageSettingsMutation()
  const openUrl = useOpenUrlMutation()
  let initialized = $state(false)
  let directory = $state('')
  let initialDirectory = $state('')
  let error = $state('')
  const busy = $derived($saveStorage.isPending || $openUrl.isPending)
  $effect(() => {
    if (!$installationRequest) {
      initialized = false
      error = ''
    }
    else if (!initialized && $storage.data && $activity.data) {
      directory = $storage.data.downloadedGameStorageDir ?? $activity.data.downloadDirectory
      initialDirectory = directory.trim()
      initialized = true
      error = ''
    }
  })
  function close() {
    if (!busy)
      installationRequest.set(null)
  }
  async function start() {
    const request = $installationRequest
    if (!request || !$storage.data)
      return
    error = ''
    try {
      const nextDirectory = directory.trim()
      if (nextDirectory !== initialDirectory) {
        await get(saveStorage).mutateAsync({ ...$storage.data, downloadedGameStorageDir: nextDirectory || null })
        initialDirectory = nextDirectory
        await queryClient.invalidateQueries({ queryKey: queryKeys.integrationActivity.all() })
      }
      await get(openUrl).mutateAsync(request.url)
      waitingInstallations.update(items => [{ ...request, requestedAt: Date.now() }, ...items.filter(i => i.workId !== request.workId)])
      installationRequest.set(null)
      updateInstallationToast(request, `「${request.title}」のダウンロード開始を待っています`)
    }
    catch (cause) { error = String(cause) }
  }
</script>

<Modal isOpen={$installationRequest !== null} title='ゲームをインストール' withFooter={false} onclose={close}>
  <div class='space-y-5'>
    <h3 class='text-h3 font-semibold'>{$installationRequest?.title}</h3>
    {#if $activity.isError || $storage.isError}
      <p role='alert' class='text-accent-error'>ブラウザの接続状態または保存先を確認できませんでした。</p>
      <Button text='もう一度確認' onclick={() => {
        void get(activity).refetch()
        void get(storage).refetch()
      }} />
    {:else if !$activity.data || !$storage.data}
      <p role='status'>ブラウザの接続状態と保存先を確認しています…</p>
    {:else if !$activity.data.connected}
      <ExtensionSetup />
    {:else}
      <p class='text-(body2 text-secondary)'>ブラウザで{$installationRequest?.store}を開き、ゲームのダウンロードを開始します。ログインを求められたら、ブラウザでログインしてください。</p>
      <fieldset disabled={busy} class='min-w-0 space-y-2'>
        <InputPath path={directory} on:update={e => directory = e.detail.value} label='ゲームの保存先' directory withFilter={false} placeholder='空欄で既定の保存先を使用' />
        <p class='text-(body2 text-tertiary)'>この中にゲームごとのフォルダを作成します。変更した保存先は次回以降にも使用します。</p>
      </fieldset>
      <p class='text-(body2 text-tertiary)'>進み具合は作品画面と右上の件数から確認できます。ダウンロードしたファイルは、インストール後も削除されません。</p>
      <div class='flex justify-end gap-2'>
        <Button text='キャンセル' onclick={close} disabled={busy} />
        <Button text={busy ? '準備しています…' : 'インストールを開始'} variant='success' onclick={start} disabled={busy} />
      </div>
    {/if}
    {#if error}<p role='alert' class='text-accent-error'>{error}</p>{/if}
  </div>
</Modal>
