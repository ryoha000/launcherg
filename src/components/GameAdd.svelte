<script lang='ts'>
  import type { GameStore } from '@/lib/command'
  import type { AllGameCacheOne } from '@/lib/types'
  import { get } from 'svelte/store'
  import ExtensionSetup from '@/components/ExtensionSetup.svelte'
  import ImportAutomatically from '@/components/Sidebar/ImportAutomatically.svelte'
  import ImportManually from '@/components/Sidebar/ImportManually.svelte'
  import Button from '@/components/UI/Button.svelte'
  import Modal from '@/components/UI/Modal.svelte'
  import { useIntegrationActivityQuery, useOpenUrlMutation, useRegisterGameMutation, useRegisterLocalGameMutation } from '@/lib/data/queries/integrationActivity'
  import { gameAdd, purchaseLibraryUrl } from '@/store/gameAdd'

  const activity = useIntegrationActivityQuery()
  const openUrl = useOpenUrlMutation()
  const register = useRegisterGameMutation()
  const registerLocal = useRegisterLocalGameMutation()
  let folder = $state(false)
  let manual = $state(false)
  let setup = $state(false)
  let error = $state('')
  const showSetup = $derived(!!$gameAdd && ($gameAdd.setup || (setup && !$activity.data?.connected)))
  $effect(() => {
    if (!$gameAdd) {
      setup = false
      error = ''
    }
  })
  async function openStore(store: GameStore) {
    error = ''
    try {
      await get(openUrl).mutateAsync(purchaseLibraryUrl(store))
      gameAdd.set(null)
    }
    catch (cause) { error = String(cause) }
  }
  async function importManually(exePath: string | null, lnkPath: string | null, gameCache: AllGameCacheOne) {
    error = ''
    try {
      await get(register).mutateAsync({ path: exePath ? { type: 'exe', exePath } : { type: 'lnk', lnkPath: lnkPath! }, gameCache })
      manual = false
    }
    catch (cause) { error = String(cause) }
  }
  function goBack() {
    setup = false
    error = ''
    gameAdd.set({})
  }
  async function importWithoutCatalog(path: string) {
    error = ''
    try {
      await get(registerLocal).mutateAsync(path.toLowerCase().endsWith('.exe') ? { type: 'exe', exePath: path } : { type: 'lnk', lnkPath: path })
      manual = false
    }
    catch (cause) { error = String(cause) }
  }
</script>

<Modal isOpen={$gameAdd !== null} title={showSetup ? 'ブラウザの設定' : 'ゲームを追加'} withFooter={false} onback={showSetup ? goBack : undefined} onclose={() => gameAdd.set(null)} maxWidth='max-w-160'>
  <div class='space-y-5'>
    {#if showSetup}
      <ExtensionSetup />
    {:else}
      <section class='space-y-3'>
        <h3 class='text-(body2 text-primary) font-semibold'>インストール済みのゲーム</h3>
        <div class='flex flex-wrap gap-2'>
          <Button text='フォルダからまとめて追加' leftIcon='i-material-symbols-folder-outline-rounded' onclick={() => {
            gameAdd.set(null)
            folder = true
          }} />
          <Button text='起動ファイルを選んで追加' leftIcon='i-material-symbols-draft-outline-rounded' onclick={() => {
            gameAdd.set(null)
            manual = true
          }} />
        </div>
      </section>
      <section class='border-t border-border-primary pt-5 space-y-3'>
        <h3 class='text-(body2 text-primary) font-semibold'>DMM/DLsiteで購入したゲーム</h3>
        <p class='text-(body2 text-secondary)'>ストアをブラウザで開くと、購入したゲームをLaunchergに追加できます。</p>
        {#if !$activity.data?.connected}
          <div class='border border-border-primary rounded bg-bg-secondary p-3 space-y-3'>
            <div class='flex items-center gap-2 text-(body2 text-secondary)'>
              <span class='i-material-symbols-extension-outline-rounded h-4 w-4 shrink-0'></span>
              <span class='font-medium'>ブラウザの設定</span>
            </div>
            {#if $activity.isError}
              <p role='alert' class='text-(body2 accent-error)'>ブラウザとの接続を確認できませんでした。</p>
              <Button text='もう一度確認' onclick={() => get(activity).refetch()} />
            {:else if !$activity.data}
              <p role='status' class='text-(body2 text-secondary)'>ブラウザとの接続を確認しています…</p>
            {:else}
              <p class='text-(body2 text-secondary)'>ゲームを追加するには、ブラウザにLaunchergの拡張機能が必要です。設定済みの場合は、そのブラウザを開いてください。</p>
              <Button text='ブラウザの設定手順を開く' leftIcon='i-material-symbols-extension-outline-rounded' onclick={() => setup = true} />
            {/if}
          </div>
        {/if}
        <div class='grid grid-cols-2 gap-3'>
          {#each ['DMM', 'DLsite'] as store}
            <Button text={`${store}を開く`} rightIcon='i-material-symbols-open-in-new-rounded' disabled={!$activity.data?.connected || $openUrl.isPending} appendClass='justify-center disabled:opacity-50' onclick={() => openStore(store as GameStore)} />
          {/each}
        </div>
      </section>
    {/if}
    {#if error}<p role='alert' class='text-accent-error'>{error}</p>{/if}
  </div>
</Modal>
<ImportAutomatically bind:isOpen={folder} />
<ImportManually bind:isOpen={manual} allowWithoutCatalog onconfirmWithoutCatalog={importWithoutCatalog} onconfirm={importManually} oncancel={() => manual = false} errorMessage={error} busy={$register.isPending || $registerLocal.isPending} />
