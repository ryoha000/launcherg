import { commandScanStart } from '@/lib/command'
import { registerErogamescapeInformations } from '@/lib/registerErogamescapeInformations'
import { showErrorToast, showInfoToast } from '@/lib/toast'
import { sidebarWorks } from '@/store/sidebarWorks'

export function useAutoImport() {
  let isLoading = $state(false)
  let useCache = $state(true)

  const executeImport = async (paths: string[]) => {
    isLoading = true
    try {
      const res = await commandScanStart(paths, useCache)
      await registerErogamescapeInformations()
      await sidebarWorks.refetch()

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
