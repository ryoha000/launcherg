import type { InstallationJob, WorkDetailsVm } from '@/lib/command'

export const installationLabels = {
  downloading: 'ダウンロード中',
  finishing: 'ダウンロードの完了待ち',
  scanning: '安全性を確認中',
  review: 'ブラウザが確認を求めています',
  paused: 'ダウンロードが一時停止されています',
  blocked: 'ダウンロードがブロックされました',
  held: 'ブラウザでダウンロードが保留されています',
  disconnected: 'ブラウザとの接続待ち',
  extracting: 'ファイルを解凍中',
  failed: 'インストールに失敗しました',
  retrying: '再試行を受け付けました',
  ready: 'インストール完了',
}
export type InstallationState = keyof typeof installationLabels

export function installationState(job: InstallationJob): InstallationState {
  switch (job.phase) {
    case 'blocked': {
      if (!job.connected && job.holdReason === 'scanning')
        return 'disconnected'
      // 旧版の拡張から届いた保留は、安全上のブロックと断定しない。
      return job.holdReason ?? 'held'
    }
    case 'downloading':
      if (!job.connected)
        return 'disconnected'
      if (job.totalBytes > 0 && job.receivedBytes >= job.totalBytes && job.completed < job.expected)
        return 'finishing'
      return 'downloading'
    case 'extracting': return 'extracting'
    case 'failed':
      if (job.retryRequested && !job.connected)
        return 'disconnected'
      return job.retryRequested ? 'retrying' : 'failed'
    case 'ready': return 'ready'
    default: {
      const _exhaustive: never = job.phase
      return _exhaustive
    }
  }
}

export function downloadPercent(job: InstallationJob) {
  if (installationState(job) !== 'downloading' || job.totalBytes <= 0)
    return null
  return Math.max(0, Math.min(100, Math.floor(job.receivedBytes / job.totalBytes * 100)))
}

export function installationForWork(jobs: InstallationJob[], work: Pick<WorkDetailsVm, 'dmm' | 'dlsite'>) {
  // 同じ作品の古い完了履歴が進行中の再インストールより先に並ぶことがある。
  return jobs.find(job => job.phase !== 'ready' && job.storeId === (job.store === 'DMM' ? work.dmm?.storeId : work.dlsite?.storeId))
}

export function installationGroup(state: InstallationState) {
  switch (state) {
    case 'review':
    case 'paused':
    case 'held':
    case 'disconnected': return 'review'
    case 'blocked': return 'blocked'
    case 'failed': return 'failed'
    case 'ready': return 'history'
    case 'downloading':
    case 'finishing':
    case 'retrying':
    case 'scanning':
    case 'extracting': return 'progress'
    default: {
      const _exhaustive: never = state
      return _exhaustive
    }
  }
}

export function groupInstallations(jobs: InstallationJob[], deferred: Record<string, number>) {
  const counts = { review: 0, blocked: 0, failed: 0, progress: 0 }
  const attention: InstallationJob[] = []
  const progress: InstallationJob[] = []
  const history: InstallationJob[] = []
  for (const job of jobs) {
    const group = installationGroup(installationState(job))
    if (group === 'history' || ((group === 'failed' || group === 'blocked') && deferred[job.id] === job.updatedAt)) {
      history.push(job)
      continue
    }
    counts[group]++
    const list = group === 'progress' ? progress : attention
    list.push(job)
  }
  return { attention, progress, history, counts }
}
