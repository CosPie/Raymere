import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { resolve, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const cwd = resolve(fileURLToPath(new URL('..', import.meta.url)))
const home = homedir()
// Keep file!() and panic locations useful without publishing local build paths.
// rustc matches the last applicable prefix first. Preserve spaces in path names.
const flags = []
for (const [folder, label] of [
  [home, '/home/builder'],
  [process.env.CARGO_HOME || join(home, '.cargo'), '/cargo'],
  [process.env.RUSTUP_HOME || join(home, '.rustup'), '/rustup'],
  [cwd, '/raymere'],
]) {
  const path = resolve(folder)
  for (const prefix of new Set([path, path.replaceAll('\\', '/')])) {
    flags.push('--remap-path-prefix=' + prefix + '=' + label)
  }
}
flags.push('-C', 'link-arg=/PDBALTPATH:%_PDB%')
const result = spawnSync(
  process.execPath,
  [join(cwd, 'node_modules/@tauri-apps/cli/tauri.js'), 'build', '--', '--locked'],
  { cwd, stdio: 'inherit', env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') } },
)
if (result.error) throw result.error
process.exitCode = result.status ?? 1
