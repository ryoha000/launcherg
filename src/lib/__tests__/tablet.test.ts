import type { TabletStatus } from '../command'
import { describe, expect, it } from 'vitest'
import { bytes, installation, orderLabel, remaining, saveLabel, tabletJobs, unlinkedTitles } from '../tablet'

const work = { id: 'a', links: [7, 9], bytes: 123, available: true }
const job = { id: 'a', state: 'receiving', received: 50, total: 300, speed: 10, message: '転送中' }
const status: TabletStatus = {
  ok: true,
  paired: true,
  online: true,
  items: [work, { ...work, id: 'b', links: [10] }],
  titles: { a: '作品 A', b: '作品 B' },
  orders: [{ id: 'a', action: 'pause' }, { id: 'b', action: 'download' }],
  report: { route: 'usb', free: 1e10, installed: [], downloads: [job] },
}

describe('タブレット連携', () => {
  it('登録済みの ID だけを一覧から除き同名の端末内作品を保つ', () => {
    const onDevice = [{ id: 'a', workId: 'w', title: 'A', syncGameId: 'linked', played: 1 }]
    const localOnly = [{ title: 'A', syncGameId: 'linked' }, { title: 'A' }, { title: 'B', syncGameId: 'local' }]
    expect(unlinkedTitles({ ...status, onDevice, report: { ...status.report!, localOnly } })).toEqual(localOnly.slice(1))
    expect(unlinkedTitles(undefined)).toEqual([])
  })

  it('同じ作品の版を混ぜず通常の起動先を選ぶ', () => {
    expect(installation(status, 9)?.id).toBe('a')
    expect(installation(status, 10)?.id).toBe('b')
    expect(installation(status, 99)).toBeUndefined()
    expect(installation({ ...status, items: [work] }, 99)).toBeUndefined()
  })

  it('受付待ちの指示とタブレットの進捗を同じ行にまとめる', () => {
    const rows = tabletJobs(status)
    expect(rows.map(row => row.id)).toEqual(['a', 'b'])
    expect(rows[0]).toMatchObject({ title: '作品 A', job, order: 'pause' })
    expect(orderLabel('pause')).toBe('一時停止待ち')
    expect(rows[1].job).toBeUndefined()
  })

  it('ダウンロード中だけ残り時間を表示する', () => {
    expect(remaining(job)).toBe('残り約25秒')
    expect(remaining({ ...job, total: 72040 })).toBe('残り約2時間')
    expect(remaining({ ...job, total: 72060 })).toBe('残り約2時間1分')
    expect(remaining({ ...job, speed: 0 })).toBe('')
    expect(remaining({ ...job, received: 300 })).toBe('')
    expect(remaining({ ...job, state: 'paused' })).toBe('')
    expect(bytes(1_000_000_000)).toBe('1.0 GB')
    expect(bytes(138_470_813)).toBe('138.5 MB')
    expect(bytes(0)).toBe('0 B')
  })

  it('パソコンの最終同期よりも端末での未送信や競合を優先する', () => {
    const item = { syncGameId: 'id', save: { state: 'current', synced: '2026-12-01T01:20:00Z' } }
    const pc = { ...status, drive: true, report: { ...status.report!, autoSync: true } }
    expect(saveLabel(pc, item).text).toContain('同期済み')
    expect(saveLabel({ ...pc, report: { ...pc.report, pending: ['id'] } }, item).text).toContain('送信待ち')
    expect(saveLabel({ ...pc, report: { ...pc.report, conflicts: ['id'] } }, item).text).toContain('競合')
    expect(saveLabel({ ...pc, report: { ...pc.report, autoSync: false } }, item).warning).toBe(true)
  })

  it('端末の世代が異なるときは同期済みと表示しない', () => {
    const item = { syncGameId: 'id', save: { state: 'current', synced: '2026-12-01T01:20:00Z', revision: 'a' } }
    const pc = { ...status, drive: true, report: { ...status.report!, revisions: { id: 'b' } } }
    expect(saveLabel(pc, item).text).toContain('照合待ち')
    pc.report.revisions.id = 'a'
    expect(saveLabel(pc, item).text).toContain('同期済み')
  })
})
