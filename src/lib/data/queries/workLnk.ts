import type { Readable } from 'svelte/store'
import type { WorkDetailsVm } from '@/lib/command'
import { createMutation, createQueries, createQuery } from '@tanstack/svelte-query'
import { derived } from 'svelte/store'
import { commandLaunchWork, commandListWorkLnks } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'
import { showErrorToast } from '@/lib/toast'
import { createLocalStorageWritable } from '@/lib/utils'
import { startProcessMap } from '@/store/startProcessMap'
import { resolveLaunchHold } from '@/store/tablet'
import { workList } from './workList'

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

export function usePlayableWorkIds(ids: Readable<string[]>) {
  return createQueries({
    queries: derived(ids, values => values.map(id => ({
      ...workLnkOptions(id),
      select: (links: [number, string][]) => links.length ? id : null,
    }))),
    combine: results => results.map(result => result.data),
  })
}

interface LaunchInput { workId: string, runAs: 'admin' | 'user' | 'default' }

export function useLaunchWorkMutation() {
  const [adminSettings, getAdminSettings] = createLocalStorageWritable<Record<string, boolean>>('play-admin-cache', {})
  return createMutation({
    networkMode: 'always',
    async mutationFn({ workId, runAs }: LaunchInput) {
      if (runAs !== 'default')
        adminSettings.update(settings => ({ ...settings, [workId]: runAs === 'admin' }))

      const [link] = await fetchWorkLnks(workId)
      if (!link)
        throw new Error('起動可能なショートカットが登録されていません')

      let offline = false
      for (;;) {
        const { pid, hold } = await commandLaunchWork(getAdminSettings()[workId] ?? false, link[0], offline)
        if (!hold) {
          if (!pid)
            throw new Error('ゲームを起動できませんでした')
          return pid
        }
        const choice = await resolveLaunchHold(hold)
        if (choice === 'cancel')
          return null
        offline = choice === 'offline'
      }
    },
    onSuccess(pid, { workId }) {
      if (!pid)
        return
      void queryClient.invalidateQueries({ queryKey: queryKeys.playRecords.all() })
      startProcessMap.update(processes => ({ ...processes, [workId]: pid }))
      const now = new Date()
      const lastPlayAt = new Date(now.getTime() - now.getTimezoneOffset() * 60000).toISOString().slice(0, 19).replace('T', ' ')
      workList.update(items => items.map(item => item.id === workId ? { ...item, lastPlayAt } : item))
      queryClient.setQueryData<WorkDetailsVm | null>(queryKeys.workDetails.byId(workId), item =>
        item ? { ...item, lastPlayAt } : item)
    },
    onError: error => showErrorToast(error instanceof Error ? error.message : String(error)),
  })
}
