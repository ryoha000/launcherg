import type { InstallationJob } from '@/lib/command'
import { describe, expect, it } from 'vitest'
import { downloadPercent, groupInstallations, installationForWork, installationGroup, installationState } from '@/lib/installation'

function job(patch: Partial<InstallationJob> = {}): InstallationJob {
  return {
    id: 'job1',
    store: 'DLsite',
    storeId: 'RJ1',
    phase: 'downloading',
    completed: 0,
    expected: 2,
    receivedBytes: 10,
    totalBytes: 100,
    error: '',
    updatedAt: 1000,
    connected: true,
    retryRequested: false,
    ...patch,
  }
}

describe('インストール状況', () => {
  it.each([
    ['scanning', 'scanning', 'progress'],
    ['review', 'review', 'review'],
    ['paused', 'paused', 'review'],
    ['blocked', 'blocked', 'blocked'],
    [null, 'held', 'review'],
    [undefined, 'held', 'review'],
  ] as const)('保留理由が%sのとき、100%%受信しても完了とみなさない', (holdReason, state, group) => {
    const downloading = job({ phase: 'blocked', holdReason, receivedBytes: 100 })
    expect(installationState(downloading)).toBe(state)
    expect(installationGroup(state)).toBe(group)
    expect(downloadPercent(downloading)).toBeNull()
  })

  it('総容量が判明した場合だけパーセントを表示し、受信済みで完了イベントがなければ完了待ちにする', () => {
    expect(downloadPercent(job({ totalBytes: 0 }))).toBeNull()
    expect(downloadPercent(job({ totalBytes: 300 }))).toBe(3)
    expect(downloadPercent(job({ receivedBytes: 0 }))).toBe(0)
    const pending = job({ receivedBytes: 100 })
    expect(installationState(pending)).toBe('finishing')
    expect(downloadPercent(pending)).toBeNull()
    expect(installationState(job({ connected: false }))).toBe('disconnected')
  })

  it('ブラウザが閉じられたらスキャン中と再試行待ちを接続待ちにし、ブロックの理由は保持する', () => {
    const offline = job({ phase: 'blocked', connected: false })
    expect(installationState({ ...offline, holdReason: 'scanning' })).toBe('disconnected')
    expect(installationState({ ...offline, holdReason: 'blocked' })).toBe('blocked')
    expect(installationState({ ...offline, phase: 'failed' })).toBe('failed')
    expect(installationState({ ...offline, phase: 'failed', retryRequested: true })).toBe('disconnected')
  })

  it('失敗・要確認・ブロックを分け、再試行の受付後は進行中に戻す', () => {
    const jobs = [
      job({ phase: 'ready', id: 'ready' }),
      job({ phase: 'extracting', id: 'extracting' }),
      job({ phase: 'failed', id: 'failed' }),
      job({ phase: 'blocked', holdReason: 'review', id: 'check' }),
      job({ phase: 'blocked', holdReason: 'blocked', id: 'stop' }),
      job({ phase: 'failed', id: 'retry', retryRequested: true }),
    ]
    const groups = groupInstallations(jobs, {})
    expect(groups.attention.map(j => j.id)).toEqual(['failed', 'check', 'stop'])
    expect(groups.progress.map(j => j.id)).toEqual(['extracting', 'retry'])
    expect(groups.history.map(j => j.id)).toEqual(['ready'])
    expect(groups.counts).toEqual({ progress: 2, failed: 1, review: 1, blocked: 1 })
  })

  it('「あとで」は該当する失敗だけを履歴に移し、再度失敗した場合には表示する', () => {
    const failed = job({ phase: 'failed' })
    const deferred = { [failed.id]: failed.updatedAt }
    expect(groupInstallations([failed], deferred).history).toEqual([failed])
    expect(groupInstallations([job({ phase: 'failed', updatedAt: 2000 })], deferred).counts.failed).toBe(1)
    expect(groupInstallations([job({ phase: 'failed', retryRequested: true })], deferred).counts.progress).toBe(1)
    expect(groupInstallations([job({ phase: 'blocked', holdReason: 'review' })], deferred).counts.review).toBe(1)
  })

  it('同一作品の完了履歴や別ストアの同一IDが先頭でも進行中のジョブを表示する', () => {
    const work = { dlsite: { id: 1, storeId: 'RJ1', category: 'games' } }
    const current = job({ id: 'current' })
    const history = [job({ phase: 'ready' }), job({ store: 'DMM' })]
    expect(installationForWork(history, work)).toBeUndefined()
    expect(installationForWork([...history, current], work)).toBe(current)
  })
})
