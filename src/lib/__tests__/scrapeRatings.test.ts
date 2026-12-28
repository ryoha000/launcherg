import { afterEach, describe, expect, it, vi } from 'vitest'
import { scrapeRatings } from '@/lib/scrape/scrapeRatings'
import { scrapeSql } from '@/lib/scrape/scrapeSql'

vi.mock('@/lib/scrape/scrapeSql', () => ({ scrapeSql: vi.fn() }))
const request = vi.mocked(scrapeSql)
const row = ['12', 'タイトル', '', 'ブランド', '0', '2026-01-02', '一言', '', '1']

afterEach(() => {
  vi.useRealTimers()
  request.mockReset()
})

describe('批評空間の評価同期', () => {
  it('ユーザー名を引用し、0点と中央値なしを取り込む', async () => {
    request.mockResolvedValueOnce([row])
    const profile = await scrapeRatings('a\'b')
    expect(request.mock.calls[0][0]).toContain('u.uid=\'a\'\'b\'')
    expect(profile.ratings[0]).toMatchObject({ score: 0, median: null, comment: '一言' })
  })

  it('公開評価がない場合や欠損した応答は保存対象にしない', async () => {
    request.mockResolvedValueOnce([]).mockResolvedValueOnce([[...row.slice(0, 8), '2']])
    await expect(scrapeRatings('ユーザー')).rejects.toThrow('見つかりません')
    await expect(scrapeRatings('ユーザー')).rejects.toThrow('すべて取得')
  })

  it('シナリオ担当作品だけ取得できなくても点数を残す', async () => {
    vi.useFakeTimers()
    request.mockResolvedValueOnce([[...row.slice(0, 4), '85', ...row.slice(5, 7), '10', '1']]).mockRejectedValueOnce(new Error('通信失敗'))
    const promise = scrapeRatings('ユーザー')
    await vi.runAllTimersAsync()
    expect(await promise).toMatchObject({ writersIncomplete: true, ratings: [{ id: 12 }] })
  })

  it('500件を超えると次のページから続きを取得する', async () => {
    vi.useFakeTimers()
    const rows = Array.from({ length: 501 }, (_, i) => [String(i + 1), ...row.slice(1, 8), '501'])
    request.mockResolvedValueOnce(rows.slice(0, 500)).mockResolvedValueOnce(rows.slice(500))
    const promise = scrapeRatings('ユーザー')
    await vi.runAllTimersAsync()
    expect((await promise).ratings).toHaveLength(501)
    expect(request.mock.calls[1][0]).toContain('OFFSET 500')
  })
})
