<script lang='ts'>
  import type { WorkPathInput } from '@/lib/command'
  import type { AllGameCacheOne } from '@/lib/types'
  import { onDestroy, onMount } from 'svelte'
  import { get } from 'svelte/store'
  import { useFileDrop } from '@/components/Home/fileDrop.svelte'
  import ImportManually from '@/components/Sidebar/ImportManually.svelte'
  import { useRegisterGameMutation, useRegisterLocalGameMutation } from '@/lib/data/queries/integrationActivity'
  import { showInfoToast } from '@/lib/toast'

  const { targetFileAccessor, popToTargetFile, startListening, stopListening } = useFileDrop()

  onMount(startListening)
  onDestroy(stopListening)

  let isOpenImportFileDrop = $derived(targetFileAccessor() !== undefined)

  const register = useRegisterGameMutation()
  const registerLocal = useRegisterLocalGameMutation()
  let error = $state('')
  const next = () => {
    popToTargetFile()
  }
  const importManually = async (
    exePath: string | null,
    lnkPath: string | null,
    gameCache: AllGameCacheOne,
  ) => {
    let path: WorkPathInput
    if (exePath) {
      path = { type: 'exe', exePath }
    }
    else {
      path = { type: 'lnk', lnkPath: lnkPath as string }
    }
    error = ''
    try {
      await get(register).mutateAsync({ path, gameCache })
      showInfoToast(`${gameCache.gamename}を登録しました。`)
      isOpenImportFileDrop = false
      setTimeout(next, 0)
    }
    catch (cause) { error = String(cause) }
  }
  const importWithoutCatalog = async (path: string) => {
    error = ''
    try {
      await get(registerLocal).mutateAsync(path.toLowerCase().endsWith('.exe') ? { type: 'exe', exePath: path } : { type: 'lnk', lnkPath: path })
      isOpenImportFileDrop = false
      setTimeout(next, 0)
    }
    catch (cause) { error = String(cause) }
  }
  const skipImport = () => {
    isOpenImportFileDrop = false
    setTimeout(next, 0)
  }
</script>

<ImportManually
  bind:isOpen={isOpenImportFileDrop}
  path={targetFileAccessor()}
  cancelText='Skip'
  allowWithoutCatalog
  onconfirmWithoutCatalog={importWithoutCatalog}
  busy={$register.isPending || $registerLocal.isPending}
  errorMessage={error}
  onconfirm={importManually}
  oncancel={skipImport}
/>
