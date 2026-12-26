import { cpSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { createManifest, verifyArchive } from './updater.mjs'

const { version, plugins } = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'))
const source = 'src-tauri/target/release/bundle/msi'
const files = readdirSync(source).filter(file => file.includes('_' + version + '_') && /\.msi(\.zip)?(\.sig)?$/.test(file))
if (!files.some(file => file.endsWith('.msi')))
  throw new Error('No MSI installer found')
const updater = files.find(file => file.endsWith('.msi.zip'))
const requireSignature = process.argv.includes('--require-signature')
if (requireSignature && (!updater || !files.includes(updater + '.sig')))
  throw new Error('Signed updater archive is missing')
mkdirSync('release-artifacts', { recursive: true })
if (updater && files.includes(updater + '.sig')) {
  const signature = readFileSync(path.join(source, updater + '.sig'), 'utf8').trim()
  const notes = readFileSync('docs/releases/' + version + '.md', 'utf8').split(/\r?\n\r?\n/)[1]?.trim()
  const manifest = createManifest(version, notes, signature, new Date().toISOString())
  if (!manifest.url.endsWith('/' + updater))
    throw new Error('Unexpected updater filename: ' + updater)
  if (requireSignature)
    verifyArchive(readFileSync(path.join(source, updater)), manifest, plugins.updater.pubkey)
  writeFileSync('release-artifacts/updater.json', JSON.stringify(manifest, null, 2) + '\n')
}
for (const file of files)
  cpSync(path.join(source, file), path.join('release-artifacts', file))
console.log('Collected: ' + files.join(', '))
