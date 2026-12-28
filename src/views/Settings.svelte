<script lang='ts'>
  import { get } from 'svelte/store'
  import PlayRecording from '@/components/PlayRecording.svelte'
  import RatingSettings from '@/components/RatingSettings.svelte'
  import Button from '@/components/UI/Button.svelte'
  import InputPath from '@/components/UI/InputPath.svelte'
  import { useIntegrationActivityQuery } from '@/lib/data/queries/integrationActivity'
  import { useStorageSettingsMutation, useStorageSettingsQuery } from '@/lib/data/queries/storagePaths'
  import { queryClient } from '@/lib/data/queryClient'
  import { queryKeys } from '@/lib/data/queryKeys'

  const storage = useStorageSettingsQuery()
  const save = useStorageSettingsMutation()
  const activity = useIntegrationActivityQuery()
  let imageDirectory = $state('')
  let gameDirectory = $state('')
  let initialized = $state(false)
  let error = $state('')
  let saved = $state(false)
  $effect(() => {
    if ($storage.data && !initialized) {
      imageDirectory = $storage.data.imageStorageDir ?? ''
      gameDirectory = $storage.data.downloadedGameStorageDir ?? ''
      initialized = true
    }
  })
  async function saveSettings() {
    error = ''
    saved = false
    try {
      await get(save).mutateAsync({ imageStorageDir: imageDirectory.trim() || null, downloadedGameStorageDir: gameDirectory.trim() || null })
      await queryClient.invalidateQueries({ queryKey: queryKeys.integrationActivity.all() })
      saved = true
    }
    catch (cause) { error = String(cause) }
  }
</script>
<div class='mx-auto h-full max-w-2xl overflow-y-auto p-8 text-text-primary'>
  <h1 class='text-h2 font-semibold'>設定</h1>
  <div class='mt-6'><PlayRecording /></div>
  <div class='mt-6 border-t border-border-primary pt-5'><RatingSettings /></div>
  {#if $storage.isError}
    <p role='alert' class='mt-6 text-accent-error'>設定を読み込めませんでした。</p>
    <Button text='もう一度読み込む' onclick={() => get(storage).refetch()} />
  {:else if !initialized}<p class='mt-6'>読み込んでいます…</p>
  {:else}
    <section class='mt-8 space-y-5'>
      <h2 class='text-h3 font-medium'>ゲームの保存先</h2>
      <p class='break-all text-(body2 text-secondary)'>現在の保存先：{$activity.data?.downloadDirectory ?? '確認中…'}</p>
      <InputPath path={gameDirectory} label='保存するフォルダ' on:update={(e) => {
        gameDirectory = e.detail.value
        saved = false
      }} directory withFilter={false} placeholder='空欄で既定の保存先を使用' />
      <p class='text-(body2 text-tertiary)'>次にインストールするゲームから使用します。既存のゲームは移動しません。</p>
    </section>
    <details class='mt-8 border-t border-border-primary pt-5'>
      <summary class='cursor-pointer text-body2 font-medium'>画像の保存先</summary>
      <div class='mt-4 space-y-3'>
        <InputPath path={imageDirectory} label='画像を保存するフォルダ' on:update={(e) => {
          imageDirectory = e.detail.value
          saved = false
        }} directory withFilter={false} placeholder='空欄で既定の保存先を使用' />
        <p class='text-(body2 text-tertiary)'>ゲームのサムネイルとアイコンに使用します。既存の画像は移動しません。</p>
      </div>
    </details>
    <div class='mt-8 flex items-center gap-4'>
      <Button text={$save.isPending ? '保存しています…' : '変更を保存'} onclick={saveSettings} disabled={$save.isPending} variant='success' />
      {#if saved}<p role='status' class='text-accent-success'>保存しました</p>{/if}
    </div>
    {#if error}<p role='alert' class='mt-4 text-accent-error'>{error}</p>{/if}
  {/if}
</div>
