import type { HostLogPage } from '@/lib/command'
import { commandGetNativeHostLogMessage, commandGetNativeHostLogs } from '@/lib/command'
import { queryClient } from '@/lib/data/queryClient'
import { queryKeys } from '@/lib/data/queryKeys'

export function fetchHostLogPage(page: HostLogPage) {
  return queryClient.fetchQuery({
    queryKey: queryKeys.hostLogs.page(page.limit, page.offset, page.level, page.typ),
    queryFn: () => commandGetNativeHostLogs(page),
    networkMode: 'always',
    staleTime: 0,
    gcTime: 0,
  })
}

export function fetchHostLogMessage(id: number) {
  // 開いている間は表示側だけに保持し、閉じた巨大な本文をキャッシュに残さない。
  return queryClient.fetchQuery({
    queryKey: queryKeys.hostLogs.message(id),
    queryFn: () => commandGetNativeHostLogMessage(id),
    networkMode: 'always',
    gcTime: 0,
  })
}
