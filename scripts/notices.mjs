// Collect dependency notices from the installed, locked local source trees.
// No third-party code is evaluated here.
import { execFileSync } from 'node:child_process'
import { dirname, join, isAbsolute } from 'node:path'
import { fileURLToPath } from 'node:url'
import { readFileSync, readdirSync, existsSync, writeFileSync, statSync } from 'node:fs'

const root = fileURLToPath(new URL('..', import.meta.url))
const cargo = JSON.parse(
  execFileSync(
    'cargo',
    [
      'metadata',
      '--format-version',
      '1',
      '--locked',
      '--offline',
      '--manifest-path',
      'src-tauri/Cargo.toml',
      '--filter-platform',
      'x86_64-pc-windows-msvc',
    ],
    { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 },
  ),
)
const graph = new Map(cargo.resolve.nodes.map((n) => [n.id, n]))
const packages = []
const seen = new Set()
function visit(id) {
  if (seen.has(id)) return
  seen.add(id)
  for (const dep of graph.get(id).deps) if (dep.dep_kinds.some((d) => !d.kind)) visit(dep.pkg)
}
visit(cargo.resolve.root)
for (const p of cargo.packages) {
  if (!p.source || !seen.has(p.id)) continue
  packages.push({
    key: p.name + ' ' + p.version,
    dir: dirname(p.manifest_path),
    license: p.license,
    extra: p.license_file,
    link: 'https://crates.io/crates/' + p.name + '/' + p.version,
    source: 'https://crates.io/api/v1/crates/' + p.name + '/' + p.version + '/download',
    authors: p.authors
      ?.map((s) => s.replace(/<.*?>/g, '').trim())
      .filter(Boolean)
      .join(', '),
  })
}
const lock = JSON.parse(readFileSync(join(root, 'package-lock.json'), 'utf8'))
for (const [folder, meta] of Object.entries(lock.packages)) {
  if (!folder || meta.dev) continue
  const dir = join(root, folder)
  const p = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'))
  if (p.version !== meta.version) throw Error('Run npm ci before collecting notices')
  packages.push({
    key: p.name + ' ' + p.version,
    dir,
    license: p.license,
    link: 'https://www.npmjs.com/package/' + p.name + '/v/' + p.version,
  })
}
packages.sort((a, b) => a.key.localeCompare(b.key, 'en'))
const texts = new Map()
const fallback = []
const lines = [
  'Raymere • Third-party software notices',
  'Windows x64 runtime dependencies, icons and fonts. Each retains its own terms.',
  'For unmodified MPL-2.0 crates, download the exact source archives at the links below.',
  'Icons include Lucide. Manrope is distributed under the SIL Open Font License 1.1.',
  'Twinkle Tray project reference: https://github.com/xanderfrangos/twinkle-tray',
  'This is an independent implementation. No Twinkle Tray binaries are included.',
  '',
]
for (const p of packages) {
  const files = readdirSync(p.dir).filter((n) =>
    /^(licen[cs]e|unlicense|copying|notice|copyright)/i.test(n),
  )
  if (p.extra) files.push(p.extra)
  // These subcrates publish their license at the workspace root. Use the
  // corresponding source distribution or the local, versioned copy.
  if (p.key.startsWith('webview2-com')) files.push(join(root, 'docs/licenses/WebView2-rs-MIT.txt'))
  if (p.key.startsWith('unic-')) files.push(join(root, 'docs/licenses/UNIC-MIT.txt'))
  if (p.key.startsWith('alloc-stdlib '))
    files.push(join(packages.find((x) => x.key.startsWith('alloc-no-stdlib ')).dir, 'LICENSE'))
  if (p.key.startsWith('selectors '))
    files.push(join(packages.find((x) => x.key.startsWith('cssparser ')).dir, 'LICENSE'))
  const refs = new Set()
  // Neither npm tarball ships LICENSE. Both declare MIT and name Rich Harris as author.
  // Keep their attributed MIT text separate from this project's copyright.
  if (['locate-character 3.0.0', 'is-reference 3.0.3'].includes(p.key) && p.license === 'MIT')
    files.push(join(root, 'docs/licenses/Rich-Harris-MIT.txt'))
  for (const name of files.sort()) {
    const path = isAbsolute(name) ? name : join(p.dir, name)
    if (!existsSync(path) || !statSync(path).isFile()) continue
    const text = readFileSync(path, 'utf8').replaceAll('\r\n', '\n').trim()
    if (!text || text.includes('\0')) continue
    if (!texts.has(text)) texts.set(text, texts.size + 1)
    refs.add(texts.get(text))
  }
  if (!refs.size) fallback.push(p.key + ' ' + p.license)
  lines.push(
    p.key +
      '  |  ' +
      (p.license || 'See included terms') +
      '  |  ' +
      [...refs].map((id) => '[' + id + ']').join(' '),
    p.link,
  )
  if (p.license === 'MPL-2.0') lines.push('Source archive (MPL-2.0): ' + p.source)
  if ((!refs.size || p.key.startsWith('unic-') || p.key.startsWith('selectors ')) && p.authors)
    lines.push('Contributors: ' + p.authors)
  lines.push('')
}
for (const [body, id] of texts)
  lines.push('================== [' + id + '] ==================', body, '')
const text = lines.join('\n')
const output = join(root, 'src-tauri', 'THIRD-PARTY.txt')
if (fallback.length) throw Error('Missing license texts for ' + fallback.join(', '))
if (process.argv.includes('--check')) {
  if (readFileSync(output, 'utf8').replaceAll('\r\n', '\n') !== text)
    throw Error('Outdated THIRD-PARTY.txt. Run npm run notices and review the diff.')
} else writeFileSync(output, text)
console.log(
  packages.length +
    ' packages, ' +
    texts.size +
    ' distinct notices, ' +
    Buffer.byteLength(text) +
    ' bytes.',
)
