import type { Readable } from 'svelte/store'
import type { WorkPathInput } from '@/lib/command'
import type { AllGameCacheOne } from '@/lib/types'
import { createMutation, createQuery } from '@tanstack/svelte-query'
import { derived } from 'svelte/store'
import { commandCopyExtensionForDevelopment, commandGetGameCacheById, commandGetGameCandidates, commandGetGameCandidatesByName, commandGetIntegrationActivity, commandOpenUrl, commandRegisterWorkFromPath, commandRetryInstallation, commandScanStart, commandSetupNativeMessagingHost, commandUpdateWorkCatalog } from '@/lib/command'

import { refreshRegisteredWorks } from '@/lib/data/queries/libraryRefresh'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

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
export function useScanMutation() {
  return createMutation({
    mutationFn: ({ paths, useCache }: { paths: string[], useCache: boolean }) => commandScanStart(paths, useCache),
    networkMode: 'always',
    onSuccess: () => refreshRegisteredWorks(),
  })
}

export function useRegisterGameMutation() {
  return createMutation({ networkMode: 'always', mutationFn: async (input: { path: WorkPathInput, gameCache: AllGameCacheOne }) => {
    await commandRegisterWorkFromPath(input)
    await refreshRegisteredWorks()
  } })
}

export function useGameCandidatesQuery(path: Readable<string>) {
  return createQuery(derived(path, value => ({
    queryKey: queryKeys.gameCandidates.byPath(value),
    networkMode: 'always' as const,
    queryFn: () => commandGetGameCandidates(value),
    enabled: !!value,
  })))
}

export function useCatalogSearchQuery(term: Readable<string | number | null>) {
  return createQuery(derived(term, value => ({
    queryKey: queryKeys.gameCandidates.search(value),
    networkMode: 'always' as const,
    enabled: !!value,
    queryFn: async () => {
      if (typeof value === 'number') {
        const game = await commandGetGameCacheById(value)
        return game ? [game] : []
      }
      return value ? commandGetGameCandidatesByName(value) : []
    },
  })))
}

export function useUpdateWorkCatalogMutation() {
  return createMutation({ networkMode: 'always', mutationFn: async (input: { workId: string, gameCache: AllGameCacheOne }) => {
    await commandUpdateWorkCatalog(input.workId, input.gameCache)
    await refreshRegisteredWorks(input.workId)
  } })
}
