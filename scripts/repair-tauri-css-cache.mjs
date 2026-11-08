import { existsSync, readdirSync, readFileSync, unlinkSync } from 'node:fs'
import path from 'node:path'
import { brotliDecompressSync } from 'node:zlib'

// Tauri reuses compressed assets solely by filename. An interrupted build can
// leave an incomplete file that otherwise gets silently embedded on the next run.
export function repairTauriCssCache(targetDir) {
  const buildDir = path.join(targetDir, 'release', 'build')
  if (!existsSync(buildDir))
    return 0
  let removed = 0
  for (const entry of readdirSync(buildDir, { withFileTypes: true })) {
    if (!entry.isDirectory() || !entry.name.startsWith('launcherg-'))
      continue
    const assets = path.join(buildDir, entry.name, 'out', 'tauri-codegen-assets')
    if (!existsSync(assets))
      continue
    for (const asset of readdirSync(assets, { withFileTypes: true })) {
      if (!asset.isFile() || !asset.name.endsWith('.css'))
        continue
      const file = path.join(assets, asset.name)
      const bytes = readFileSync(file)
      try {
        brotliDecompressSync(bytes)
      }
      catch {
        unlinkSync(file)
        removed++
      }
    }
  }
  return removed
}
