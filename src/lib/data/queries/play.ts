import { createMutation, createQuery } from '@tanstack/svelte-query'
import { derived } from 'svelte/store'
import { commandGetPlayRecording, commandGetPlayRecords, commandSetPlayRecording } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

export function useRecording() {
  return createQuery({
    queryKey: queryKeys.playRecording.all(),
    queryFn: commandGetPlayRecording,
    networkMode: 'always',
  })
}

export function useSaveRecording() {
  return createMutation({
    mutationFn: commandSetPlayRecording,
    networkMode: 'always',
    onSuccess(enabled) {
      queryClient.setQueryData(queryKeys.playRecording.all(), enabled)
      setTimeout(() => void queryClient.invalidateQueries({ queryKey: queryKeys.playRecords.all() }), 1000)
    },
  })
}

export function usePlayRecords(workId?: string) {
  return createQuery(derived(useRecording(), recording => ({
    queryKey: workId ? queryKeys.playRecords.byId(workId) : queryKeys.playRecords.all(),
    queryFn: () => commandGetPlayRecords(workId),
    networkMode: 'always' as const,
    staleTime: 0,
    refetchInterval: recording.data ? 15000 : false as const,
  })))
}
