import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'

const dest = new URL('../src-tauri/icons/', import.meta.url)
await mkdir(dest, { recursive: true })
const svg = await readFile(new URL('../public/mark.svg', import.meta.url), 'utf8')
const icon = svg
  .replace('viewBox="0 0 48 48"', 'viewBox="-5 -5 58 58"')
  .replace('<defs>', '<rect x="-5" y="-5" width="58" height="58" rx="13" fill="#fff5dd"/><defs>')
// Tauri decodes the first ICO entry as its fallback window icon. Windows
// selects the closest frame for the taskbar and caption at the current DPI.
const sizes = [128, 16, 20, 24, 28, 30, 32, 36, 40, 42, 48, 56, 60, 64, 72, 80, 96, 256]
const images = await Promise.all(
  sizes.map((size) => sharp(Buffer.from(icon), { density: 1024 }).resize(size, size).png().toBuffer()),
)
const header = Buffer.alloc(6 + 16 * sizes.length)
header.writeUInt16LE(1, 2)
header.writeUInt16LE(sizes.length, 4)
let offset = header.length
for (const [i, size] of sizes.entries()) {
  const pos = 6 + i * 16
  header[pos] = header[pos + 1] = size & 255
  header.writeUInt16LE(1, pos + 4)
  header.writeUInt16LE(32, pos + 6)
  header.writeUInt32LE(images[i].length, pos + 8)
  header.writeUInt32LE(offset, pos + 12)
  offset += images[i].length
  if (size === 32 || size === 128 || size === 256) {
    await writeFile(new URL(size === 256 ? 'icon.png' : size + 'x' + size + '.png', dest), images[i])
  }
}
await writeFile(new URL('icon.ico', dest), Buffer.concat([header, ...images]))
const glyph =
  '<svg viewBox="0 0 32 32" xmlns="http://www.w3.org/2000/svg"><g fill="none" stroke="COLOR" stroke-width="2.6" stroke-linecap="round"><path d="M2 21h28M6 27h20M7 20a9 9 0 0 1 18 0M16 3v3M5 7l2 2M27 7l-2 2"/></g></svg>'
for (const theme of ['dark', 'light']) {
  const data = glyph.replace('COLOR', theme === 'dark' ? '#fffaf2' : '#22232a')
  await sharp(Buffer.from(data), { density: 640 })
    .resize(32, 32)
    .png()
    .toFile(fileURLToPath(new URL('tray-' + theme + '.png', dest)))
}
