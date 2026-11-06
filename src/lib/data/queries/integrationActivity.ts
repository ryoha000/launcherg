import type { Readable } from 'svelte/store'
import type { WorkPathInput } from '@/lib/command'
import type { AllGameCacheOne } from '@/lib/types'
import { createMutation, createQuery } from '@tanstack/svelte-query'
import { derived } from 'svelte/store'
import { commandCopyExtensionForDevelopment, commandGetGameCandidates, commandGetIntegrationActivity, commandOpenUrl, commandRegisterLocalWork, commandRegisterWorkFromPath, commandRetryInstallation, commandSetupNativeMessagingHost, commandUpdateWorkCatalog } from '@/lib/command'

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

export function useGameCandidatesQuery(path: Readable<string>) {
  return createQuery(derived(path, value => ({
    queryKey: queryKeys.gameCandidates.byPath(value),
    queryFn: () => commandGetGameCandidates(value),
    enabled: !!value,
  })))
}

export function useRegisterLocalGameMutation() {
  return createMutation({ mutationFn: commandRegisterLocalWork, onSuccess: async () => {
    await sidebarWorks.refetch()
    await queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.all() })
  } })
}

export function useUpdateWorkCatalogMutation() {
  return createMutation({ mutationFn: async (input: { workId: string, gameCache: AllGameCacheOne }) => {
    await commandUpdateWorkCatalog(input.workId, input.gameCache)
    await registerErogamescapeInformations()
  }, onSuccess: async () => {
    await sidebarWorks.refetch()
    await queryClient.invalidateQueries({ queryKey: queryKeys.workDetails.all() })
  } })
}
