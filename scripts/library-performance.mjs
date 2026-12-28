// 本番ビルドを隔離した Chromium で実行する。Tauri IPC と画像だけを差し替え、実データには触れない。
import assert from 'node:assert/strict'
import { build, preview } from 'vite'
import { chromium } from '../browser-extension/node_modules/playwright/index.mjs'

const count = Number(process.env.LAUNCHERG_BENCH_SIZE || 10000)
assert.ok(Number.isSafeInteger(count) && count >= 100)
const outDir = 'tmp/perf-launcherg/ui'
const options = { build: { outDir, target: 'chrome105' }, logLevel: 'error' }

function setup(size, diverse) {
  const params = new URLSearchParams(location.search)
  const rows = Array.from({ length: size }, (_, i) => {
    const n = size % 7919 ? (i * 7919) % size : i
    const suffix = String(n).padStart(6, '0')
    let reading = 'さくひん' + suffix
    if (diverse) {
      const kana = 'あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんがぎぐげござじずぜぞっゃゅょー'
      let seed = n + 1
      for (let j = 0; j < 14; j++) {
        seed = seed * 16807 % 2147483647
        reading += kana[seed % kana.length]
      }
    }
    return [
      'work-' + i, '作品' + suffix, false, false, '2024-01-01 00:00:00',
      { storeId: 'item-' + i }, null, i + 1, reading, 'ブランド' + (n % 1000),
      'ぶらんど' + (n % 1000), (2000 + n % 25) + '-01-01', false,
      null, null, null, null, 0, 300, 150 + n % 275,
    ]
  })
  localStorage.clear()
  localStorage.setItem('tab-selected', '-1')
  localStorage.setItem('sort-order', JSON.stringify(params.get('sort') || 'gamename-asc'))
  if (params.has('table')) {
    localStorage.setItem('tabs', JSON.stringify([{ id: 1, workId: '', type: 'store-mapped', title: '管理', scrollTo: 0 }]))
    localStorage.setItem('tab-selected', '0')
  }
  const memoCount = params.has('memos') ? Math.min(10000, size) : 50
  for (let i = 0; i < memoCount; i++)
    localStorage.setItem('smde_memo-work-' + i, 'memo-' + i)
  const calls = window.calls = {}
  const callbacks = new Map()
  const listeners = new Map()
  let next = 0
  if (params.has('scan')) {
    window.scanListeners = () => [...listeners.values()].filter(event => event.startsWith('scan') || event.startsWith('imageQueue')).length
    window.syncPurchase = () => {
      rows[0][1] = '購入同期後'
      window.emitFixture('appSignal:refetchWorks', {
        source: 'nativeMessagingHost',
        issuedAt: new Date().toISOString(),
        event: { type: 'refetchWorks' },
      })
    }
  }
  window.emitFixture = (name, payload) => {
    for (const [id, event] of listeners) {
      if (event === name)
        callbacks.get(id)({ event, id, payload })
    }
  }
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(_name, id) {
      listeners.delete(id)
      callbacks.delete(id)
    },
  }
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback(callback) {
      callbacks.set(++next, callback)
      return next
    },
    convertFileSrc: () => 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==',
    async invoke(command, args, options) {
      calls[command] = (calls[command] || 0) + 1
      switch (command) {
        case 'get_default_import_dirs': return ['C:\\サンプル']
        case 'get_native_host_logs': {
          const { offset, limit, preview } = args.request
          if (!preview || limit !== 50)
            throw new Error('ログ一覧はプレビューを50件ずつ取得する')
          window.logStart = performance.now()
          return {
            items: Array.from({ length: Math.min(51 - offset, limit) }, (_, n) => ({
              id: 10000 - offset - n, level: 1, typ: 30, created_at: '2026-01-01T00:00:00+09:00',
              message: !offset && n < 2 ? '購入作品'.repeat(128) : '連携結果',
              truncated: !offset && n < 2,
            })),
            total: 51,
          }
        }
        case 'get_native_host_log_message':
          return '購入作品'.repeat(120000) + '最終行' + args.logId
        case 'get_not_registered_erogamescape_information_ids':
          if (!params.has('scan') || !calls.scan_start || window.resumeInformation)
            return []
          return new Promise((resolve) => { window.resumeInformation = () => resolve([]) })
        case 'scan_start':
          if (!params.has('scan'))
            return []
          window.emitFixture('scanProgress', { phase: 'explore', processed: 1200, total: 0, errors: 0, message: 'Games' })
          await new Promise((resolve) => { window.finishExplore = resolve })
          window.emitFixture('scanExploreFinished', { totalCandidates: 5000 })
          window.emitFixture('scanJudgeProgress', { judgedCount: 5000, recognizedCount: 2500 })
          window.emitFixture('scanProgress', { phase: 'checking', processed: 128, total: 299, errors: 0 })
          await new Promise((resolve) => { window.finishCheck = resolve })
          window.emitFixture('scanProgress', { phase: 'saving', processed: 0, total: 1, errors: 0 })
          await new Promise((resolve) => { window.finishSave = resolve })
          window.emitFixture('scanProgress', { phase: 'registered', processed: 1, total: 1, errors: 0 })
          window.emitFixture('imageQueueWorkerStarted', { processedCount: 0, totalCount: 5000 })
          window.emitFixture('imageQueueWorkerFinished', { processedCount: 5000, totalCount: 5000 })
          await new Promise((resolve) => { window.finishScan = resolve })
          rows[0][1] = 'スキャン結果' + calls.scan_start
          return [rows[0][1]]
        case 'upload_image':
          window.uploaded = { id: options.headers['x-work-id'], size: args.byteLength }
          return 'sample.png'
        case 'get_integration_activity': return { connected: false, jobs: [], syncs: [] }
        case 'get_work_list': return {
          items: structuredClone(rows),
          icons: [],
          thumbnails: [{ directory: 'fixtures/', extension: 'webp' }],
        }
        case 'get_work_details_by_work_id': {
          window.detailId = args.workId
          const [id, title, isHidden, , registeredAt, dmm] = rows.find(row => row[0] === args.workId)
          return { id, title, isHidden, registeredAt, dmm, erogamescapeId: null }
        }
        case 'list_work_lnks': return [[1, 'C:\\Games\\Sample.lnk']]
        case 'get_game_candidates': return [{ id: 987654, gamename: '手動照合の候補', thumbnailUrl: '' }]
        case 'get_game_candidates_by_name': return []
        case 'get_work_original_image': return null
        case 'get_all_game_cache_last_updated': return [size, new Date().toISOString()]
        case 'plugin:deep-link|get_current': return null
        case 'plugin:window|is_maximized': case 'plugin:window|is_focused': return false
        case 'plugin:event|listen':
          listeners.set(args.handler, args.event)
          return args.handler
        case 'link_unmapped_dmm_titles': case 'process_pending_exe_links': return 0
        default: return []
      }
    },
  }
  window.fixtureReady = performance.now()
}

async function checkLongLogs(page, origin, frames) {
  await page.goto(origin)
  await page.getByRole('button', { name: 'ヘルプ', exact: true }).click()
  await page.getByText('トラブルシューティング', { exact: true }).click()
  await page.getByText('ブラウザ連携の詳細ログ', { exact: true }).click()
  await page.getByText('#10000', { exact: true }).waitFor()
  const ready = await frames()
  const start = await page.evaluate(() => window.logStart)
  assert.equal(await page.evaluate(() => window.calls.get_native_host_log_message ?? 0), 0)
  const expand = page.getByRole('button', { name: '全文を表示', exact: true })
  assert.equal(await expand.count(), 2)
  await expand.first().click()
  const full = page.getByLabel('ログ #10000 の全文', { exact: true })
  await full.waitFor()
  assert.ok(await full.evaluate(el => el.readOnly && el.value.endsWith('最終行10000')))
  await page.getByRole('button', { name: '全文を閉じる' }).click()
  assert.equal(await full.count(), 0)
  await page.getByRole('button', { name: 'もっと読む', exact: true }).click()
  await page.getByText('#9950', { exact: true }).waitFor()
  assert.equal(await page.evaluate(() => window.calls.get_native_host_log_message), 1)
  assert.equal(await page.evaluate(() => window.calls.get_native_host_logs), 2)
  console.log(JSON.stringify({ logRows: 51, fullMessages: 1, readyMs: Math.round(ready - start) }))
}

async function checkImport(page, origin) {
  await page.goto(origin + '/?scan')
  await page.waitForSelector('.backface-hidden a')
  const sidebar = page.getByRole('region', { name: 'ゲームの一覧' })
  const button = name => page.getByRole('button', { name, exact: true }).first()
  assert.equal(await page.evaluate(() => window.calls.get_default_import_dirs ?? 0), 0)
  assert.equal(await page.evaluate(() => window.scanListeners()), 0)
  for (const n of [1, 2]) {
    await button('ゲームを追加').click()
    await button('フォルダからまとめて追加').click()
    await button('ゲームを探して追加').click()
    await page.getByText('1,200フォルダを検索 / 0件を発見').waitFor()
    await page.evaluate(() => window.finishExplore())
    await page.getByText('登録済みのパスを 128 / 299件確認', { exact: true }).waitFor()
    await page.evaluate(() => window.finishCheck())
    await page.getByText('1件のゲームを登録しています', { exact: true }).waitFor()
    await page.evaluate(() => window.finishSave())
    await page.getByText('1件のゲームを新しく追加しました', { exact: true }).waitFor()
    await page.getByText('5,000件の処理が完了しました', { exact: true }).waitFor()
    assert.equal(await page.evaluate(() => window.scanListeners()), 7)
    await page.evaluate(() => window.finishScan())
    await sidebar.getByText('スキャン結果' + n, { exact: true }).waitFor()
    await page.waitForFunction(() => window.scanListeners() === 0)
    assert.equal(await page.evaluate(() => window.calls.get_work_list), 1 + n)
    assert.equal(await page.evaluate(() => window.calls.link_unmapped_dmm_titles), 1)
  }
  // 追加情報の応答を保留したまま、2回とも完了し進捗の購読を解除できたことを確認する。
  assert.equal(await page.evaluate(() => typeof window.resumeInformation), 'function')
  await page.evaluate(() => window.resumeInformation())
  assert.equal(await page.evaluate(() => window.calls.get_default_import_dirs), 1)
  await page.evaluate(() => window.syncPurchase())
  await sidebar.getByText('購入同期後', { exact: true }).waitFor()
  assert.equal(await page.evaluate(() => window.calls.link_unmapped_dmm_titles), 2)
  assert.equal(await page.evaluate(() => window.calls.get_work_list), 4)
}

// ウィンドウを繰り返し広げたり狭めたりした時の、一時的な割り当ても測る。
// JavaScript ヒープと経過時間は環境に依存するため、判定は表示内容だけに限定する。
async function measureResize(page, origin) {
  const client = await page.context().newCDPSession(page)
  await client.send('Performance.enable')
  const scriptTime = async () => {
    const { metrics } = await client.send('Performance.getMetrics')
    return metrics.find(m => m.name === 'ScriptDuration').value
  }
  await page.setViewportSize({ width: 1920, height: 1080 })
  for (let run = 1; run <= 3; run++) {
    await page.goto(origin + '/')
    await page.waitForSelector('.backface-hidden a')
    await client.send('HeapProfiler.collectGarbage')
    const start = await scriptTime()
    const report = await page.evaluate(async () => {
      const frame = () => new Promise(resolve => requestAnimationFrame(resolve))
      const list = document.querySelector('.backface-hidden')
      const scroll = list.parentElement
      const width = scroll.clientWidth
      const initialHeight = scroll.scrollHeight
      const initial = performance.memory.usedJSHeapSize
      let peak = initial
      for (let i = 0; i <= 220; i++) {
        scroll.style.width = (width - Math.min(i, 220 - i) * 8) + 'px'
        await frame()
        peak = Math.max(peak, performance.memory.usedJSHeapSize)
      }
      await frame()
      await frame()
      scroll.scrollTop = scroll.scrollHeight
      await frame()
      await frame()
      const viewport = scroll.getBoundingClientRect()
      const last = [...list.querySelectorAll('a')].filter((link) => {
        const rect = link.getBoundingClientRect()
        return rect.bottom > viewport.top && rect.top < viewport.bottom
      })
      return {
        initialHeight,
        finalHeight: scroll.scrollHeight,
        visibleAtEnd: last.length,
        peakIncreaseMiB: Math.round((peak - initial) / 104857.6) / 10,
      }
    })
    const scriptMs = Math.round(1000 * (await scriptTime() - start))
    assert.equal(report.initialHeight, report.finalHeight)
    assert.ok(report.visibleAtEnd > 0)
    console.log(JSON.stringify({ count, run, scriptMs, ...report }))
  }
  await client.detach()
}

await build({
  ...options,
  plugins: [{
    name: 'library-fixture',
    transformIndexHtml: {
      order: 'post',
      handler: () => [{ tag: 'script', children: '(' + setup.toString() + ')(' + count + ',' + process.argv.includes('--diverse') + ')', injectTo: 'head-prepend' }],
    },
  }],
})
const server = await preview({ ...options, preview: { host: '127.0.0.1', port: 0, strictPort: false, open: false } })
const origin = 'http://127.0.0.1:' + server.httpServer.address().port
if (process.argv.includes('--serve')) {
  console.log(origin)
}
else {
  const resize = process.argv.includes('--resize')
  const browser = await chromium.launch({ headless: true, args: resize ? ['--enable-precise-memory-info'] : [] })
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    const frames = () => page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now())))))
    for (const path of ['/', '/?sort=brandname-asc', '/store-mapped?table']) {
      const isTable = path.includes('table')
      const selector = isTable ? 'tbody tr td img' : '.backface-hidden a'
      await page.goto(origin + path)
      await page.waitForSelector(selector, { timeout: 60000 })
      const ready = await frames()
      const metrics = await page.evaluate(() => ({
        setupMs: Math.round(window.fixtureReady),
        elements: document.getElementsByTagName('*').length,
        images: document.images.length,
        listRequests: window.calls.get_work_list,
        memoRequests: window.calls.get_work_details_by_work_id ?? 0,
      }))
      const report = { count, path, readyMs: Math.round(ready - metrics.setupMs), ...metrics }
      assert.ok(report.elements < 2000, '一覧全体を DOM に展開していないこと')
      assert.equal(report.listRequests, 1)
      assert.equal(report.memoRequests, 0)
      const sidebar = page.getByRole('region', { name: 'ゲームの一覧' })
      await sidebar.waitFor()
      if (!isTable) {
        await sidebar.evaluate(node => node.scrollTop = node.scrollHeight)
        await frames()
        if (path === '/') {
          await sidebar.getByText('作品' + String(count - 1).padStart(6, '0'), { exact: true }).waitFor()
          assert.ok(await sidebar.locator('a').count() < 50)
        }
        else {
          const lastGroup = sidebar.getByRole('button').last()
          const label = await lastGroup.innerText()
          await lastGroup.click()
          await frames()
          const expanded = sidebar.getByRole('button', { name: label.trim(), exact: true })
          assert.equal(await expanded.getAttribute('aria-expanded'), 'true')
          assert.ok(await sidebar.locator('a').count() > 0)
          await expanded.click()
          await frames()
          assert.equal(await sidebar.locator('a').count(), 0)
        }
      }
      const scroll = page.locator(isTable ? 'table' : '.backface-hidden').locator('..')
      await scroll.evaluate(node => node.scrollTop = node.scrollHeight)
      await frames()
      const lastTitle = '作品' + String(count - 1).padStart(6, '0')
      if (path === '/') {
        await page.locator('.backface-hidden a').filter({ has: page.locator('img[alt="' + lastTitle + 'のサムネイル"]') }).waitFor()
        const filter = page.getByPlaceholder('Filter by title, brand and more')
        const start = await page.evaluate(() => performance.now())
        await filter.fill(lastTitle)
        await page.getByText('全' + count + '本中1本', { exact: true }).waitFor()
        report.searchMs = Math.round(await frames() - start)
        const clear = await page.evaluate(() => performance.now())
        await filter.fill('')
        await page.getByText(count + '本のゲーム', { exact: true }).waitFor()
        report.clearMs = Math.round(await frames() - clear)

        const readingStart = await page.evaluate(() => {
          window.maxFrameGap = 0
          let last = performance.now()
          function frame(now) {
            window.maxFrameGap = Math.max(window.maxFrameGap, now - last)
            last = now
            window.monitorFrame = requestAnimationFrame(frame)
          }
          window.monitorFrame = requestAnimationFrame(frame)
          return last
        })
        await filter.fill('sakuhinzzz')
        await page.getByText('条件に一致するゲームがありません。', { exact: true }).waitFor()
        report.readingIndexMs = Math.round(await frames() - readingStart)
        report.maxFrameGapMs = await page.evaluate(() => {
          cancelAnimationFrame(window.monitorFrame)
          return Math.round(window.maxFrameGap)
        })
        const warm = await page.evaluate(() => performance.now())
        await filter.fill('sakuhin')
        await page.getByText(count + '本のゲーム', { exact: true }).waitFor()
        report.cachedReadingMs = Math.round(await frames() - warm)
        const romaji = await page.evaluate(() => performance.now())
        await filter.fill('sakuhin000045')
        await page.getByText('全' + count + '本中1本', { exact: true }).waitFor()
        report.romajiMs = Math.round(await frames() - romaji)

        await filter.fill('')
        await page.getByText(count + '本のゲーム', { exact: true }).waitFor()
        await page.getByText('ゲームのメモ', { exact: true }).click()
        const memos = page.locator('details a[href^="/memos/"]')
        await memos.first().waitFor()
        assert.equal(await memos.count(), 50)
        await memos.first().click()
        await page.locator('.EasyMDEContainer .CodeMirror-code').waitFor()
        const memoId = new URL(page.url()).pathname.split('/').at(-1)
        assert.equal((await page.locator('.CodeMirror-code').innerText()).trim(), 'memo-' + memoId.slice(5))
        // 実クリップボードは触らず、画像貼付時にバイナリが渡されることを確認する。
        await page.locator('.EasyMDEContainer').evaluate((element) => {
          const transfer = new DataTransfer()
          transfer.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], 'test.png', { type: 'image/png' }))
          element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: transfer, bubbles: true }))
        })
        await page.waitForFunction(() => window.uploaded)
        assert.deepEqual(await page.evaluate(() => window.uploaded), { id: memoId, size: 8 })
        await page.goBack()
        await page.locator('.backface-hidden a').first().waitFor()
        assert.equal(await page.locator('.EasyMDEContainer').count(), 0)

        await page.locator('.backface-hidden a').first().click()
        const like = page.getByRole('button', { name: 'お気に入りに追加', exact: true })
        const unlike = page.getByRole('button', { name: 'お気に入りから外す', exact: true })
        await like.click()
        await unlike.click()
        await like.waitFor()
        assert.equal(await page.evaluate(() => window.calls.update_work_like), 2)
        assert.equal(await page.evaluate(() => window.calls.get_work_list), 1)
        assert.equal(await page.evaluate(() => window.calls.list_work_lnks), 1)
        assert.equal(await page.evaluate(() => window.calls.get_game_candidates ?? 0), 0)
        await page.evaluate(() => window.emitFixture('appSignal:refetchWork', {
          source: 'nativeMessagingHost',
          issuedAt: new Date().toISOString(),
          event: { type: 'refetchWork', payload: { workId: window.detailId } },
        }))
        await page.waitForFunction(() => window.calls.show_os_notification === 1)
        report.detailRequests = await page.evaluate(() => window.calls.get_work_details_by_work_id)
        report.linkRequests = await page.evaluate(() => window.calls.list_work_lnks)
        assert.equal(report.detailRequests, 2)
        assert.equal(report.linkRequests, 2)
        await page.getByLabel('ゲームのオプション', { exact: true }).click()
        await page.getByText('違うゲームに変更する', { exact: true }).click()
        await page.getByText('手動照合の候補', { exact: true }).waitFor()
        assert.equal(await page.evaluate(() => window.calls.get_game_candidates), 1)
      }
      if (isTable) {
        const body = page.locator('tbody')
        const last = '作品' + String(count % 7919 ? (count - 1) * 7919 % count : count - 1).padStart(6, '0')
        await body.getByText(last, { exact: true }).waitFor()
        const lastRow = body.locator('tr[aria-rowindex]').last()
        assert.equal(await lastRow.getAttribute('aria-rowindex'), String(count + 1))
        assert.equal(await lastRow.evaluate(node => node.getBoundingClientRect().height), 56)
        const search = page.getByPlaceholder('タイトル検索')
        await search.fill('作品000012')
        await body.getByText('作品000012', { exact: true }).waitFor()
        assert.equal(await body.locator('tr[aria-rowindex]').count(), 1)
        await search.fill('')
        await frames()
        assert.ok(await body.locator('tr').count() < 45)
      }
      console.log(JSON.stringify(report))
    }
    if (process.argv.includes('--many-memos')) {
      await page.goto(origin + '/?memos')
      const summary = page.getByText('ゲームのメモ', { exact: true })
      await summary.waitFor()
      const ids = await page.evaluate(() => Object.keys(localStorage)
        .filter(key => key.startsWith('smde_memo-work-')).map(key => key.slice('smde_memo-'.length)))
      assert.equal(ids.length, Math.min(count, 10000))
      const results = []
      for (const index of [0, Math.floor(ids.length / 2), ids.length - 1]) {
        const start = await summary.evaluate((button) => {
          const t = performance.now()
          button.click()
          return t
        })
        const list = page.getByRole('list', { name: 'ゲームのメモ一覧' })
        await list.waitFor()
        const openMs = Math.round(await frames() - start)
        const links = list.locator('a')
        assert.ok(await links.count() < 55)
        await list.evaluate((el, index) => { el.parentElement.scrollTop = index * 28 }, index)
        await frames()
        const link = list.locator('li[aria-posinset="' + (index + 1) + '"] a')
        const href = await link.getAttribute('href')
        assert.equal(new URL(href, origin).pathname, '/memos/' + ids[index])
        results.push({ index, openMs, links: await links.count() })
        await link.click()
        const editor = page.locator('.EasyMDEContainer .CodeMirror-code')
        await editor.waitFor()
        assert.equal((await editor.innerText()).trim(), 'memo-' + ids[index].slice(5))
        await page.goBack()
        await summary.waitFor()
      }
      console.log(JSON.stringify({ memoCount: ids.length, results }))
    }
    await checkImport(page, origin)
    await checkLongLogs(page, origin, frames)
    if (resize)
      await measureResize(page, origin)
    assert.deepEqual(errors, [])
  }
  finally {
    await browser.close()
    server.httpServer.close()
  }
}
