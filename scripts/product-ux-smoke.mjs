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
    activity: { connected: false, downloadDirectory: 'C:\\Users\\Player\\Games\\downloaded_games', jobs: [], syncs: [] },
  };
  mockIPC(async (command, args) => {
    const f = window.fixture; f.calls.push({ command, args });
    switch (command) {
      case 'get_integration_activity': return structuredClone(f.activity);
      case 'get_storage_settings': return structuredClone(f.settings);
      case 'set_storage_settings': f.settings = args.settings; return structuredClone(f.settings);
      case 'get_work_details_all': return structuredClone(f.works);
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
  await page.evaluate(async () => {
    window.fixture.works = [{ id: 'work-1', title: 'テストゲーム', dlsite: { id: 1, storeId: 'RJ1', category: 'maniax' } }]
    const { sidebarWorks } = await import('/src/store/sidebarWorks.ts')
    await sidebarWorks.refetch()
    const { goto } = await import('/node_modules/.vite/deps/@mateothegreat_svelte5-router.js')
    await goto('/works/work-1?gamename=' + encodeURIComponent('テストゲーム'))
  })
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
  await page.getByText('ダウンロードの開始を待っています', { exact: true }).waitFor()
  await page.getByRole('button', { name: 'ブラウザの設定を確認', exact: true }).click()
  await page.getByRole('heading', { name: 'ブラウザの設定', exact: true }).waitFor()
  await page.locator('[data-modal-header]').getByRole('button', { name: '戻る', exact: true }).click()
  await page.getByRole('heading', { name: 'ゲームを追加', exact: true }).waitFor()
  await page.getByRole('button', { name: 'Close modal', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
  await page.evaluate(() => {
    window.fixture.activity.jobs = [{ id: 'job-1', store: 'DLsite', storeId: 'RJ1', phase: 'downloading', completed: 1, expected: 3, receivedBytes: 50, totalBytes: 100, error: '', updatedAt: Date.now(), connected: true, retryRequested: false }]
  })
  await refresh()
  await page.getByText('ダウンロード中', { exact: true }).waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/06-downloading.png' })
  await page.evaluate(() => {
    window.fixture.activity.jobs[0].phase = 'blocked'
    window.fixture.activity.jobs[0].receivedBytes = 100
    window.fixture.activity.jobs[0].error = 'game.part1.exe\nあまりダウンロードされていないファイルとして、ブラウザが確認を求めています。'
  })
  await refresh()
  await page.getByText('ブラウザでダウンロードが保留されています', { exact: true }).waitFor()
  assert.equal(await page.getByRole('progressbar').count(), 0, 'A browser hold must not appear as a completed progress bar')
  assert.equal(await page.getByRole('button', { name: 'ブラウザで保留中', exact: true }).isDisabled(), true)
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
  await page.getByRole('button', { name: '再試行', exact: true }).click()
  await page.getByText('再試行を受け付けました', { exact: true }).waitFor()
  assert.ok(await page.evaluate(() => window.fixture.calls.some(c => c.command === 'retry_installation' && c.args.jobId === 'job-1')))
  await page.screenshot({ animations: 'disabled', path: output + '/07-retry.png' })
  await page.evaluate(() => { window.fixture.activity.jobs[0].phase = 'ready'; window.fixture.activity.jobs[0].error = ''; window.fixture.activity.jobs[0].retryRequested = false; window.fixture.ready = true })
  await refresh()
  await page.getByRole('button', { name: 'プレイ', exact: true }).waitFor()
  await page.getByRole('button', { name: /^インストール状況/ }).click()
  await page.getByText('インストール完了', { exact: true }).last().waitFor()
  await page.screenshot({ animations: 'disabled', path: output + '/08-installation-center.png' })
  await page.getByRole('button', { name: 'Close modal', exact: true }).click()
  await page.getByRole('button', { name: 'Close modal', exact: true }).waitFor({ state: 'hidden' })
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
