import { readFileSync, writeFileSync } from 'node:fs'
import { createManifest, isNewer, verifyArchive } from './updater.mjs'

const json = path => JSON.parse(readFileSync(path, 'utf8'))
const { release } = json(process.env.GITHUB_EVENT_PATH)
const version = release.tag_name
if (release.draft || release.prerelease || !release.published_at)
  throw new Error('Expected a published stable release')
if (!isNewer(version, json('.tauri-updater.json').version)) {
  console.log('The feed already serves this version or a newer one.')
  process.exit(0)
}

// Fetch the public URLs without credentials, exactly as installed clients will.
async function download(url) {
  const response = await fetch(url, { signal: AbortSignal.timeout(120_000) })
  if (!response.ok)
    throw new Error('Release asset unavailable: ' + url + ' (' + response.status + ')')
  return response
}

const base = 'https://github.com/ryoha000/launcherg/releases/download/' + version + '/'
const candidate = await (await download(base + 'updater.json')).json()
const manifest = createManifest(version, candidate.notes, candidate.signature, release.published_at)
if (candidate.version !== version || candidate.url !== manifest.url)
  throw new Error('Updater metadata does not match the published release')
const archive = Buffer.from(await (await download(manifest.url)).arrayBuffer())
const { pubkey } = json('src-tauri/tauri.conf.json').plugins.updater
verifyArchive(archive, manifest, pubkey)
writeFileSync('.tauri-updater.json', JSON.stringify(manifest, null, 2) + '\n')
