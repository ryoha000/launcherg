import { get } from 'svelte/store'
import { useScanMutation } from '@/lib/data/queries/integrationActivity'
import { showErrorToast, showInfoToast } from '@/lib/toast'

export function useAutoImport() {
  const scan = useScanMutation()
  let isLoading = $state(false)
  let useCache = $state(true)

  const executeImport = async (paths: string[], startListening: () => Promise<void>) => {
    isLoading = true
    try {
      await startListening()
      const res = await get(scan).mutateAsync({ paths, useCache })

      const text = res.length
        ? res.length === 1 ? `「${res[0]}」を追加しました` : `${res.length}本のゲームを追加しました`
        : '新しく追加されたゲームはありません'

      showInfoToast(text)
      return true
    }
    catch (error) {
      showErrorToast(`ゲームを追加できませんでした。${String(error)}`)
      return false
    }
    finally {
      isLoading = false
    }
  }

  return {
    isLoading: () => isLoading,
    useCache: () => useCache,
    setUseCache: (value: boolean) => { useCache = value },
    executeImport,
  }
}
