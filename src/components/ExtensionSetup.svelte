<script lang='ts'>
  import { get } from 'svelte/store'
  import Button from '@/components/UI/Button.svelte'
  import CopyField from '@/components/UI/CopyField.svelte'
  import { useIntegrationActivityQuery, usePrepareBrowserMutation } from '@/lib/data/queries/integrationActivity'

  const activity = useIntegrationActivityQuery()
  const prepare = usePrepareBrowserMutation()
  let error = $state('')
  async function setup() {
    error = ''
    try {
      await get(prepare).mutateAsync()
    }
    catch (cause) { error = String(cause) }
  }
</script>
<section class='space-y-6'>
  <div class='text-(body2 text-secondary) space-y-2'>
    <p>DMM/DLsiteで購入したゲームをLaunchergに表示するため、ChromeまたはEdgeに拡張機能を追加します。</p>
    <p>使うブラウザごとに、初回だけ必要な設定です。</p>
  </div>
  <section class='space-y-3'>
    <h3 class='text-body2 font-semibold'>1. 拡張機能のファイルを用意する</h3>
    <Button onclick={setup} disabled={$prepare.isPending} text={$prepare.isPending ? 'ファイルを用意しています…' : $prepare.data ? 'ファイルを用意し直す' : '拡張機能のファイルを用意'} variant={$prepare.data ? 'normal' : 'success'} />
    {#if $prepare.data}
      <p class='text-(body2 text-secondary)'>ファイルを用意しました。手順2で次のフォルダを選んでください。</p>
      <CopyField value={$prepare.data} label='拡張機能のフォルダの場所' />
    {/if}
  </section>
  {#if $prepare.data}
    <section class='space-y-3'>
      <h3 class='text-body2 font-semibold'>2. ブラウザに拡張機能を追加</h3>
      <p class='text-(body2 text-secondary)'>使うブラウザのアドレス欄に、次のアドレスを貼り付けて開きます。</p>
      {#each [{ name: 'Chrome', url: 'chrome://extensions' }, { name: 'Edge', url: 'edge://extensions' }] as browser}
        <div class='grid grid-cols-[4rem_minmax(0,1fr)] items-center gap-3'>
          <p class='text-body2 font-medium'>{browser.name}</p>
          <CopyField value={browser.url} label={`${browser.name}の拡張機能画面のアドレス`} />
        </div>
      {/each}
      <p class='text-(body2 text-secondary)'>「デベロッパーモード」（Edgeでは「開発者モード」）をオンにします。</p>
      <p class='text-(body2 text-secondary)'>「パッケージ化されていない拡張機能を読み込む」を押して、手順1のフォルダを選びます。</p>
      <p class='text-(body2 text-secondary)'>追加済みの場合は、拡張機能画面で「Launcherg DL Store Sync」の再読み込みボタンを押してください。</p>
    </section>
    <p role='status' class='text-(body2 text-secondary)'>{$activity.data?.connected ? '設定が完了しました。' : 'ブラウザとの接続を確認しています…'}</p>
  {/if}
  <p class='text-(body2 text-tertiary)'>設定済みの場合は、拡張機能を追加したブラウザを開いてください。</p>
  {#if error}<p role='alert' class='text-accent-error'>{error}</p>{/if}
</section>
