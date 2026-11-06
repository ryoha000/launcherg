import type { WorkPathInput } from '@/lib/command'
import type { AllGameCacheOne } from '@/lib/types'
import { createMutation, createQuery } from '@tanstack/svelte-query'
import { commandCopyExtensionForDevelopment, commandGetIntegrationActivity, commandOpenUrl, commandRegisterWorkFromPath, commandRetryInstallation, commandSetupNativeMessagingHost } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { registerErogamescapeInformations } from '@/lib/registerErogamescapeInformations'
import { sidebarWorks } from '@/store/sidebarWorks'

export function useIntegrationActivityQuery(poll = false) {
  return createQuery({ queryKey: queryKeys.integrationActivity.all(), queryFn: commandGetIntegrationActivity, refetchInterval: poll ? 3000 : false, staleTime: 1000 })
}
export function useRetryInstallationMutation() {
  return createMutation({ mutationFn: commandRetryInstallation, onSuccess: () => queryClient.invalidateQueries({ queryKey: queryKeys.integrationActivity.all() }) })
}
export function usePrepareBrowserMutation() {
  return createMutation({ mutationFn: async () => {
    const path = await commandCopyExtensionForDevelopment()
    await commandSetupNativeMessagingHost()
    return path
  } })
}
export function useOpenUrlMutation() {
  return createMutation({ mutationFn: commandOpenUrl })
}
export function useRegisterGameMutation() {
  return createMutation({ mutationFn: async (input: { path: WorkPathInput, gameCache: AllGameCacheOne }) => {
    await commandRegisterWorkFromPath(input)
    await registerErogamescapeInformations()
    await sidebarWorks.refetch()
  } })
}
