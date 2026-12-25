import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { waitForZipDownloadUrl } from './download'

vi.mock('@launcherg/shared', () => ({ logger: () => ({}) }))

const href = '/api/v3/download?workno=RJ1'
const expected = new URL(href, window.location.origin).href

beforeEach(() => {
  window.history.replaceState(null, '', '/work/RJ1')
})

afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
  document.body.replaceChildren()
  document.querySelector('base')?.remove()
})

describe('waitForZipDownloadUrl', () => {
  it('無関係な更新では文書全体を再走査せず、入れ子の新しいリンクだけを拾う', async () => {
    document.body.innerHTML = `
      <a href="https://other.invalid${href}">ZIPダウンロード</a>
      <a href="/api/v3/download?workno=RJ2">ZIPダウンロード</a>
      <a href="${href}">プレビュー</a>
    `
    const updates = document.createElement('section')
    document.body.append(updates)
    const scans = vi.spyOn(document, 'querySelectorAll')
    const result = waitForZipDownloadUrl('RJ1')
    for (let i = 0; i < 100; i++) {
      updates.textContent = String(i)
      await Promise.resolve()
    }
    updates.innerHTML = `<div><span><a href="${href}"><b>ZIP</b> ダウンロード</a></span></div>`

    await expect(result).resolves.toBe(expected)
    expect(scans.mock.calls.filter(([selector]) => selector === 'a[href]')).toHaveLength(1)
  })

  it.each(['href', 'text', 'child'])('既存リンク内の %s 更新を検出する', async (part) => {
    const link = document.createElement('a')
    link.innerHTML = '<span>ZIP</span>'
    link.href = part === 'href' ? '/help' : href
    const label = document.createTextNode(part === 'href' ? 'ダウンロード' : '準備中')
    link.firstElementChild!.append(label)
    document.body.append(link)

    const result = waitForZipDownloadUrl('RJ1')
    if (part === 'href')
      link.href = href
    if (part === 'text')
      label.data = ' ダウンロード'
    if (part === 'child')
      link.firstElementChild!.textContent = 'ZIPダウンロード'

    await expect(result).resolves.toBe(expected)
  })

  it('同時に追加された候補では削除済みのリンクを除き、文書順で選ぶ', async () => {
    const result = waitForZipDownloadUrl('RJ1')
    const link = document.createElement('a')
    link.href = href
    link.textContent = 'ZIPダウンロード'
    const removed = link.cloneNode(true) as HTMLAnchorElement
    removed.href += '&removed=1'
    document.body.append(removed)
    removed.remove()
    document.body.append(link)
    const first = link.cloneNode(true) as HTMLAnchorElement
    first.href += '&first=1'
    document.body.prepend(first)

    await expect(result).resolves.toBe(`${expected}&first=1`)
  })

  it('相対リンクは基準URLが変わったときに再評価する', async () => {
    document.body.innerHTML = '<a href="download?workno=RJ1">ZIPダウンロード</a>'
    const result = waitForZipDownloadUrl('RJ1')
    const base = document.createElement('base')
    base.href = '/api/v3/'
    document.head.append(base)

    await expect(result).resolves.toBe(expected)
  })

  it('別作品のページへ移動したら元の作品のリンクが現れても中止する', async () => {
    const result = waitForZipDownloadUrl('RJ1')
    window.history.replaceState(null, '', '/work/RJ2')
    document.body.innerHTML = `<a href="${href}">ZIPダウンロード</a>`

    await expect(result).rejects.toThrow('作品ページが切り替わった')
  })

  it('リンクがない場合は30秒で監視を終了する', async () => {
    vi.useFakeTimers()
    const disconnect = vi.spyOn(MutationObserver.prototype, 'disconnect')
    const result = waitForZipDownloadUrl('RJ1')

    vi.advanceTimersByTime(30_000)

    await expect(result).rejects.toThrow('ZIPダウンロードリンクが見つかりません')
    expect(disconnect).toHaveBeenCalledOnce()
  })
})
