import type { Readable } from 'svelte/store'
import { createQuery } from '@tanstack/svelte-query'
import { derived } from 'svelte/store'
import { commandGetImageSaveQueue } from '@/lib/command'
import { queryKeys } from '@/lib/data/queryKeys'

export function useImageQueueQuery(showFinished: Readable<boolean>) {
  return createQuery(derived(showFinished, finished => ({
    queryKey: finished ? queryKeys.imageQueue.finished() : queryKeys.imageQueue.unfinished(),
    queryFn: () => commandGetImageSaveQueue({ limit: 500, status: finished ? 'finished' : 'unfinished' }),
    networkMode: 'always' as const,
  })))
}
