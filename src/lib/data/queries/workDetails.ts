import type { WorkDetailsVm } from '@/lib/command'
import { createMutation, createQuery } from '@tanstack/svelte-query'
import { derived, get } from 'svelte/store'
import { commandGetWorkDetailsAll, commandGetWorkDetailsByWorkId, commandGetWorkOriginalImage, commandSetWorksHidden } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { showErrorToast, showInfoToast, showUndoToast } from '@/lib/toast'
import { sidebarWorks } from '@/store/sidebarWorks'
import { works } from '@/store/works'

interface VisibilityChange {
  workIds: string[]
  hidden: boolean
  undo?: boolean
}

export function useSetWorksHiddenMutation() {
  const mutation = createMutation<string[], Error, VisibilityChange>({
    mutationFn: ({ workIds, hidden }) => commandSetWorksHidden(workIds, hidden),
    networkMode: 'always',
    scope: { id: 'work-visibility' },
    onSuccess: (changed, { workIds, hidden, undo }) => {
      const ids = new Set(workIds)
      sidebarWorks.setHidden(ids, hidden)
      queryClient.setQueryData<WorkDetailsVm[]>(queryKeys.workDetails.all(), items =>
        items?.map(item => ids.has(item.id) ? { ...item, isHidden: hidden } : item))
      for (const id of ids) {
        queryClient.setQueryData<WorkDetailsVm | null>(queryKeys.workDetails.byId(id), item =>
          item ? { ...item, isHidden: hidden } : item)
      }
      if (undo) {
        showInfoToast('表示状態を元に戻しました')
      }
      else if (changed.length) {
        const message = hidden ? `${changed.length}本のゲームを非表示にしました` : `${changed.length}本のゲームの非表示を解除しました`
        showUndoToast(message, () => get(mutation).mutate({ workIds: changed, hidden: !hidden, undo: true }))
      }
    },
    onError: () => showErrorToast('ゲームの表示状態を変更できませんでした'),
  })
  return mutation
}

export function useWorkDetailsAllQuery() {
  return createQuery<WorkDetailsVm[]>({
    queryKey: queryKeys.workDetails.all(),
    queryFn: () => commandGetWorkDetailsAll(),
  })
}

export function useWorkDetailsByWorkIdQuery(workId: string) {
  return createQuery<WorkDetailsVm | null>({
    queryKey: queryKeys.workDetails.byId(workId),
    queryFn: () => commandGetWorkDetailsByWorkId(workId),
    networkMode: 'always',
  })
}

export function useWorkOriginalImageQuery(workId: string) {
  return createQuery<string | null>({
    queryKey: queryKeys.workDetails.originalImage(workId),
    queryFn: () => commandGetWorkOriginalImage(workId),
    networkMode: 'always',
    retry: false,
  })
}

export function useWorkInformationQuery(details: ReturnType<typeof useWorkDetailsByWorkIdQuery>) {
  return createQuery(derived(details, ({ data }) => {
    const id = data?.erogamescapeId ?? 0
    return {
      queryKey: queryKeys.workDetails.information(id),
      queryFn: async () => (await works.get(id)) ?? null,
      enabled: !!id,
      retry: false,
    }
  }))
}
