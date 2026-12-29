import type { TabletAction } from '@/lib/command'
import { createMutation, createQuery } from '@tanstack/svelte-query'
import { get } from 'svelte/store'
import { commandTabletAction, commandTabletStatus } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { showErrorToast } from '@/lib/toast'
import { showTablet } from '@/store/tablet'
import { workList } from './workList'

export function useTabletStatus(work?: string) {
  return createQuery({
    queryKey: queryKeys.tablet.status(work),
    queryFn: () => commandTabletStatus(work),
    networkMode: 'always',
    staleTime: 800,
    retry: false,
    refetchInterval: (query) => {
      const state = query.state.data
      if (get(showTablet) || state?.orders?.length || state?.report?.downloads?.length)
        return 1300
      return state?.paired ? 5000 : 20000
    },
  })
}

export function useTabletAction() {
  return createMutation({
    mutationFn: (action: TabletAction) => commandTabletAction(action),
    networkMode: 'always',
    onSuccess: () => queryClient.invalidateQueries({ queryKey: queryKeys.tablet.all() }),
    onError: error => showErrorToast(error instanceof Error ? error.message : String(error)),
  })
}

// A change can arrive while Launcherg is open, through the agent's SQLite connection.
export function refreshTabletEdits() {
  void workList.refetch()
  void queryClient.invalidateQueries({ queryKey: queryKeys.playRecords.all() })
  void queryClient.invalidateQueries({
    queryKey: queryKeys.workDetails.all(),
    predicate: query => query.queryKey.length === 2,
  })
}
