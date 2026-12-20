// Offline checks for the first public commit and the staged Windows binaries.
// Report only filenames and categories. Never echo a matched value into CI logs.
import { execFileSync } from 'node:child_process'
import { readFileSync, lstatSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'

const root = fileURLToPath(new URL('..', import.meta.url))
process.chdir(root)
const read = (path) => readFileSync(path, 'utf8')
const json = (path) => JSON.parse(read(path))
const version = json('package.json').version
const lock = json('package-lock.json')
if (
  !/^\d+\.\d+\.\d+$/.test(version) ||
  [
    lock.version,
    lock.packages[''].version,
    json('src-tauri/tauri.conf.json').version,
    read('src-tauri/Cargo.toml').match(/^version = "([^"]+)"/m)?.[1],
    read('src-tauri/Cargo.lock').match(/^name = "raymere"\r?\nversion = "([^"]+)"/m)?.[1],
  ].some((v) => v !== version)
)
  throw Error('Inconsistent release versions')
for (const name of ['README.md', 'README.zh-CN.md']) {
  const body = read(name)
  const suffix = name === 'README.md' ? '' : '-zh-CN'
  for (const scene of ['header', 'tray']) {
    const gif = 'docs/images/raymere-' + scene + suffix + '.gif'
    if (
      !body.split('\n').some((line) => line.includes('![') && line.includes('](' + gif + ')')) ||
      !((await sharp(gif).metadata()).pages >= 2)
    )
      throw Error('Missing animated preview in ' + name)
  }
  if (!body.includes('Raymere_' + version + '_x64-setup.exe'))
    throw Error('Stale installer name in ' + name)
}
const patterns = [
  ['home directory', /[a-z]:[\\/]+users[\\/]+[^\\/\s]+[\\/]/i],
  ['private key', /-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY-----/],
  [
    'access token',
    /(?:github_pat_[\w]{40,}|gh[pousr]_[\w]{30,}|(?:AKIA|ASIA)[A-Z0-9]{16}|sk-(?:proj-)?[\w-]{32,}|npm_[a-zA-Z0-9]{36})/,
  ],
  ['credentials in URL', /https?:\/\/[^\s/:@]+:[^\s/@]+@/i],
]
const localPaths = [resolve(root), homedir(), process.env.CARGO_HOME]
  .filter(Boolean)
  .flatMap((p) => [p, p.replaceAll('\\', '/'), p.replaceAll('\\', '\\\\')])
  .map((p) => p.toLowerCase())
function inspect(file) {
  const bytes = readFileSync(file)
  for (const text of [
    bytes.toString('utf8'),
    bytes.toString('utf16le'),
    bytes.subarray(1).toString('utf16le'),
  ]) {
    const normalized = text.toLowerCase()
    if (localPaths.some((path) => normalized.includes(path))) throw Error('Local path in ' + file)
    for (const [kind, pattern] of patterns) if (pattern.test(text)) throw Error(kind + ' in ' + file)
  }
}
const inputs = process.argv.slice(2)
if (inputs.length) {
  if (inputs[0] === '--nsis') {
    inputs.shift()
    // Tauri patches the bundle marker while generating the NSIS installer.
    const portable = readFileSync(inputs[0])
    const installed = readFileSync(inputs[1])
    const marker = '__TAURI_BUNDLE_TYPE_VAR_'
    const offset = portable.indexOf(marker + 'UNK')
    if (offset !== -1) portable.write('NSS', offset + marker.length, 'ascii')
    if (!portable.equals(installed))
      throw Error('Installer and portable executables differ. Rebuild both together.')
  }
  for (const file of inputs) inspect(file)
  console.log('Scanned ' + inputs.length + ' release files')
} else {
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).split('\0').filter(Boolean)
  const files = git('ls-files', '-z', '--cached', '--others', '--exclude-standard')
  const privateFile =
    /(^|\/)(\.env(?:\..*)?|\.npmrc|\.git|\.work|node_modules|artifacts|target|dist|id_(?:rsa|ed25519)|(?:settings|display-art|display-anchors|levels|Raymere|LumaTray|映昼|映晝)\.json)(\/|$)|\.(?:log|local|bak|dmp|new|key|pfx|p12|pem|pdb|exe|zip)$/i
  for (const file of files) {
    if (privateFile.test(file) || !lstatSync(file).isFile())
      throw Error('Unexpected source input ' + file)
    inspect(file)
    if (/\.(?:webp|png|jpe?g|gif)$/i.test(file)) {
      const { exif, xmp, iptc, comments } = await sharp(file).metadata()
      if (exif || xmp || iptc || comments?.length) throw Error('Review image metadata in ' + file)
    }
  }
  // Vite copies even ignored files from public/ into the executable.
  for (const entry of readdirSync('public', { recursive: true, withFileTypes: true })) {
    if (entry.isDirectory()) continue
    const path = resolve(entry.parentPath, entry.name).slice(root.length).replaceAll('\\', '/')
    if (!files.includes(path)) throw Error('Unlisted public asset ' + path)
  }
  console.log('Checked ' + files.length + ' source files for Raymere ' + version)
}
