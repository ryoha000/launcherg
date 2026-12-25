// UI-only contract tests. Native IPC is mocked; real browser/host checks live in automatic-sync-smoke.mjs.
import { chromium } from '../browser-extension/node_modules/playwright/index.mjs'
import { mkdirSync } from 'node:fs'
import assert from 'node:assert/strict'
import { createServer } from 'vite'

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
            null, null, null, null,
          ];
        })),
        icons: [],
        thumbnails: [],
      };
      case 'get_work_details_by_work_id': return structuredClone(f.works.find(w => w.id === args.workId));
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
  return route.fulfill({ contentType: 'text/html', body: `<html lang="ja"><head><meta charset="utf-8"></head><body><div id="app"></div><script type="module">${bootstrap}</script></body></html>` })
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
  // ゲーム一覧を狭い幅で読み込み、画面を広げるとカードの幅も再計算される。
  await page.setViewportSize({ width: 560, height: 600 })
  await page.evaluate(async () => {
    window.fixture.works = [{ id: 'work-1', title: 'テストゲーム', dlsite: { id: 1, storeId: 'RJ1', category: 'maniax' } }]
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
  const workPositions = () => Promise.all([
    page.getByRole('button', { name: 'メモ', exact: true }).boundingBox().then(box => box?.y),
    page.getByText('作品情報', { exact: true }).boundingBox(),
  ])
  const initialPositions = await workPositions()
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
  const statusButton = page.getByRole('button', { name: '状況を見る', exact: true })
  await page.locator('.toastify').filter({ hasText: '「テストゲーム」のダウンロード開始を待っています' }).waitFor()
  assert.deepEqual(await workPositions(), initialPositions, 'ダウンロード待ちでもメモと作品情報の位置を維持する')
  assert.equal(await page.getByText('ダウンロードの開始を待っています', { exact: true }).count(), 0)
  await statusButton.click()
  await page.getByText('ダウンロードの開始を待っています', { exact: true }).waitFor()
  await page.getByRole('button', { name: 'ブラウザの設定を確認', exact: true }).click()
  await page.getByRole('heading', { name: 'ブラウザの設定', exact: true }).waitFor()
  await page.locator('[data-modal-header]').getByRole('button', { name: '戻る', exact: true }).click()
  await page.getByRole('heading', { name: 'ゲームを追加', exact: true }).waitFor()
  await page.getByRole('dialog').filter({ has: page.getByRole('heading', { name: 'ゲームを追加', exact: true }) }).getByRole('button', { name: 'Close modal' }).click()
  const center = page.getByRole('dialog').filter({ has: page.getByRole('heading', { name: 'インストール状況', exact: true }) })
  await center.getByRole('button', { name: 'Close modal' }).click()
  await center.waitFor({ state: 'hidden' })
  await page.evaluate(() => {
    window.fixture.activity.jobs.unshift({ id: 'job-1', store: 'DLsite', storeId: 'RJ1', phase: 'downloading', completed: 0, expected: 4, receivedBytes: 0, totalBytes: 0, error: '', updatedAt: Date.now(), connected: true, retryRequested: false })
  })
  await refresh()
  await page.locator('.toastify').filter({ hasText: '「テストゲーム」をダウンロードしています' }).waitFor()
  assert.deepEqual(await workPositions(), initialPositions)
  await statusButton.click()
  const downloadLabel = center.getByText('ダウンロード中', { exact: true })
  await downloadLabel.waitFor()
  const ring = center.getByRole('progressbar', { name: 'ダウンロードの進み具合' })
  const labelPosition = () => downloadLabel.evaluate(label => [label.offsetLeft, label.offsetTop])
  const initialLabelPosition = await labelPosition()
  assert.equal(await ring.count(), 0, '総容量が分かるまでは割合を表示しない')
  for (const [receivedBytes, completed] of [[5, 0], [55, 2]]) {
    await page.evaluate(update => Object.assign(window.fixture.activity.jobs[0], update), { receivedBytes, completed, totalBytes: 100 })
    await refresh()
    await ring.and(center.locator(`[aria-valuenow="${receivedBytes}"]`)).waitFor()
    assert.equal((await ring.textContent()).trim(), receivedBytes + '%')
    await center.getByText(`${completed} / 4 ファイル完了`, { exact: true }).waitFor()
    assert.deepEqual(await labelPosition(), initialLabelPosition, '割合が判明したときも桁が増えたときもラベルを動かさない')
  }
  await page.screenshot({ animations: 'disabled', path: output + '/06-downloading.png' })
  const centerHeader = center.locator('[data-modal-header]')
  const centerHeaderPosition = await centerHeader.boundingBox()
  await page.evaluate(() => {
    window.fixture.activity.jobs[0].phase = 'blocked'
    window.fixture.activity.jobs[0].receivedBytes = 100
    window.fixture.activity.jobs[0].error = 'game.part1.exe\nあまりダウンロードされていないファイルとして、ブラウザが確認を求めています。'
  })
  await refresh()
  await page.getByText('ブラウザでダウンロードが保留されています', { exact: true }).waitFor()
  assert.deepEqual(await centerHeader.boundingBox(), centerHeaderPosition, '保留理由が表示されても状況画面の見出しと閉じるボタンを動かさない')
  assert.equal(await page.getByRole('progressbar').count(), 0, 'A browser hold must not appear as a completed progress bar')
  assert.equal(await page.getByRole('button', { name: '再試行', exact: true }).count(), 0, 'A security hold must be resolved in the browser')
  await page.setViewportSize({ width: 800, height: 600 })
  await page.getByText('ダウンロードに使ったブラウザでCtrl+Jを押し、表示された案内を確認してください。', { exact: true }).scrollIntoViewIfNeeded()
  await page.screenshot({ animations: 'disabled', path: output + '/06-browser-hold-small.png' })
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.evaluate(() => { window.fixture.activity.jobs[0].phase = 'downloading'; window.fixture.activity.jobs[0].error = '' })
  await refresh()
  await page.getByText('ブラウザでダウンロードの完了を確認しています', { exact: true }).waitFor()
  assert.equal(await page.getByRole('progressbar').count(), 0, 'Received bytes alone must not imply browser completion')
  await page.evaluate(() => { window.fixture.activity.jobs[0].receivedBytes = 50 })
  await refresh()
  await page.getByText('ダウンロード中', { exact: true }).waitFor()
  await page.evaluate(() => { window.fixture.activity.jobs[0].phase = 'failed'; window.fixture.activity.jobs[0].error = '保存先の空き容量が不足しています。' })
  await refresh()
  await page.locator('.toastify').filter({ hasText: '「テストゲーム」のインストールに失敗しました' }).waitFor()
  await center.getByRole('button', { name: 'Close modal' }).click()
  await center.waitFor({ state: 'hidden' })
  assert.deepEqual(await workPositions(), initialPositions, '失敗時も作品詳細のレイアウトを維持する')
  await statusButton.click()
  await page.getByRole('button', { name: '再試行', exact: true }).click()
  await page.getByText('再試行を受け付けました', { exact: true }).waitFor()
  assert.ok(await page.evaluate(() => window.fixture.calls.some(c => c.command === 'retry_installation' && c.args.jobId === 'job-1')))
  await page.screenshot({ animations: 'disabled', path: output + '/07-retry.png' })
  await center.getByRole('button', { name: 'Close modal' }).click()
  await center.waitFor({ state: 'hidden' })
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
  assert.equal(await page.getByText('インストール完了', { exact: true }).count(), 0)
  await page.getByRole('button', { name: /^インストール状況/ }).click()
  await center.locator('section').filter({ hasText: 'テストゲーム' }).getByText('インストール完了', { exact: true }).waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/08-installation-center.png' })
  await page.getByRole('button', { name: 'Close modal', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
  await readyToast.waitFor({ state: 'detached' })
  assert.deepEqual(await workPositions(), initialPositions, '通知が消えても作品詳細を動かさない')
  await page.getByRole('button', { name: 'Open Settings', exact: true }).click()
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
  await page.getByRole('heading', { name: 'ゲーム一覧' }).waitFor()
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
  assert.deepEqual(errors, [])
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
