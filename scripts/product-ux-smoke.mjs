// UI-only contract tests. Native IPC is mocked; real browser/host checks live in automatic-sync-smoke.mjs.
import { chromium } from '../browser-extension/node_modules/playwright/index.mjs'
import { mkdirSync } from 'node:fs'
import assert from 'node:assert/strict'
import { createServer } from 'vite'

process.env.LAUNCHERG_UI_TEST = '1'
const vite = process.env.LAUNCHERG_UI_ORIGIN ? null : await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false }, logLevel: 'error' })
await vite?.listen()
const origin = process.env.LAUNCHERG_UI_ORIGIN || 'http://127.0.0.1:' + vite.httpServer.address().port
const output = 'tmp/product-ux-screens'
mkdirSync(output, { recursive: true })
const browser = await chromium.launch({ headless: true })
const context = await browser.newContext({ viewport: { width: 1280, height: 900 } })
const page = await context.newPage()
const errors = []
page.on('pageerror', error => errors.push(error.message))
const bootstrap = String.raw`
  import { mockIPC, mockWindows, mockConvertFileSrc } from '/node_modules/@tauri-apps/api/mocks.js';
  mockWindows('main'); mockConvertFileSrc('windows');
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  localStorage.setItem('seiya-cache', JSON.stringify({ master: { value: [], createdAt: Date.now() } }));
  window.fixture = {
    calls: [], works: [], ready: false, clipboard: '', clipboardFailure: false, openUrlFailure: false,
    settings: { imageStorageDir: null, downloadedGameStorageDir: null },
    activity: { connected: false, downloadDirectory: 'C:\\Users\\Player\\Games\\downloaded_games', jobs: [
      { id: 'old-job', store: 'DLsite', storeId: 'RJ0', phase: 'ready', completed: 1, expected: 1, receivedBytes: 100, totalBytes: 100, error: '', updatedAt: 1, connected: false, retryRequested: false },
    ], syncs: [] },
  };
  mockIPC(async (command, args) => {
    const f = window.fixture; f.calls.push({ command, args });
    switch (command) {
      case 'get_play_recording': return !!f.recording;
      case 'set_play_recording': f.recording = args.enabled; return f.recording;
      case 'get_play_records': return structuredClone((f.records || []).filter(r => !args.workId || args.workId === r.workId));
      case 'get_integration_activity': return structuredClone(f.activity);
      case 'get_storage_settings': return structuredClone(f.settings);
      case 'set_storage_settings': f.settings = args.settings; return structuredClone(f.settings);
      case 'set_works_hidden': {
        const changed = f.works.filter(work => args.workIds.includes(work.id) && !!work.isHidden !== args.hidden);
        for (const work of changed) work.isHidden = args.hidden;
        return changed.map(work => work.id);
      }
      case 'get_work_list': return {
        items: structuredClone(f.works.map(work => {
          const info = work.erogamescapeInformation;
          return [
            work.id, work.title, !!work.isHidden, !!work.latestDownloadPath?.downloadPath,
            work.registeredAt ?? '2025-01-01 00:00:00', work.dmm ?? null, work.dlsite ?? null,
            work.erogamescapeId ?? null, info?.gamenameRuby ?? null, info?.brandname ?? null,
            info?.brandnameRuby ?? null, info?.sellday ?? null, info?.isNukige ?? null,
            work.likeAt ?? null, work.installAt ?? null, work.lastPlayAt ?? null,
            null, work.cover ? 0 : null, work.cover?.[0] ?? null, work.cover?.[1] ?? null,
          ];
        })),
        icons: [],
        thumbnails: [{ directory: 'C:\\covers\\', extension: 'png' }],
      };
      case 'get_work_original_image': return f.originalImage?.() ?? null;
      case 'get_work_details_by_work_id': return structuredClone(f.works.find(w => w.id === args.workId));
      case 'launch_work':
        return { pid: f.launchFailed || (f.hold && !args.offline) ? null : 123, hold: args.offline ? null : f.hold };
      case 'tablet_link': {
        const a = args.action;
        if (!f.tablet) return { ok: false, paired: false, installed: false, items: [], orders: [], titles: {} };
        if (a.op === 'status') return structuredClone(f.tablet);
        if (a.op === 'pair') return { ok: true, image: 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9gE7cAAAAASUVORK5CYII=', expires: Date.now() + 180000 };
        if (a.op === 'order') f.tablet.orders = [{ id: a.id, action: a.action }];
        return { ok: true };
      }
      case 'list_work_lnks': return f.ready ? [[1, 'C:\\Games\\game.lnk']] : [];
      case 'get_work_paths': return { lnks: [] };
      case 'get_nearest_key_and_distance': return ['', 0];
      case 'retry_installation': f.activity.jobs.find(j => j.id === args.jobId).retryRequested = true; return;
      case 'open_url':
        if (f.openUrlFailure) throw new Error('ブラウザを開けませんでした。');
        return;
      case 'copy_extension_for_development': return 'C:\\Users\\Player\\AppData\\Roaming\\ryoha.moe\\launcherg\\browser-extension\\dev-extension';
      case 'plugin:clipboard-manager|write_text':
        if (f.clipboardFailure) throw new Error('Clipboard write rejected');
        f.clipboard = args.text; return;
      case 'setup_native_messaging_host': return 'OK';
      case 'get_all_game_cache_last_updated': return [100, new Date().toISOString()];
      case 'get_game_candidates_by_name': return [
        { id: 11, gamename: '星の旅', thumbnailUrl: '' },
        { id: 12, gamename: '星の旅 完全版', thumbnailUrl: '' },
      ].filter(game => game.gamename.includes(args.gameName));
      case 'get_game_cache_by_id': return args.id === 12 ? { id: 12, gamename: '星の旅 完全版', thumbnailUrl: '' } : null;
      case 'plugin:deep-link|get_current': return null;
      case 'plugin:dialog|open': return 'D:\\Games';
      case 'plugin:window|is_maximized': case 'plugin:window|is_focused': return false;
      case 'plugin:event|listen': return 1;
      case 'get_default_import_dirs': case 'get_not_registered_erogamescape_information_ids': case 'get_game_candidates': return [];
      default: return [];
    }
  });
  await import('/src/main.ts');
`
await page.route(origin + '/**', async route => {
  if (!route.request().isNavigationRequest()) return route.continue()
  return route.fulfill({ contentType: 'text/html', body: `<!doctype html><html lang="ja"><head><meta charset="utf-8"></head><body><div id="app"></div><script type="module">${bootstrap}</script></body></html>` })
})
const refresh = () => page.evaluate(async () => {
  const { queryClient } = await import('/src/lib/data/queryClient.ts')
  await queryClient.invalidateQueries({ queryKey: ['integrationActivity'] })
})
try {
  await page.goto(origin)
  await page.getByRole('button', { name: '最初のゲームを追加', exact: true }).waitFor()
  await refresh()
  assert.equal(await page.locator('.toastify').count(), 0, '起動時に読み込んだ履歴は通知しない')
  await page.screenshot({ animations: 'disabled', path: output + '/01-empty-library.png' })
  await page.getByRole('button', { name: '最初のゲームを追加', exact: true }).click()
  await page.getByRole('button', { name: 'DMMを開く', exact: true }).waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/02-add-game.png' })
  await page.setViewportSize({ width: 800, height: 600 })
  const connectionButton = await page.getByRole('button', { name: 'ブラウザの設定手順を開く', exact: true }).boundingBox()
  assert.ok(connectionButton && connectionButton.y + connectionButton.height < 552, 'Shared setup must be visible in the default window')
  await page.screenshot({ animations: 'disabled', path: output + '/02-add-game-small.png' })
  await page.setViewportSize({ width: 1280, height: 900 })
  assert.equal(await page.getByRole('button', { name: 'DMMを開く', exact: true }).isDisabled(), true)
  assert.equal(await page.getByRole('button', { name: 'DLsiteを開く', exact: true }).isDisabled(), true)
  await page.getByRole('button', { name: 'ブラウザの設定手順を開く', exact: true }).click()
  await page.getByRole('heading', { name: 'ブラウザの設定', exact: true }).waitFor()
  await page.locator('[data-modal-header]').getByRole('button', { name: '戻る', exact: true }).click()
  await page.getByRole('heading', { name: 'ゲームを追加', exact: true }).waitFor()
  await page.getByRole('button', { name: 'ブラウザの設定手順を開く', exact: true }).click()
  await page.getByRole('button', { name: '拡張機能のファイルを用意', exact: true }).click()
  await page.getByText('2. ブラウザに拡張機能を追加', { exact: true }).waitFor()
  const folderValue = await page.getByRole('textbox', { name: '拡張機能のフォルダの場所', exact: true }).inputValue()
  await page.getByRole('button', { name: '拡張機能のフォルダの場所をコピー', exact: true }).click()
  await page.getByRole('status').filter({ hasText: /^コピーしました$/ }).waitFor({ state: 'attached' })
  assert.equal(await page.evaluate(() => window.fixture.clipboard), folderValue, 'Copy must preserve the full folder path')
  assert.equal(await page.getByRole('button', { name: '拡張機能のフォルダの場所をコピー', exact: true }).evaluate(button => button === document.activeElement), true, 'Copy must keep keyboard focus on the button')
  await page.evaluate(() => { window.fixture.clipboardFailure = true })
  await page.getByRole('button', { name: 'Chromeの拡張機能画面のアドレスをコピー', exact: true }).click()
  await page.getByRole('status').filter({ hasText: 'コピーできませんでした' }).waitFor({ state: 'attached' })
  assert.equal(await page.evaluate(() => window.fixture.clipboard), folderValue, 'Failed writes must not report a successful copy')
  await page.evaluate(() => { window.fixture.clipboardFailure = false })
  await page.getByRole('button', { name: 'Chromeの拡張機能画面のアドレスをコピー', exact: true }).click()
  await page.waitForFunction(() => window.fixture.clipboard === 'chrome://extensions')
  assert.equal(await page.getByRole('status').filter({ hasText: 'コピーできませんでした' }).count(), 0)
  await page.screenshot({ animations: 'disabled', path: output + '/03-first-connection.png' })
  await page.setViewportSize({ width: 800, height: 600 })
  await page.getByText('設定済みの場合は、拡張機能を追加したブラウザを開いてください。', { exact: true }).scrollIntoViewIfNeeded()
  const guideEnd = await page.getByText('設定済みの場合は、拡張機能を追加したブラウザを開いてください。', { exact: true }).boundingBox()
  assert.ok(guideEnd && guideEnd.y + guideEnd.height < 600, 'Setup guide must remain scrollable in the default window')
  await page.screenshot({ animations: 'disabled', path: output + '/03-small-window.png' })
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.evaluate(() => {
    window.fixture.activity.connected = true
    window.fixture.activity.syncs = [{ store: 'DLsite', at: new Date().toISOString(), count: 2, error: '' }]
  })
  await refresh()
  await page.getByRole('heading', { name: 'ゲームを追加', exact: true }).waitFor()
  assert.equal(await page.getByText('ブラウザの設定', { exact: true }).count(), 0, 'Connected users must not see the setup callout')
  assert.equal(await page.getByRole('button', { name: 'ブラウザの設定手順を開く', exact: true }).count(), 0)
  await page.screenshot({ animations: 'disabled', path: output + '/04-shared-connection.png' })
  await page.setViewportSize({ width: 800, height: 600 })
  await page.screenshot({ animations: 'disabled', path: output + '/04-connected-small.png' })
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.getByRole('button', { name: 'DLsiteを開く', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
  assert.ok(await page.evaluate(() => window.fixture.calls.some(c => c.command === 'open_url' && c.args.url === 'https://play.dlsite.com/library')))
  await page.getByRole('button', { name: '最初のゲームを追加', exact: true }).click()
  await page.evaluate(() => { window.fixture.openUrlFailure = true })
  await page.getByRole('button', { name: 'DMMを開く', exact: true }).click()
  await page.getByRole('alert').filter({ hasText: 'ブラウザを開けませんでした。' }).waitFor()
  assert.equal(await page.getByRole('heading', { name: 'ゲームを追加', exact: true }).isVisible(), true, 'Opening failures must keep the dialog available for retry')
  await page.evaluate(() => { window.fixture.openUrlFailure = false })
  await page.getByRole('button', { name: 'DMMを開く', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
  assert.ok(await page.evaluate(() => window.fixture.calls.some(c => c.command === 'open_url' && c.args.url === 'https://dlsoft.dmm.co.jp/library/')))
  assert.equal(await page.evaluate(() => window.fixture.calls.filter(c => c.command === 'copy_extension_for_development').length), 1, 'Both stores must share one extension setup')
  // フォルダ追加は3行まで高さを保ち、狭い画面では本文だけをスクロールする。
  await page.getByRole('button', { name: '最初のゲームを追加', exact: true }).click()
  await page.getByRole('button', { name: 'フォルダからまとめて追加' }).click()
  const folderDialog = page.getByRole('dialog').filter({ hasText: 'フォルダからゲームを追加' })
  const folderHeight = () => folderDialog.evaluate(dialog => dialog.offsetHeight)
  const firstHeight = await folderHeight()
  const addFolder = folderDialog.getByRole('button', { name: '検索するフォルダを追加' })
  for (let i = 1; i <= 3; i++) {
    await folderDialog.getByRole('textbox').last().fill('D:\\Games' + i)
    await addFolder.click()
    assert.equal(await folderDialog.getByRole('textbox').count(), i + 1)
    if (i < 3) assert.equal(await folderHeight(), firstHeight, '3行まではダイアログの高さが変わらない')
  }
  assert.ok(await folderHeight() > firstHeight, '4行目からは内容に合わせて広がる')
  await page.setViewportSize({ width: 800, height: 600 })
  const confirmScan = folderDialog.getByRole('button', { name: 'ゲームを探して追加' })
  const footerBox = await confirmScan.boundingBox()
  assert.ok(footerBox && footerBox.y + footerBox.height <= 600, '実行ボタンが画面内に収まる')
  const options = folderDialog.getByText('オプション', { exact: true })
  const beforeScroll = await options.boundingBox()
  await options.evaluate(element => element.scrollIntoView({ block: 'start' }))
  assert.ok((await options.boundingBox()).y < beforeScroll.y, 'オプションまで本文をスクロールできる')
  assert.deepEqual(await confirmScan.boundingBox(), footerBox, 'スクロールしても実行ボタンは移動しない')
  await folderDialog.getByRole('button', { name: 'キャンセル' }).click()
  await folderDialog.waitFor({ state: 'hidden' })
  await page.getByRole('button', { name: '最初のゲームを追加', exact: true }).click()
  await page.getByRole('button', { name: '起動ファイルを選んで追加' }).click()
  const manual = page.getByRole('dialog').filter({ hasText: '起動ファイルからゲームを追加' })
  await manual.getByRole('combobox').fill('星の旅')
  await manual.getByRole('option', { name: /完全版/ }).click()
  const addSelected = manual.getByRole('button', { name: '追加する', exact: true })
  assert.ok(await addSelected.isDisabled())
  await manual.getByRole('textbox').fill('D:\\Games\\test.exe')
  await addSelected.click()
  await manual.waitFor({ state: 'hidden' })
  const registration = await page.evaluate(() => window.fixture.calls.find(c => c.command === 'register_work_from_path').args)
  assert.equal(registration.gameCache.id, 12)
  assert.deepEqual(registration.path, { type: 'exe', exePath: 'D:\\Games\\test.exe' })
  // ゲーム一覧を狭い幅で読み込み、画面を広げるとカードの幅も再計算される。
  await page.setViewportSize({ width: 560, height: 600 })
  await page.evaluate(async () => {
    window.fixture.works = [{ id: 'work-1', title: 'テストゲーム', erogamescapeId: 10, dlsite: { id: 1, storeId: 'RJ1', category: 'maniax' } }]
    const { sidebarWorks } = await import('/src/store/sidebarWorks.ts')
    await sidebarWorks.refetch()
  })
  const gameCard = page.locator('.backface-hidden').getByRole('link', { name: 'テストゲーム', exact: true })
  await gameCard.waitFor({ timeout: 5000 })
  assert.ok(await gameCard.evaluate(card => card.clientWidth > 0 && card.clientWidth < 256), '狭い画面では1列のゲームカードを表示する')
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.waitForFunction(card => card.clientWidth >= 256, await gameCard.elementHandle(), { timeout: 5000 })
  await page.evaluate(async () => {
    const { goto } = await import('/node_modules/.vite/deps/@mateothegreat_svelte5-router.js')
    await goto('/works/work-1?gamename=' + encodeURIComponent('テストゲーム'))
  })
  // ゲームのメニューは空きに応じて上下を切り替え、収まらない場合だけ内部をスクロールする。
  const optionsButton = page.locator('button[aria-label="ゲームのオプション"]')
  await optionsButton.click()
  const optionsPanelId = await optionsButton.locator('..').getAttribute('aria-controls')
  const optionsPanel = page.locator(`[id="${optionsPanelId}"]`)
  await optionsPanel.waitFor()
  const checkOptionsPanel = async (width, height, { above, scrollable = false }) => {
    await page.setViewportSize({ width, height })
    await page.waitForFunction(({ id, above, scrollable }) => {
      const panel = document.getElementById(id)
      const anchor = document.querySelector(`[aria-controls="${id}"]`).getBoundingClientRect()
      const rect = panel.getBoundingClientRect()
      const titlebarBottom = document.querySelector('[data-tauri-drag-region]').getBoundingClientRect().bottom
      const margin = Math.min(rect.left, rect.top - titlebarBottom, innerWidth - rect.right, innerHeight - rect.bottom)
      const gap = above ? anchor.top - rect.bottom : rect.top - anchor.bottom
      return Math.round(margin) >= 8 && Math.abs(gap - 8) < 1 && Math.abs(rect.right - anchor.right) < 1
        && (panel.scrollHeight > panel.clientHeight) === scrollable
    }, { id: optionsPanelId, above, scrollable }, { timeout: 5000 })
  }
  await checkOptionsPanel(1280, 900, { above: false })
  await checkOptionsPanel(820, 480, { above: true })
  await checkOptionsPanel(1280, 320, { above: true, scrollable: true })
  await optionsPanel.getByRole('button', { name: 'その他の情報' }).scrollIntoViewIfNeeded()
  assert.ok(await optionsPanel.evaluate(panel => panel.scrollTop > 0), 'メニュー内をスクロールして最後の項目を表示できる')
  await checkOptionsPanel(1280, 900, { above: false })
  await optionsPanel.getByRole('button', { name: '閉じる' }).click()
  await optionsPanel.waitFor({ state: 'detached' })
  // 手動で紐付けを変更する。入力し直したときは古い選択で確定させない。
  await optionsButton.click()
  await page.getByText('違うゲームに変更する', { exact: true }).click()
  const catalogDialog = page.getByRole('dialog').filter({ hasText: 'カタログの紐付けを変更' })
  const catalogSearch = catalogDialog.getByRole('combobox', { name: '作品を検索' })
  const change = catalogDialog.getByRole('button', { name: '変更する', exact: true })
  await catalogDialog.getByText('現在の紐付け').waitFor()
  await catalogSearch.fill('星の')
  await catalogDialog.getByRole('option').nth(1).waitFor()
  assert.ok(await change.isDisabled())
  await catalogSearch.press('ArrowDown')
  await catalogSearch.press('ArrowDown')
  await catalogSearch.press('Enter')
  await catalogDialog.getByRole('option', { name: /完全版/, selected: true }).waitFor()
  assert.ok(await change.isEnabled())
  await catalogDialog.screenshot({ animations: 'disabled', path: output + '/catalog-search.png' })
  await catalogSearch.fill('見つからない作品')
  assert.ok(await change.isDisabled())
  await catalogDialog.getByText(/該当する作品がありません/).waitFor()
  await catalogSearch.fill('https://erogamescape.org/~ap2/ero/toukei_kaiseki/game.php?game=12')
  await catalogDialog.getByRole('option', { name: /完全版/, selected: true }).waitFor()
  await change.click()
  await catalogDialog.waitFor({ state: 'hidden' })
  assert.equal(await page.evaluate(() => window.fixture.calls.find(c => c.command === 'update_work_catalog').args.gameCache.id), 12)
  console.log('PASS: 作品名での手動追加、キーボードでの候補選択、再検索とURLでの紐付け変更')
  await page.getByRole('button', { name: 'インストール', exact: true }).click()
  const destination = page.getByRole('textbox', { name: 'ゲームの保存先', exact: true })
  await destination.waitFor()
  const defaultDestination = await page.evaluate(() => window.fixture.activity.downloadDirectory)
  assert.equal(await destination.inputValue(), defaultDestination, 'The current destination must be visible in the editable field')
  await page.screenshot({ animations: 'disabled', path: output + '/05-install-confirm.png' })
  await page.setViewportSize({ width: 800, height: 600 })
  await page.screenshot({ animations: 'disabled', path: output + '/05-install-small.png' })
  await page.setViewportSize({ width: 1280, height: 900 })
  await destination.fill('D:\\Discarded')
  await page.getByRole('button', { name: 'キャンセル', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
  assert.equal(await page.evaluate(() => window.fixture.calls.filter(c => c.command === 'set_storage_settings').length), 0, 'Cancelling must not save a destination edit')
  const summary = page.getByRole('button', { name: /^インストール状況 / })
  const center = page.locator('#installations')
  const help = page.getByRole('button', { name: 'ヘルプ', exact: true })
  const settings = page.getByRole('button', { name: '設定', exact: true })
  const headerPositions = () => Promise.all([help.boundingBox(), settings.boundingBox(), page.locator('[data-tab-icon]').first().boundingBox()])
  const workPositions = () => Promise.all([
    page.getByRole('button', { name: 'メモ', exact: true }).boundingBox(),
    optionsButton.boundingBox(),
    page.getByText('作品情報', { exact: true }).boundingBox(),
    headerPositions(),
  ])
  assert.equal(await summary.count(), 0, '履歴しかない場合はタイトルバーにインストール状況を表示しない')
  const initialPositions = await workPositions()
  const responsivePositions = async () => {
    const positions = []
    for (const width of [1080, 800, 680, 640, 625, 560]) {
      await page.setViewportSize({ width, height: 600 })
      const row = page.locator('.action-row')
      assert.ok(await row.evaluate(element => {
        const main = element.firstElementChild
        const secondary = element.lastElementChild.getBoundingClientRect()
        const bounds = main.getBoundingClientRect()
        return main.scrollWidth <= main.clientWidth && secondary.right <= innerWidth
          && (bounds.right <= secondary.left || bounds.bottom <= secondary.top)
      }), `幅${width}pxで主操作とメモ・お気に入り・メニューが重ならない`)
      positions.push(await workPositions())
    }
    await page.setViewportSize({ width: 1280, height: 900 })
    return positions
  }
  const initialResponsivePositions = await responsivePositions()
  await page.locator('button[aria-label="インストール元の選択"]').click()
  await page.getByText('インストール元を選択', { exact: true }).waitFor()
  await page.getByRole('button', { name: 'インストール元の選択を閉じる', exact: true }).click()
  const installBox = await page.getByRole('button', { name: 'インストール', exact: true }).boundingBox()
  assert.ok(initialPositions[3][0].y < 32 && initialPositions[3][1].y < 32, 'ヘルプと設定はタイトルバーに置く')
  assert.ok(initialPositions[0].x > installBox.x + installBox.width, 'メモは右の操作グループに置く')
  await page.getByRole('button', { name: 'インストール', exact: true }).click()
  await destination.waitFor()
  assert.equal(await destination.inputValue(), defaultDestination, 'Reopening must discard cancelled edits')
  await page.getByRole('button', { name: 'ゲームの保存先を選択', exact: true }).click()
  await page.waitForFunction(() => document.querySelector('input')?.value === 'D:\\Games' || Array.from(document.querySelectorAll('input')).some(input => input.value === 'D:\\Games'))
  await page.evaluate(() => { window.fixture.activity.syncs = [] })
  await refresh()
  assert.equal(await destination.inputValue(), 'D:\\Games', 'Background activity refreshes must preserve the edited destination')
  await page.getByRole('button', { name: 'インストールを開始', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
  assert.equal(await page.evaluate(() => window.fixture.settings.downloadedGameStorageDir), 'D:\\Games')
  const statusButton = page.getByRole('button', { name: '開始待ち', exact: true })
  await page.locator('.toastify').filter({ hasText: '「テストゲーム」のダウンロード開始を待っています' }).waitFor()
  assert.deepEqual(await workPositions(), initialPositions, 'ダウンロード待ちでもメモと作品情報の位置を維持する')
  assert.match(await summary.innerText(), /開始待ち 1件/)
  assert.equal(await page.getByText('ダウンロードの開始を待っています', { exact: true }).count(), 0)
  await statusButton.click()
  await center.getByText('ダウンロードの開始を待っています', { exact: true }).waitFor()
  await center.getByRole('button', { name: 'ブラウザの設定を確認', exact: true }).click()
  await page.getByRole('heading', { name: 'ブラウザの設定', exact: true }).waitFor()
  await center.waitFor({ state: 'hidden' })
  await page.locator('[data-modal-header]').getByRole('button', { name: '戻る', exact: true }).click()
  await page.getByRole('heading', { name: 'ゲームを追加', exact: true }).waitFor()
  await page.getByRole('dialog').filter({ has: page.getByRole('heading', { name: 'ゲームを追加', exact: true }) }).getByRole('button', { name: 'Close modal' }).click()
  const closeCenter = async () => {
    await center.getByRole('button', { name: '閉じる', exact: true }).click()
    await center.waitFor({ state: 'hidden' })
  }
  await closeCenter()
  await page.evaluate(() => {
    window.fixture.activity.jobs.unshift({ id: 'job-1', store: 'DLsite', storeId: 'RJ1', phase: 'downloading', completed: 0, expected: 4, receivedBytes: 0, totalBytes: 0, error: '', updatedAt: Date.now(), connected: true, retryRequested: false })
  })
  const updateJob = async patch => {
    await page.evaluate(update => Object.assign(window.fixture.activity.jobs[0], update), patch)
    await refresh()
  }
  await refresh()
  await page.locator('.toastify').filter({ hasText: '「テストゲーム」をダウンロードしています' }).waitFor()
  await page.getByText('ダウンロード中', { exact: true }).waitFor()
  assert.deepEqual(await workPositions(), initialPositions)
  assert.match(await summary.innerText(), /進行中 1件/)
  await summary.click()
  await center.getByRole('button', { name: '閉じる' }).and(page.locator(':focus')).waitFor()
  const downloadLabel = center.getByText('ダウンロード中', { exact: true })
  await downloadLabel.waitFor()
  assert.equal(await center.getByText('RJ0', { exact: true }).count(), 0, '完了履歴の初期表示は折りたたむ')
  const progress = center.getByRole('progressbar', { name: 'ダウンロードの進み具合' })
  const labelPosition = () => downloadLabel.evaluate(label => [label.offsetLeft, label.offsetTop])
  const initialLabelPosition = await labelPosition()
  assert.equal(await page.getByRole('progressbar').count(), 0, '総容量が分かるまでは割合を表示しない')
  for (const [receivedBytes, completed] of [[5, 0], [55, 2], [99, 3]]) {
    await updateJob({ receivedBytes, completed, totalBytes: 100 })
    await progress.and(center.locator(`[aria-valuenow="${receivedBytes}"]`)).waitFor()
    assert.equal(await page.getByRole('progressbar').count(), 2, '作品画面と一覧の双方に実際の進捗を表示する')
    await center.getByText(receivedBytes + '%', { exact: true }).waitFor()
    await center.getByText(`${completed} / 4 ファイル完了`, { exact: true }).waitFor()
    assert.deepEqual(await labelPosition(), initialLabelPosition, '割合が判明したときも桁が増えたときもラベルを動かさない')
    assert.deepEqual(await workPositions(), initialPositions, '進捗更新でメモ・作品情報・タイトルバーを動かさない')
  }
  await page.screenshot({ animations: 'disabled', path: output + '/06-downloading.png' })
  assert.deepEqual(await responsivePositions(), initialResponsivePositions, '狭い画面でもダウンロードの進捗で操作を動かさない')
  const centerHeader = center.getByRole('heading', { name: 'インストール状況', exact: true })
  const centerHeaderPosition = await centerHeader.boundingBox()
  await updateJob({ phase: 'blocked', holdReason: 'scanning', receivedBytes: 100, error: 'game.part1.exe\nブラウザがファイルの安全性を確認しています。' })
  await center.getByText('安全性を確認中', { exact: true }).waitFor()
  assert.equal(await center.getByText(/Ctrl/).count(), 0, '自動スキャンだけなら操作を促さない')
  assert.match(await summary.innerText(), /進行中 1件/)
  assert.equal(await page.getByRole('progressbar').count(), 0)
  await updateJob({ connected: false })
  await center.getByText('ブラウザとの接続待ち', { exact: true }).waitFor()
  assert.equal(await center.getByText(/Ctrl/).count(), 0)
  await updateJob({ connected: true, holdReason: 'review', error: 'game.part1.exe\nダウンロード例の少ないファイルです。' })
  await center.getByText('ブラウザが確認を求めています', { exact: true }).waitFor()
  assert.deepEqual(await centerHeader.boundingBox(), centerHeaderPosition, '保留理由が表示されても状況画面の見出しと閉じるボタンを動かさない')
  assert.equal(await page.getByRole('progressbar').count(), 0, '受信済みでもブラウザ保留を完了と見せない')
  assert.match(await summary.innerText(), /要確認 1件/)
  assert.equal(await page.getByRole('button', { name: '再試行', exact: true }).count(), 0)
  await page.keyboard.press('Escape')
  await center.waitFor({ state: 'hidden' })
  const reviewButton = page.getByRole('button', { name: 'ブラウザで確認', exact: true })
  assert.deepEqual(await workPositions(), initialPositions)
  assert.deepEqual(await responsivePositions(), initialResponsivePositions, '狭い画面でも確認待ちで操作を動かさない')
  await reviewButton.press('Enter')
  await page.getByText('Ctrl + J', { exact: true }).waitFor()
  await page.getByText(/game\.part1\.exe/).waitFor()
  const details = page.getByRole('dialog', { name: 'ブラウザで確認', exact: true })
  await page.waitForFunction(panel => getComputedStyle(panel.parentElement).opacity === '1', await details.elementHandle())
  // Toastifyはフェードアウトの後にDOMから外す。通常の表示期間（3秒）より先に消えることも確認する。
  await page.locator('.toastify').filter({ hasText: 'ダウンロード開始を待っています' }).waitFor({ state: 'detached', timeout: 1500 })
  await page.locator('.toastify').filter({ hasText: 'をダウンロードしています' }).waitFor({ state: 'detached', timeout: 1500 })
  assert.equal(await page.locator('.toastify').filter({ hasText: 'テストゲーム' }).count(), 1, '同じ作品の古い通知を重ねない')
  await page.screenshot({ animations: 'disabled', path: output + '/06-browser-review.png' })
  await details.getByRole('button', { name: '閉じる' }).focus()
  await page.keyboard.press('Escape')
  await page.getByText('Ctrl + J', { exact: true }).waitFor({ state: 'hidden' })
  await reviewButton.and(page.locator(':focus')).waitFor()
  await page.setViewportSize({ width: 800, height: 600 })
  await summary.click()
  await center.getByText('Ctrl + J', { exact: true }).scrollIntoViewIfNeeded()
  await page.screenshot({ animations: 'disabled', path: output + '/06-browser-hold-small.png' })
  await page.setViewportSize({ width: 1280, height: 900 })
  await updateJob({ holdReason: 'blocked', error: 'game.part1.exe\nブラウザがダウンロードをブロックしました。' })
  await center.getByText('ダウンロードがブロックされました', { exact: true }).waitFor()
  assert.match(await summary.innerText(), /ブロック 1件/)
  assert.ok(await summary.locator('[aria-hidden=true]').evaluate(icon => getComputedStyle(icon).maskImage !== 'none'), 'ブロックのアイコンを描画する')
  assert.equal(await center.getByRole('button', { name: '再試行' }).count(), 0)
  await center.getByRole('button', { name: 'あとで' }).click()
  await center.waitFor({ state: 'hidden' })
  assert.equal(await summary.count(), 0, '「あとで」を選んだ最後の1件は画面右上に残さない')
  assert.deepEqual(await workPositions(), initialPositions)
  await page.getByRole('button', { name: 'ブロックの詳細', exact: true }).click()
  const blockDetails = page.getByRole('dialog', { name: 'ブロックの詳細' })
  await blockDetails.getByText('ダウンロードがブロックされました', { exact: true }).waitFor()
  await blockDetails.getByRole('button', { name: '閉じる' }).click()
  await blockDetails.waitFor({ state: 'hidden' })
  await updateJob({ holdReason: 'paused', updatedAt: Date.now(), error: 'game.part1.exe\nブラウザでダウンロードが一時停止されています。' })
  await summary.click()
  await center.getByText('ダウンロードが一時停止されています', { exact: true }).waitFor()
  assert.deepEqual(await page.evaluate(() => JSON.parse(localStorage.getItem('deferred-installations'))), {}, '保留理由が変わったら「あとで」の記録を破棄する')
  assert.match(await summary.innerText(), /要確認 1件/)
  assert.equal(await center.getByRole('button', { name: '再試行' }).count(), 0)
  await updateJob({ holdReason: null })
  await center.getByText('ブラウザでダウンロードが保留されています', { exact: true }).waitFor()
  await updateJob({ phase: 'downloading', error: '' })
  await center.getByText('ダウンロードの完了待ち', { exact: true }).waitFor()
  assert.equal(await page.getByRole('progressbar').count(), 0, 'ブラウザの完了イベントまでは受信率だけで完了扱いしない')
  await updateJob({ receivedBytes: 50 })
  await downloadLabel.waitFor()
  // 複数作品では失敗を先に表示し、あとで再試行できるようにする。
  await page.evaluate(() => {
    const jobs = window.fixture.activity.jobs
    jobs.push({ ...jobs[0], id: 'job-2', store: 'DMM', storeId: 'other', receivedBytes: 20 })
    Object.assign(jobs[0], { phase: 'failed', error: '保存先の空き容量が不足しています。' })
  })
  await refresh()
  await page.locator('.toastify').filter({ hasText: '「テストゲーム」のインストールに失敗しました' }).waitFor()
  await center.getByRole('button', { name: '再試行', exact: true }).waitFor()
  assert.match(await summary.innerText(), /失敗 1件/)
  assert.match(await summary.innerText(), /進行中 1件/)
  assert.match(await center.locator('section').first().innerText(), /テストゲーム/)
  await page.screenshot({ animations: 'disabled', path: output + '/07-mixed.png' })
  await center.getByRole('button', { name: 'あとで' }).click()
  await center.getByRole('button', { name: '再試行' }).waitFor({ state: 'hidden' })
  assert.doesNotMatch(await summary.innerText(), /失敗/)
  await center.getByRole('button', { name: /インストール履歴/ }).click()
  await center.getByRole('button', { name: '再試行', exact: true }).waitFor()
  await closeCenter()
  assert.deepEqual(await workPositions(), initialPositions, '失敗時も作品詳細のレイアウトを維持する')
  await page.getByRole('button', { name: 'インストール失敗', exact: true }).click()
  await page.getByRole('button', { name: '再試行', exact: true }).click()
  await page.getByText('再試行の開始待ち', { exact: true }).waitFor()
  assert.ok(await page.evaluate(() => window.fixture.calls.some(c => c.command === 'retry_installation' && c.args.jobId === 'job-1')))
  await summary.click()
  await center.getByText('再試行を受け付けました', { exact: true }).waitFor()
  assert.match(await summary.innerText(), /進行中 2件/)
  await page.screenshot({ animations: 'disabled', path: output + '/07-retry.png' })
  await closeCenter()
  await page.evaluate(() => { window.fixture.activity.jobs.pop() })
  await updateJob({ phase: 'extracting', completed: 4, receivedBytes: 100, retryRequested: false, error: '' })
  await page.getByText('ファイルを解凍中', { exact: true }).waitFor()
  assert.deepEqual(await workPositions(), initialPositions)
  const memoButton = await page.getByRole('button', { name: 'メモ', exact: true }).elementHandle()
  await page.evaluate(() => {
    const { activity, works } = window.fixture
    Object.assign(activity.jobs[0], { phase: 'ready', error: '', retryRequested: false })
    works[0].installAt = new Date().toISOString()
    window.fixture.ready = true
  })
  await refresh()
  await page.getByRole('button', { name: 'プレイ', exact: true }).waitFor()
  const readyToast = page.locator('.toastify').filter({ hasText: '「テストゲーム」のインストールが完了しました' })
  await readyToast.waitFor()
  assert.equal(await readyToast.evaluate(toast => getComputedStyle(toast).position), 'fixed')
  assert.deepEqual(await workPositions(), initialPositions, '完了通知とプレイボタンの表示で作品詳細を動かさない')
  assert.ok(await memoButton.evaluate(button => button.isConnected), 'インストール日時の再取得中も操作ボタンを表示し続ける')
  await refresh()
  assert.equal(await readyToast.count(), 1, '同じ完了を再通知しない')
  assert.equal(await summary.count(), 0, '完了後は右上の件数を消す')
  const playBox = await page.getByRole('button', { name: 'プレイ', exact: true }).boundingBox()
  assert.equal(playBox.x, installBox.x, 'インストールとプレイの左端を揃える')
  assert.ok(playBox.width < installBox.width, 'プレイを長いラベルの幅まで広げない')
  assert.deepEqual(await responsivePositions(), initialResponsivePositions, '狭い画面でもプレイに切り替わったとき操作を動かさない')
  await readyToast.waitFor({ state: 'detached' })
  await page.screenshot({ animations: 'disabled', path: output + '/08-play.png' })
  assert.deepEqual(await workPositions(), initialPositions, '通知が消えても作品詳細を動かさない')
  await page.locator('button[aria-label="起動オプション"]').click()
  await page.getByRole('button', { name: '現在のユーザーで起動', exact: true }).waitFor()
  await page.getByRole('button', { name: '起動オプションを閉じる', exact: true }).click()
  const updateTablet = data => page.evaluate(async (value) => {
    const { queryClient } = await import('/src/lib/data/queryClient.ts')
    window.fixture.tablet = value === null ? null : { ...window.fixture.tablet, ...value }
    await queryClient.invalidateQueries({ queryKey: ['tablet'] })
  }, data)
  await updateTablet({
    ok: true, paired: false, online: false, drive: true, cloud: 'online', orders: [], count: 1, total: 1,
    items: [{ id: 'game-1', links: [1], available: true, bytes: 4509715661, syncGameId: 'same-install' }],
    titles: { 'game-1': 'テストゲーム' },
  })
  await page.locator('.tablet-line').getByRole('button', { name: 'タブレットを追加' }).click()
  await page.getByRole('img', { name: 'この PC と連携するための QR コード' }).waitFor()
  await updateTablet({ paired: true, device: 'テスト用のタブレット' })
  await page.getByRole('heading', { name: 'テスト用のタブレット' }).waitFor()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'タブレットに入れる', exact: true }).click()
  await page.getByRole('button', { name: '転送予約済み', exact: true }).click()
  const download = { id: 'game-1', received: 1024 ** 3, total: 2 * 1024 ** 3, speed: 8 * 1024 ** 2, state: 'receiving', message: 'ダウンロード中' }
  await updateTablet({ online: true, orders: [], report: { route: 'usb', free: 4 * 1024 ** 3, installed: [], downloads: [download] } })
  await page.getByText('USB 接続', { exact: true }).waitFor()
  await page.getByText(/残り約3分/).waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/08-tablet-center.png' })
  await page.getByRole('button', { name: '一時停止', exact: true }).click()
  await page.getByText('一時停止待ち', { exact: true }).waitFor()
  await updateTablet({
    orders: [],
    onDevice: [{ id: 'game-1', workId: '1', title: 'テストゲーム', played: 1, syncGameId: 'same-install' }],
    report: { route: 'lan', free: 3 * 1024 ** 3, installed: ['same-install'], downloads: [], autoSync: true, pending: ['same-install'], localOnly: [{ title: 'タブレット専用作品' }] },
  })
  await page.getByText('タブレットにある作品 · 2').click()
  await page.locator('.installed').getByText('PC 未連携').waitFor()
  await page.locator('.installed').getByText('タブレットからの送信待ち').waitFor()
  await page.getByText('タブレットから 1 件のセーブの送信を待っています。').waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/09-tablet-collection.png' })
  await page.keyboard.press('Escape')
  await page.getByRole('heading', { name: 'テスト用のタブレット' }).waitFor({ state: 'hidden' })
  await page.getByRole('button', { name: 'タブレットにあり', exact: true }).waitFor()
  await page.evaluate(() => { window.fixture.hold = { message: 'タブレットでプレイ中です。' } })
  await page.getByRole('button', { name: 'プレイ', exact: true }).click()
  await page.getByRole('heading', { name: 'タブレットでプレイ中です。' }).waitFor()
  assert.equal(await page.getByText('この PC のセーブで遊ぶ').count(), 0)
  await page.evaluate(() => { window.fixture.hold = { message: '送信の完了を確認できません。', canOffline: true } })
  await page.getByRole('button', { name: '再確認', exact: true }).click()
  await page.getByRole('button', { name: 'この PC のセーブで遊ぶ', exact: true }).click()
  await page.waitForFunction(() => window.fixture.calls.some(call => call.command === 'launch_work' && call.args.offline))
  await page.evaluate(() => { window.fixture.hold = null })
  await updateTablet(null)
  await help.click()
  await page.getByRole('button', { name: 'インストール状況と履歴', exact: true }).click()
  await center.getByRole('heading', { name: 'インストール履歴' }).waitFor()
  await center.locator('section').filter({ hasText: 'テストゲーム' }).getByText(/完了/).waitFor()
  assert.equal(await center.getByRole('button', { name: '詳細を見る' }).count(), 0)
  await page.screenshot({ animations: 'disabled', path: output + '/08-installation-center.png' })
  await center.getByRole('button', { name: 'テストゲーム', exact: true }).click()
  await center.waitFor({ state: 'hidden' })
  await page.getByRole('button', { name: 'プレイ', exact: true }).waitFor()
  await settings.click()
  await page.getByRole('heading', { name: '設定', exact: true }).waitFor()
  const settingsText = await page.locator('body').innerText()
  for (const removed of ['テーマ', 'システム起動時に自動起動', '通知を表示', '進捗ダイアログをプレビュー', 'extensionmanager']) assert.ok(!settingsText.includes(removed), removed)
  await page.screenshot({ animations: 'disabled', path: output + '/09-settings.png' })
  await page.getByRole('button', { name: 'ヘルプ', exact: true }).click()
  await page.getByRole('heading', { name: 'ヘルプ', exact: true }).waitFor()
  await page.getByText('トラブルシューティング', { exact: true }).click()
  await page.getByRole('link', { name: 'ブラウザ連携の詳細ログ', exact: true }).waitFor()
  const tabIcons = await page.locator('[data-tab-icon]').evaluateAll(icons => {
    const luminance = value => {
      const rgb = value.match(/[\d.]+/g).slice(0, 3).map(Number).map(n => n / 255).map(n => n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4)
      return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
    }
    return icons.map(icon => {
      const style = getComputedStyle(icon)
      const foreground = luminance(style.color)
      const background = luminance(getComputedStyle(icon.parentElement).backgroundColor)
      return { mask: style.maskImage || style.webkitMaskImage, contrast: (Math.max(foreground, background) + 0.05) / (Math.min(foreground, background) + 0.05) }
    })
  })
  assert.equal(tabIcons.length, 3, 'Work, settings and help tabs must have icons')
  for (const icon of tabIcons) {
    assert.ok(icon.mask && icon.mask !== 'none', 'Tab icon CSS must be generated from the route registry')
    assert.ok(icon.contrast >= 3, 'Tab icons must contrast against the actual tab background')
  }
  await page.screenshot({ animations: 'disabled', path: output + '/10-tab-icons.png' })
  // セット購入の一括操作と、別画面へ移動した後の取り消しを検証する。
  await page.evaluate(async () => {
    const parentPack = { storeId: 'set', category: 'digital', subcategory: 'pcgame' }
    window.fixture.works = Array.from({ length: 100 }, (_, i) => ({
      id: 'pack-' + i, title: 'セット作品' + i, isHidden: false,
      dmm: { id: i, storeId: 'item-' + i, category: 'digital', subcategory: 'pcgame', parentPack },
    }))
    const { sidebarWorks } = await import('/src/store/sidebarWorks.ts')
    await sidebarWorks.refetch()
    const { goto } = await import('/node_modules/.vite/deps/@mateothegreat_svelte5-router.js')
    await goto('/works/pack-0?gamename=' + encodeURIComponent('セット作品0'))
  })
  const button = name => page.getByRole('button', { name, exact: true })
  const hiddenToggle = button('非表示')
  const waitHidden = count => page.waitForFunction(n => window.fixture.works.filter(work => work.isHidden).length === n, count, { timeout: 5000 })
  const checkChipContrast = async () => {
    const contrast = await hiddenToggle.evaluate(button => {
      const luminance = color => {
        const rgb = color.match(/[\d.]+/g).slice(0, 3).map(Number).map(n => n / 255).map(n => n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4)
        return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
      }
      const fg = luminance(getComputedStyle(button).color)
      const bg = luminance(getComputedStyle(button).backgroundColor)
      return (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05)
    })
    assert.ok(contrast >= 4.5, '非表示トグルのコントラストが不足しています ' + contrast)
  }
  const rightArrow = button('絞り込みを右にスクロール')
  const leftArrow = button('絞り込みを左にスクロール')
  await rightArrow.waitFor({ timeout: 3000 })
  await leftArrow.waitFor({ state: 'detached' })
  await page.evaluate(async () => {
    const { showSidebar } = await import('/src/store/showSidebar.ts')
    showSidebar.set(false)
  })
  await hiddenToggle.waitFor({ state: 'detached' })
  await page.evaluate(async () => {
    const { showSidebar } = await import('/src/store/showSidebar.ts')
    showSidebar.set(true)
  })
  await rightArrow.click({ timeout: 3000 })
  await leftArrow.waitFor({ timeout: 3000 })
  await rightArrow.waitFor({ timeout: 3000 })
  // 端数が出る表示倍率でも、右端のトグルを矢印で覆わない。
  const filters = page.getByRole('group', { name: '絞り込み条件' })
  for (const zoom of ['1.25', '1.5', '1']) {
    await filters.evaluate((element, zoom) => {
      element.style.zoom = zoom
      element.scrollTo({ left: 0, behavior: 'instant' })
    }, zoom)
    await rightArrow.waitFor({ timeout: 3000 })
    await leftArrow.waitFor({ state: 'detached', timeout: 3000 })
    await filters.evaluate(element => element.scrollTo({ left: element.scrollWidth, behavior: 'instant' }))
    await rightArrow.waitFor({ state: 'detached', timeout: 3000 })
    await leftArrow.waitFor()
    assert.equal(await hiddenToggle.getAttribute('aria-pressed'), 'false')
  }
  await checkChipContrast()
  await optionsButton.click()
  await button('同じセットの100本を非表示にする').waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/11-hide-pack.png' })
  const detailPositions = () => Promise.all([workPositions(), button('プレイ').boundingBox(), optionsButton.boundingBox()])
  const beforePackHide = await detailPositions()
  await button('同じセットの100本を非表示にする').click()
  await waitHidden(100)
  await button('元に戻す').waitFor()
  assert.deepEqual(await detailPositions(), beforePackHide, 'セットを非表示にしても操作ボタンと作品情報を動かさない')
  await hiddenToggle.click()
  await page.getByRole('link', { name: /launcherg icon/i }).click()
  await page.getByRole('heading', { name: '非表示のゲーム' }).waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/12-hidden.png' })
  await button('元に戻す').click()
  await page.getByText('非表示のゲームはありません。', { exact: false }).waitFor()
  await checkChipContrast()
  await leftArrow.waitFor({ state: 'detached', timeout: 3000 })
  await rightArrow.waitFor()
  assert.equal(await hiddenToggle.getAttribute('aria-pressed'), 'true')
  assert.equal(await button('ゲームの表示範囲').count(), 0)
  await hiddenToggle.click()
  await page.getByRole('heading', { name: 'すべてのゲーム' }).waitFor()
  await page.locator('.backface-hidden').getByRole('link', { name: 'セット作品0', exact: true }).click()
  await optionsButton.click()
  const beforeSingleHide = await detailPositions()
  await button('このゲームを非表示にする').click()
  await waitHidden(1)
  await optionsButton.click()
  await button('このゲームの非表示を解除する').waitFor()
  assert.deepEqual(await detailPositions(), beforeSingleHide, '単体を非表示にしても操作ボタンと作品情報を動かさない')
  await button('同じセットの99本を非表示にする').click()
  await waitHidden(100)
  await page.locator('.toastify.on').getByRole('button', { name: '元に戻す' }).click()
  await waitHidden(1)
  await optionsButton.click()
  await button('同じセットの1本の非表示を解除する').click()
  await waitHidden(0)
  await optionsButton.click()
  await button('このゲームを非表示にする').waitFor()
  assert.deepEqual(await detailPositions(), beforeSingleHide, '非表示を解除しても操作ボタンと作品情報を動かさない')
  // ホームの上段・画像比率・起動と絞り込みを実際のコンポーネントで検証する。
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.evaluate(async () => {
    const f = window.fixture
    f.ready = true
    const date = days => new Date(Date.now() - days * 86400000).toISOString().slice(0, 19).replace('T', ' ')
    f.works.forEach((work, i) => {
      work.registeredAt = date(i)
      if (i < 3) work.lastPlayAt = date(i + 2)
      if (i < 8) work.cover = [[16, 9], [3, 4], [1, 1]][i % 3]
    })
    const { sidebarWorks } = await import('/src/store/sidebarWorks.ts')
    await sidebarWorks.refetch()
  })
  await page.getByRole('link', { name: /launcherg icon/i }).click()
  const resume = page.getByRole('region', { name: '続きから遊ぶ' })
  const latest = page.getByRole('region', { name: '最近追加したゲーム' })
  const names = region => region.getByRole('link').evaluateAll(links => links.map(a => a.getAttribute('aria-label')))
  await button('セット作品2をプレイ').waitFor({ timeout: 5000 })
  assert.deepEqual(await names(resume), ['セット作品0', 'セット作品1', 'セット作品2'])
  assert.deepEqual(await names(latest), [3, 4, 5, 6, 7].map(i => 'セット作品' + i))
  const sizes = await resume.getByRole('link').evaluateAll(links => links.map(a => [a.clientWidth, a.clientHeight]))
  assert.deepEqual(sizes, [[256, 144], [108, 144], [144, 144]])
  await button('セット作品1をプレイ').click()
  await resume.getByRole('link').first().and(page.getByRole('link', { name: 'セット作品1', exact: true })).waitFor({ timeout: 5000 })
  assert.equal(new URL(page.url()).pathname, '/')
  await page.evaluate(() => { window.fixture.launchFailed = true })
  await button('セット作品2をプレイ').click()
  await page.getByText('ゲームを起動できませんでした', { exact: false }).first().waitFor({ timeout: 5000 })
  assert.deepEqual(await names(resume), ['セット作品1', 'セット作品0', 'セット作品2'])
  await page.setViewportSize({ width: 800, height: 600 })
  await page.waitForFunction(() => document.querySelectorAll('section[aria-label="続きから遊ぶ"] a').length === 2)
  assert.equal((await names(latest)).length, 2)
  await page.getByPlaceholder('Filter by title, brand and more').fill('セット作品')
  await resume.waitFor({ state: 'detached' })
  assert.equal(await latest.count(), 0)
  await page.getByPlaceholder('Filter by title, brand and more').fill('')
  await resume.waitFor()
  await button('DMM').click()
  await resume.waitFor({ state: 'detached' })
  assert.equal(await latest.count(), 0)
  await button('DMM').click()
  await resume.waitFor()
  await page.locator('.i-material-symbols-sort-rounded').click()
  await page.getByText('最後に起動した年', { exact: true }).click()
  const scroller = page.locator('.backface-hidden').locator('..')
  await page.waitForFunction(() => document.querySelector('.backface-hidden').parentElement.scrollTop > 140, null, { timeout: 3000 })
  const scrollBefore = await scroller.evaluate(el => el.scrollTop)
  await page.locator('.backface-hidden a').first().click()
  await optionsButton.waitFor()
  await page.getByRole('link', { name: /launcherg icon/i }).click()
  await resume.waitFor()
  await page.waitForFunction(() => document.querySelector('.backface-hidden').clientHeight > 0)
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  assert.equal(await scroller.evaluate(el => el.scrollTop), scrollBefore, '作品からホームに戻ったときに元の位置を復元する')
  const history = page.locator('button[title="プレイ記録"]')
  const toggle = page.getByRole('switch', { name: 'プレイ時間を自動で記録する' })
  await history.click()
  await toggle.waitFor()
  assert.equal(await toggle.isChecked(), false)
  await page.waitForFunction(() => !document.querySelector('.toastify'))
  await page.screenshot({ animations: 'disabled', path: output + '/13-recording-off.png' })
  await page.evaluate(async () => {
    const f = window.fixture
    const { dateKey } = await import('/src/lib/playHistory.ts')
    const d = new Date()
    f.records = Array.from({ length: 22 }, (_, i) => ({
      workId: f.works[i % 5].id, day: dateKey(new Date(d.getFullYear(), d.getMonth() - 1, 26 - i)),
      seconds: [7200, 5700, 4500, 2100, 1500, 10800, 3300][i % 7],
      session: String(i), started: true, active: false, legacy: false, first: '19:00:00', last: '22:00:00',
    }))
  })
  await toggle.click()
  await toggle.waitFor({ state: 'detached' })
  await button('前の月').click()
  await button('ほか1本を表示').waitFor({ timeout: 5000 })
  const area = page.locator('.history')
  assert.ok(await area.evaluate(el => el.scrollWidth <= el.clientWidth))
  await page.screenshot({ animations: 'disabled', path: output + '/14-records-small.png' })
  await page.setViewportSize({ width: 1280, height: 940 })
  await area.locator('img').first().waitFor({ state: 'detached' })
  await page.screenshot({ animations: 'disabled', path: output + '/15-records-month.png' })
  await area.getByRole('button', { name: /月26日.*2時間$/ }).click()
  await page.getByText('中断 1時間', { exact: true }).waitFor()
  await button('月全体に戻る').click()
  await button('ほか1本を表示').click()
  assert.equal(await area.locator('.rank').count(), 5)
  await area.locator('.rank').first().click()
  await area.getByText('起動回数').waitFor()
  await button('全作品へ').click()
  await area.getByRole('button', { name: '累計', exact: true }).click()
  await area.locator('.bars button').first().click()
  assert.equal(await area.locator('.bars button').count(), 12)
  await area.locator('.bars button:has(span)').first().click()
  await area.locator('.rank').first().click()
  await area.getByRole('link', { name: '作品詳細' }).click()
  await page.getByRole('button', { name: /自分の記録.*累計/ }).click()
  await button('全作品へ').waitFor()
  await settings.click()
  await toggle.waitFor()
  assert.equal(await toggle.isChecked(), true)
  await toggle.click()
  await page.waitForFunction(() => !window.fixture.recording)
  await history.click()
  await toggle.waitFor()
  await area.getByText('プレイ履歴', { exact: true }).waitFor()
  // 表紙の取得を段階ごとに止め、初回表示から元画像への切り替えまで配置が動かないことを検証する。
  for (const [id, width, height] of [['wide', 400, 300], ['tall', 400, 560], ['unknown', null, null]]) {
    const thumbnail = Promise.withResolvers()
    const original = Promise.withResolvers()
    const respond = (route, w, h) => route.fulfill({
      contentType: 'image/svg+xml',
      body: `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"></svg>`,
    })
    await page.route(`http://asset.localhost/${id}-thumb`, async route => {
      await thumbnail.promise
      await respond(route, 400, height ?? 300)
    })
    await page.route(`http://asset.localhost/${id}-original`, async route => {
      await original.promise
      await respond(route, 800, height ? height * 2 : 600)
    })
    await page.evaluate(async ({ id, width, height }) => {
      window.fixture.works.push({ id, title: id, thumbnail: { path: id + '-thumb', width, height } })
      window.fixture.originalImage = () => new Promise(resolve => {
        window.fixture.releaseOriginal = () => resolve(id + '-original')
      })
      const { goto } = await import('/node_modules/.vite/deps/@mateothegreat_svelte5-router.js')
      await goto('/works/' + id + '?gamename=' + id)
    }, { id, width, height })
    const cover = page.locator(`img[alt="${id}"]`)
    await cover.waitFor({ state: 'attached' })
    const positions = () => Promise.all([cover.boundingBox(), page.getByRole('button', { name: 'メモ', exact: true }).boundingBox()])
    const before = await positions()
    thumbnail.resolve()
    await page.waitForFunction(id => document.querySelector('img[alt="' + id + '"]').naturalWidth === 400, id)
    const preview = await positions()
    await page.evaluate(() => window.fixture.releaseOriginal())
    await page.waitForFunction(id => document.querySelector('img[alt="' + id + '"]').src.endsWith('-original'), id)
    const pending = await positions()
    original.resolve()
    await page.waitForFunction(id => document.querySelector('img[alt="' + id + '"]').naturalWidth === 800, id)
    const after = await positions()
    assert.ok(before[0]?.height > 0 && before[1])
    assert.deepEqual(preview, before, id + ' サムネイル表示で配置を変えない')
    assert.deepEqual(pending, before, id + ' 元画像の読み込み中も配置を変えない')
    assert.deepEqual(after, before, id + ' 元画像表示で配置を変えない')
  }
  console.log('PASS: 作品詳細の初回表示から元画像への切り替えまで表紙と操作ボタンの位置を維持')
  const workTab = id => page.locator('.group:has([data-tab-icon])').getByText(id, { exact: true })
  const checkWork = async id => {
    await page.locator('[aria-current="page"]').getByText(id, { exact: true }).waitFor({ timeout: 5000 })
    await page.locator(`img[alt="${id}"]`).waitFor({ timeout: 5000 })
    assert.equal(new URL(page.url()).pathname, '/works/' + id)
  }
  const cdp = await context.newCDPSession(page)
  const sideButton = async button => {
    const event = { x: 600, y: 300, button, clickCount: 1 }
    await cdp.send('Input.dispatchMouseEvent', { ...event, type: 'mousePressed', buttons: button === 'back' ? 8 : 16 })
    await cdp.send('Input.dispatchMouseEvent', { ...event, type: 'mouseReleased', buttons: 0 })
  }
  await workTab('wide').click()
  await workTab('tall').click()
  await workTab('tall').click()
  await sideButton('back')
  await checkWork('wide')
  await workTab('wide').click()
  await sideButton('forward')
  await checkWork('tall')
  await page.keyboard.press('Alt+ArrowLeft')
  await checkWork('wide')
  await page.keyboard.press('Alt+ArrowRight')
  await checkWork('tall')
  await page.locator('body').dispatchEvent('keydown', { key: 'BrowserBack' })
  await checkWork('wide')
  await page.locator('body').dispatchEvent('keydown', { key: 'BrowserForward' })
  await checkWork('tall')
  // 旧版で同じタブが連続して記録された状態を再現する。
  await page.evaluate(() => {
    for (let i = 0; i < 12; i++)
      window.history.pushState({}, '', window.location.href)
  })
  await workTab('unknown').click()
  await sideButton('back')
  await checkWork('tall')
  await sideButton('back')
  await checkWork('wide')
  await sideButton('forward')
  await checkWork('tall')
  await sideButton('forward')
  await checkWork('unknown')
  await sideButton('forward')
  await checkWork('unknown')
  console.log('PASS: タブの再選択で履歴を重複させず、マウスの戻る・進むとAlt＋左右で作品とタブが一緒に切り替わる')
  await page.evaluate(async () => {
    const moduleUrl = path => performance.getEntriesByType('resource').find(entry => new URL(entry.name).pathname === path)?.name ?? path
    const { ratingProfile } = await import(moduleUrl('/src/lib/data/queries/ratings.ts'))
    const { workList } = await import(moduleUrl('/src/lib/data/queries/workList.ts'))
    const { dateKey } = await import('/src/lib/playHistory.ts')
    const now = new Date()
    const day = dateKey(new Date(now.getFullYear(), now.getMonth() - 1, 7))
    const brand = '春 & 夏'
    const works = Array.from({ length: 45 }, (_, index) => ({
      id: 'rec-' + index, title: '候補' + index, brandname: brand, erogamescapeId: index + 100,
    }))
    window.fixture.works = works
    workList.update(() => works)
    ratingProfile.set({
      username: 'test', updated: Date.now(), writersIncomplete: false,
      ratings: [95, 90, 40].map((score, i) => ({
        id: i + 1, title: '評価済み' + i, score, median: 70, brand: i === 2 ? '秋' : brand,
        writers: i === 2 ? [] : [10], date: i === 2 ? '2020-01-01' : day, comment: ['余韻が残る作品でした。', '音楽が印象的。', 'また遊びたい。'][i],
      })),
      writers: [{ id: 10, name: '脚本家', games: works.map(w => w.erogamescapeId) }],
    })
  })
  await page.getByRole('link', { name: /launcherg icon/i }).click()
  await page.getByRole('button', { name: 'すべて見る', exact: true }).click()
  const reasonDialog = page.getByRole('dialog')
  const gallery = page.locator('.scroller:has(nav[aria-label="おすすめの表示方法"])')
  const reasonButton = gallery.locator('article button.reason').last()
  await reasonButton.scrollIntoViewIfNeeded()
  await reasonButton.click()
  const brandReason = reasonDialog.getByTitle('春 & 夏のおすすめを見る')
  await brandReason.waitFor()
  const scrollTop = () => gallery.evaluate(el => el.scrollTop)
  const originalTop = await scrollTop()
  assert.ok(originalTop > 0)
  await brandReason.click()
  const filter = page.getByLabel('おすすめ理由で絞り込む')
  await filter.waitFor()
  assert.equal(await filter.inputValue(), 'brand:春 & 夏')
  await sideButton('back')
  await brandReason.waitFor()
  assert.equal(await scrollTop(), originalTop)
  await sideButton('back')
  await reasonDialog.waitFor({ state: 'hidden' })
  assert.equal(await scrollTop(), originalTop)
  await sideButton('forward')
  await brandReason.waitFor()
  await sideButton('forward')
  await filter.waitFor()
  assert.equal(await filter.inputValue(), 'brand:春 & 夏')
  await sideButton('back')
  await brandReason.waitFor()
  await page.keyboard.press('Escape')
  await page.waitForURL('**/recommendations')
  assert.equal(await scrollTop(), originalTop)
  await sideButton('back')
  await page.waitForURL(origin + '/')
  await page.getByRole('button', { name: 'すべて見る', exact: true }).click()
  await page.getByRole('button', { name: 'ブランド別', exact: true }).click()
  await filter.waitFor()
  await reasonButton.scrollIntoViewIfNeeded()
  const topBeforeSwitch = await scrollTop()
  await gallery.locator('article a').last().click()
  await page.waitForURL('**/works/**')
  await sideButton('back')
  await filter.waitFor()
  assert.equal(await scrollTop(), topBeforeSwitch, '作品詳細から戻ったときに絞り込みと位置を復元する')
  await settings.click()
  await page.locator('.group:has([data-tab-icon])').getByText('おすすめ', { exact: true }).click()
  await filter.waitFor()
  assert.equal(await scrollTop(), topBeforeSwitch)
  assert.equal(await page.locator('.group:has([data-tab-icon])').getByText('おすすめ', { exact: true }).count(), 1)
  console.log('PASS: 理由別の一覧から戻ると、元のダイアログと一覧のスクロール位置を復元')
  const httpRequests = () => page.evaluate(() => window.fixture.calls.filter(c => c.command.startsWith('plugin:http|')).length)
  const beforeCalendar = await httpRequests()
  await history.click()
  await area.getByRole('button', { name: '月', exact: true }).click()
  await button('今月').click()
  await button('前の月').click()
  await area.getByRole('button', { name: /月7日 0分 感想2件/ }).click()
  const posts = area.getByRole('region', { name: '批評空間の一言感想' })
  await posts.getByText('余韻が残る作品でした。').waitFor()
  assert.equal(await posts.locator('article').count(), 2)
  assert.equal(await posts.getByText('95点').count(), 1)
  assert.equal(await area.locator('.empty').count(), 0)
  await page.screenshot({ animations: 'disabled', path: output + '/16-calendar-reviews.png' })
  await page.setViewportSize({ width: 800, height: 600 })
  await area.getByLabel('感想の投稿日に移動').selectOption('2020-01-01')
  await posts.getByText('また遊びたい。').waitFor()
  await area.getByText('2020年1月', { exact: true }).waitFor()
  assert.ok(await area.evaluate(el => el.scrollWidth <= el.clientWidth))
  assert.equal(await httpRequests(), beforeCalendar, 'カレンダーの表示や日付の移動で批評空間へ再接続しない')
  await page.screenshot({ animations: 'disabled', path: output + '/17-calendar-reviews-small.png' })
  console.log('PASS: 記録オフの日も保存済みの感想を日付別に表示し、過去の投稿日へ移動できる')
  await cdp.detach()
  assert.deepEqual(errors, [])
  console.log('PASS タブレットの初回登録、作品の予約、進捗、端末内一覧、未送信セーブ、二重起動とオフライン起動')
  console.log('PASS: プレイ記録の初期オフ、設定連動、期間と日付、作品別集計と詳細、タブ復元')
  console.log('PASS: ホームの表示件数、表紙の縦横比、直接起動、絞り込み、並び替えとスクロール復元')
  console.log('PASS: empty library → unified add → one shared extension setup → both stores; install destination → waiting → progress → failure/retry → playable; implemented settings only; all tab icons rendered with sufficient contrast')
  console.log('Screenshots: ' + output)
}
catch (error) {
  await page.screenshot({ animations: 'disabled', path: output + '/failure.png' })
  console.error('Page errors:', errors)
  console.error('Body:', await page.locator('body').innerText())
  console.error('Last calls:', await page.evaluate(() => window.fixture?.calls.slice(-15)))
  throw error
}
finally { await browser.close(); await vite?.close() }
// UnoCSS's filesystem watcher can outlive Vite.close() on Windows. All assertions
// and browser cleanup have completed; terminate this standalone test process.
process.exit(0)
