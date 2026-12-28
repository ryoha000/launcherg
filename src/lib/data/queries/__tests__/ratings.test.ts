import { get } from 'svelte/store'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { ratingError, ratingProfile, startRatingSync, syncRatings, unlinkRatings } from '@/lib/data/queries/ratings'
import { scrapeRatings } from '@/lib/scrape/scrapeRatings'

vi.mock('@/lib/scrape/scrapeRatings', () => ({ scrapeRatings: vi.fn() }))

const profile = { username: '利用者', updated: Date.now(), ratings: [], writers: [], writersIncomplete: false }

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.resetAllMocks()
  ratingProfile.set(null)
  ratingError.set('')
})

describe('批評空間との連携', () => {
  it('同期失敗時は前回の評価を保持し、解除時は保存したデータも削除する', async () => {
    const storage = { setItem: vi.fn(), removeItem: vi.fn() }
    vi.stubGlobal('localStorage', storage)
    vi.mocked(scrapeRatings).mockResolvedValueOnce(profile).mockRejectedValueOnce(new Error('通信失敗'))

    await syncRatings(' 利用者 ')
    await syncRatings('別の利用者')

    expect(scrapeRatings).toHaveBeenCalledWith('利用者')
    expect(get(ratingError)).toBe('通信失敗')
    expect(get(ratingProfile)).toEqual(profile)
    expect(storage.setItem).toHaveBeenCalledTimes(1)
    unlinkRatings()
    expect(storage.removeItem).toHaveBeenCalledWith(storage.setItem.mock.calls[0][0])
    expect(get(ratingProfile)).toBeNull()
  })

  it('最終同期から1日経過した時だけ自動で再取得する', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(profile.updated)
    vi.stubGlobal('localStorage', { setItem: vi.fn(), getItem: () => null })
    ratingProfile.set(profile)
    vi.mocked(scrapeRatings).mockResolvedValue(profile)
    const stop = startRatingSync()
    await vi.advanceTimersByTimeAsync(23 * 3600000)
    expect(scrapeRatings).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(3600000)
    expect(scrapeRatings).toHaveBeenCalledOnce()
    stop()
  })

  it('自動同期の失敗後は再起動しても24時間空け、手動同期はその間も受け付ける', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(profile.updated + 86400000)
    const data = new Map<string, string>()
    vi.stubGlobal('localStorage', {
      setItem: (key: string, value: string) => data.set(key, value),
      getItem: (key: string) => data.get(key) ?? null,
    })
    ratingProfile.set(profile)
    vi.mocked(scrapeRatings).mockRejectedValue(new Error('通信失敗'))
    const stop = startRatingSync()
    await vi.advanceTimersByTimeAsync(3600000)
    stop()
    const restart = startRatingSync()
    await vi.advanceTimersByTimeAsync(22 * 3600000)
    expect(scrapeRatings).toHaveBeenCalledOnce()
    await syncRatings(profile.username)
    expect(scrapeRatings).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(3600000)
    expect(scrapeRatings).toHaveBeenCalledTimes(3)
    expect(get(ratingProfile)).toEqual(profile)
    restart()
  })
})
