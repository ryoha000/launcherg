import assert from 'node:assert/strict'
import test from 'node:test'
import { createManifest, isNewer, verifyArchive } from '../updater.mjs'

// Tauri CLI のテスト専用鍵で署名した固定データ。秘密鍵は不要。
const archive = Buffer.from('Windows update test')
const pubkey = 'dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDE2QUIxN0QzQTE1Mjg1NDQKUldSRWhWS2gweGVyRm5qL2FKQm1lbFBjaitUZUl4WGdYWUtVQTBoRDZxOHMwUFdFQ29FVHBqSlkK'
const signature = 'dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVSRWhWS2gweGVyRmkyaVlKVDlGT1BWVlppV2pNTzF3VWJzNCtyZU82ZzJlTXdVZHE1RGtaN21pNGpKcm5TUXNtalJiTHZ4aENiRzZYZ005TjBpcUlTVGhSY2lUdVd5QUFRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4MzA5OTUzCWZpbGU6TGF1bmNoZXJnXzEuMi4zX3g2NF9qYS1KUC5tc2kuemlwCitsYUJDNlhwVjdHc2xuZTZNam9pN3QwNlNNdWJ2ME5kTjl4OE9lS1ZVbExrN3poU3N1eTVCZEdvdGtDU3FHUGdtVm40ZDdCWXNLV2lHUGtOSWpGdUF3PT0K'
const create = version => createManifest(version, '更新内容', signature, '2026-01-01T00:00:00Z')

test('新しい正式版だけを配信し、再実行や古いタグで巻き戻さない', () => {
  assert.equal(isNewer('0.4.3', '0.3.3'), true)
  assert.equal(isNewer('0.4.10', '0.4.9'), true)
  assert.equal(isNewer('0.4.3', '0.4.3'), false)
  assert.equal(isNewer('0.3.9', '0.4.0'), false)
  for (const version of ['0.4.3-beta', 'v0.4.3', '0.4', '01.2.3'])
    assert.throws(() => isNewer(version, '0.3.3'))
})

test('旧版と新版に同じ署名付きの Windows ZIP を案内する', () => {
  const manifest = create('1.2.3')
  assert.equal(manifest.url, 'https://github.com/ryoha000/launcherg/releases/download/1.2.3/Launcherg_1.2.3_x64_ja-JP.msi.zip')
  assert.deepEqual(manifest.platforms['windows-x86_64'], { url: manifest.url, signature })
  assert.equal(manifest.pub_date, '2026-01-01T00:00:00.000Z')
  assert.throws(() => createManifest('1.2.3', '更新内容', '', manifest.pub_date))
  verifyArchive(archive, manifest, pubkey)
})

test('破損した ZIP や異なるバージョンの署名では配信しない', () => {
  assert.throws(() => verifyArchive(Buffer.from('broken'), create('1.2.3'), pubkey), /archive signature/)
  assert.throws(() => verifyArchive(archive, create('1.2.4'), pubkey), /filename/)
  const manifest = create('1.2.4')
  const forged = Buffer.from(signature, 'base64').toString().replace('1.2.3', '1.2.4')
  manifest.signature = Buffer.from(forged).toString('base64')
  assert.throws(() => verifyArchive(archive, manifest, pubkey), /filename/)
})
