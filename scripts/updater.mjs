import { createHash, createPublicKey, verify } from 'node:crypto'

function parts(version) {
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version))
    throw new Error('Expected a stable x.y.z version')
  return version.split('.').map(Number)
}

// Tauri CLI emits a base64-encoded Minisign signature. Verify both the ZIP
// and its signed filename so a valid archive for an older tag cannot be published.
export function verifyArchive(archive, manifest, pubkey) {
  const lines = encoded => Buffer.from(encoded, 'base64').toString('utf8').trim().split(/\r?\n/)
  const key = Buffer.from(lines(pubkey)[1], 'base64')
  const [, encoded, comment, trusted] = lines(manifest.signature)
  const signature = Buffer.from(encoded, 'base64')
  if (key.length !== 42 || signature.length !== 74 || signature.toString('ascii', 0, 2) !== 'ED'
    || !signature.subarray(2, 10).equals(key.subarray(2, 10)))
    throw new Error('Unexpected updater signature or key ID')
  const publicKey = createPublicKey({
    format: 'jwk', key: { kty: 'OKP', crv: 'Ed25519', x: key.subarray(10).toString('base64url') },
  })
  const bytes = signature.subarray(10)
  const digest = createHash('blake2b512').update(archive).digest()
  if (!verify(null, digest, publicKey, bytes))
    throw new Error('Invalid updater archive signature')
  const text = comment.slice('trusted comment: '.length)
  const filename = new URL(manifest.url).pathname.split('/').pop()
  if (!comment.startsWith('trusted comment: ') || !text.split('\t').includes('file:' + filename)
    || !verify(null, Buffer.concat([bytes, Buffer.from(text)]), publicKey, Buffer.from(trusted, 'base64')))
    throw new Error('Invalid signed updater filename')
}

export function isNewer(version, previous) {
  const current = parts(previous)
  for (const [i, value] of parts(version).entries()) {
    if (value !== current[i])
      return value > current[i]
  }
  return false
}

export function createManifest(version, notes, signature, published) {
  parts(version)
  if (!notes?.trim() || !signature?.trim())
    throw new Error('Missing release notes or signature')
  const url = 'https://github.com/ryoha000/launcherg/releases/download/' + version + '/Launcherg_' + version + '_x64_ja-JP.msi.zip'
  return {
    version, notes, pub_date: new Date(published).toISOString(),
    url, signature, platforms: { 'windows-x86_64': { url, signature } },
  }
}
