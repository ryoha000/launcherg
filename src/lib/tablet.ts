import type { TabletDownload, TabletInstall, TabletOrder, TabletStatus } from '@/lib/command'

export function bytes(value: number) {
  if (value >= 1e9)
    return `${(value / 1e9).toFixed(1)} GB`
  if (value >= 1e6)
    return `${(value / 1e6).toFixed(1)} MB`
  return value > 0 ? `${Math.max(1, Math.floor(value / 1e3))} KB` : '0 B'
}

export function syncedAt(value?: string | number) {
  if (!value)
    return ''
  const date = new Date(value)
  return Number.isFinite(date.getTime())
    ? date.toLocaleString('ja-JP', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
    : ''
}

export function remaining(job: TabletDownload) {
  if (!job.speed || job.state !== 'receiving' || job.received >= job.total)
    return ''
  const seconds = Math.ceil((job.total - job.received) / job.speed)
  if (seconds < 60)
    return `残り約${seconds}秒`
  const minutes = Math.ceil(seconds / 60)
  if (minutes < 60)
    return `残り約${minutes}分`
  const extra = minutes % 60
  return `残り約${Math.floor(minutes / 60)}時間${extra ? `${extra}分` : ''}`
}

export function orderLabel(action: TabletOrder) {
  switch (action) {
    case 'download': return '転送予約済み'
    case 'cancel': return 'キャンセル待ち'
    case 'resume': return '再開待ち'
    case 'pause': return '一時停止待ち'
    default: {
      const _exhaustive: never = action
      return _exhaustive
    }
  }
}

export const routes: Record<string, string> = { usb: 'USB 接続', lan: 'Wi-Fi 直送', p2p: '直接接続', relay: '中継接続' }

export function unlinkedTitles(status: TabletStatus | undefined) {
  const matched = new Set(status?.onDevice?.map(item => item.syncGameId))
  return (status?.report?.localOnly ?? []).filter(item => !item.syncGameId || !matched.has(item.syncGameId))
}

export function saveLabel(status: TabletStatus | undefined, item: Pick<TabletInstall, 'syncGameId' | 'save'>) {
  const id = item.syncGameId
  const save = item.save
  const report = status?.report
  if (save?.state === 'conflict' || (id && report?.conflicts?.includes(id)))
    return { warning: true, text: 'セーブの競合あり' }
  if (id && report?.pending?.includes(id))
    return { warning: true, text: 'タブレットからの送信待ち' }
  if (save?.state === 'playing' || save?.state === 'tablet' || save?.state === 'sending' || save?.state === 'checking')
    return { warning: false, text: save.message ?? '同期中' }
  if (!status?.drive || report?.autoSync === false)
    return { warning: true, text: '自動同期がオフです' }
  if (save?.state === 'waiting')
    return { warning: true, text: save.message || '同期を保留中' }
  if (id && report?.revisions && (save?.revision || report.revisions[id]) && report.revisions[id] !== save?.revision)
    return { warning: true, text: 'セーブの照合待ち' }
  if (save?.synced)
    return { warning: false, text: `同期済み ${syncedAt(save.synced)}` }
  return { warning: false, text: '同期履歴なし' }
}

export function installation(status: TabletStatus | undefined, linkId?: number): TabletInstall | undefined {
  if (!status)
    return
  if (linkId != null) {
    const exact = status.items.find(item => item.links.includes(linkId))
    if (exact)
      return exact
    if (status.items.some(item => item.links.length))
      return
  }
  return status.items.length === 1 ? status.items[0] : undefined
}

export function tabletJobs(status: TabletStatus | undefined) {
  if (!status)
    return []
  const jobs = status.report?.downloads ?? []
  const ids = [...new Set([...jobs.map(job => job.id), ...status.orders.map(order => order.id)])]
  return ids.map(id => ({
    id,
    title: status.titles[id] ?? 'ゲーム',
    order: status.orders.find(item => item.id === id)?.action,
    job: jobs.find(item => item.id === id),
  }))
}
