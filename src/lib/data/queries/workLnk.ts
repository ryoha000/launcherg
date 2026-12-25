import { createQuery } from '@tanstack/svelte-query'
import { commandListWorkLnks } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

function workLnkOptions(workId: string) {
  return {
    queryKey: queryKeys.workLnk.byId(workId),
    queryFn: () => commandListWorkLnks(workId),
    networkMode: 'always' as const,
  }
}

export function useWorkLnkQuery(workId: string) {
  return createQuery(workLnkOptions(workId))
}

export function fetchWorkLnks(workId: string, retry = false) {
  const options = workLnkOptions(workId)
  return queryClient.fetchQuery(retry ? { ...options, staleTime: 0 } : options)
}
