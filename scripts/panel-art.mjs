// The native panel and the Svelte controls use the same illustrations.
// Rasterize once when the art changes. No JavaScript, SVG parsing or network
// needed at runtime. Sprite indices live in quick/renderer.rs.
import { fileURLToPath } from 'node:url'
import { readFile } from 'node:fs/promises'
import sharp from 'sharp'

const root = new URL('../', import.meta.url)
const scenes = await readFile(new URL('src/ui/SceneArt.svelte', root), 'utf8')
const sceneNodes = scenes.split(/{(?:#if|:else if|:else)[^}]*}/).slice(1)
sceneNodes[5] = sceneNodes[5].split('{/if}')[0]
const artwork = []
const icons = [
  'settings',
  'x',
  'chevron-down',
  'chevron-up',
  'sun-dim',
  'sun',
  'panel-top-open',
  'chevron-right',
  'link-2-off',
  'link-2',
  'rotate-cw',
  'power',
  ...new Array(6).fill(null),
  'contrast',
  'volume-2',
  'clock-3',
  'settings-2',
  'sun-medium',
  'plus',
]
const colors = [
  ['#cc7418', '#427e70', '#496fa1', '#7962a2', '#ed753d', '#b65365'],
  ['#f9b668', '#80c8b8', '#89b7ed', '#b59adf', '#ff995d', '#e89bab'],
]
const svg = (size, color, body) =>
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' +
  size +
  ' ' +
  size +
  '" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round" stroke="' +
  (size === 24 ? color : 'none') +
  '">' +
  body.replaceAll('currentColor', color) +
  '</svg>'

for (let theme = 0; theme < 2; theme++) {
  const name = theme ? 'night' : 'day'
  const input = fileURLToPath(new URL('public/art/' + name + '-small.webp', root))
  const hero = await sharp(input).resize(768, 196, { fit: 'cover' }).png().toBuffer()
  artwork.push({ input: hero, left: 0, top: theme * 196 })
  for (const [id, name] of icons.entries()) {
    let data
    if (name) {
      const file = await readFile(
        new URL('node_modules/@lucide/svelte/dist/icons/' + name + '.svelte', root),
        'utf8',
      )
      const nodes = JSON.parse(file.match(/const iconNode = (.*);/)[1])
      const paths = nodes
        .map(
          ([tag, attrs]) =>
            '<' +
            tag +
            ' ' +
            Object.entries(attrs)
              .map(([key, value]) => key + '="' + value + '"')
              .join(' ') +
            '/>',
        )
        .join('')
      const c = id < 2 ? (theme ? '#fff4e3' : '#3c3026') : theme ? '#bbc5cf' : '#595f68'
      data = svg(24, c, paths)
    } else {
      data = svg(36, colors[theme][id - 12], sceneNodes[id - 12])
    }
    const image = await sharp(Buffer.from(data), { density: 640 }).resize(62, 62).png().toBuffer()
    artwork.push({
      input: image,
      left: (id % 12) * 64 + 1,
      top: 393 + theme * 128 + Math.floor(id / 12) * 64,
    })
  }
}

// The native panel samples these rows directly from its existing atlas.
for (let i = 0; i < 8; i++) {
  const file = fileURLToPath(new URL('public/art/screens/' + i + '.webp', root))
  const input = await sharp(file).resize(192, 108).png().toBuffer()
  artwork.push({ input, left: (i % 4) * 192, top: 648 + Math.floor(i / 4) * 108 })
}

await sharp({ create: { width: 768, height: 864, channels: 4, background: '#00000000' } })
  .composite(artwork)
  .png({ compressionLevel: 9 })
  .toFile(fileURLToPath(new URL('src-tauri/icons/panel.png', root)))
