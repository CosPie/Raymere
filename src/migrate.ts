// Read-only adapter for Twinkle Tray 1.x settings.json. Never execute
// shortcuts, copy opaque fields or associate a monitor by screen index.
import type { Device, Monitor, Settings } from './types'

type Json = Record<string, unknown>
const object = (value: unknown): Json =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Json) : {}
const numeric = (v: unknown) =>
  typeof v === 'number' ? v : typeof v === 'string' && /^\d{1,3}(?:\.\d+)?$/.test(v) ? Number(v) : NaN
export function displayKey(str: string) {
  return str
    .trim()
    .replace(/^\\\\\?\\/, '')
    .split('#{')[0]
    .replaceAll('#', '\\')
    .toUpperCase()
    .replace(/_\d+$/, '')
}
function instance(str: string) {
  return displayKey(str).split('\\').at(-1)!
}

// Sample the old piecewise-linear curve at our five control points.
// A plateau would make the inverse ambiguous, so reject it rather than
// silently changing the range specified by the user.
export function curveFromLegacy(doc: unknown) {
  const record = object(doc)
  if (!('min' in record || 'max' in record || Array.isArray(record.calibration))) return
  const min = numeric(record.min ?? 0),
    max = numeric(record.max ?? 100)
  if (!(min >= 0 && max <= 100 && min < max)) return
  const knots = new Map([
    [0, min],
    [100, max],
  ])
  const list = record.calibration ?? []
  if (!Array.isArray(list) || list.length > 1024) return
  for (const item of list) {
    const pair = object(item)
    const x = numeric(pair.input),
      y = numeric(pair.output)
    if (!(x >= 0 && x <= 100 && y >= 0 && y <= 100)) return
    if (knots.has(x) && knots.get(x) !== y) {
      if (!((x === 0 && min === 0) || (x === 100 && max === 100))) return
    }
    knots.set(x, y)
  }
  const points = [...knots].sort((a, b) => a[0] - b[0])
  if (points.some((p, i) => i > 0 && p[1] <= points[i - 1][1])) return
  const curve = [0, 25, 50, 75, 100].map((x) => {
    const right = points.findIndex(([at]) => at >= x)
    const [x1, y1] = points[right]
    if (x1 === x) return Math.round(y1)
    const [x0, y0] = points[right - 1]
    return Math.round(y0 + ((y1 - y0) * (x - x0)) / (x1 - x0))
  })
  return curve.some((y, i) => i > 0 && y <= curve[i - 1]) ? undefined : curve
}

type DevicePatch = {
  id: string
  title: string
  patch: Partial<Monitor>
  invalid: boolean
  selected: boolean
}
export type Migration = {
  devices: DevicePatch[]
  general: Partial<Pick<Settings, 'wheel' | 'step' | 'theme' | 'linked' | 'invertScroll'>>
  useGeneral: boolean
}

export function legacy(doc: unknown, devices: Pick<Device, 'id' | 'name'>[]): Migration | undefined {
  const data = object(doc)
  if (
    'schema' in data ||
    typeof data.settingsVer !== 'string' ||
    !data.settingsVer.startsWith('v1.') ||
    !['names', 'order', 'hideDisplays', 'remaps', 'scrollShortcut'].some((k) => k in data)
  )
    return
  const general: Migration['general'] = {}
  if (data.theme === 'light' || data.theme === 'dark' || data.theme === 'default')
    general.theme = data.theme === 'default' ? 'system' : data.theme
  if (typeof data.linkedLevelsActive === 'boolean') general.linked = data.linkedLevelsActive
  if (typeof data.scrollShortcut === 'boolean') general.wheel = data.scrollShortcut
  if (typeof data.invertScroll === 'boolean') general.invertScroll = data.invertScroll
  const amount = numeric(data.scrollShortcutAmount)
  if (Number.isInteger(amount) && amount >= 1 && amount <= 25) general.step = amount
  const index = (doc: unknown) =>
    new Map(Object.entries(object(doc)).map(([key, value]) => [displayKey(key), value]))
  const names = index(data.names),
    curves = index(data.remaps),
    hidden = index(data.hideDisplays)
  const ordered = new Map<string, number>()
  if (Array.isArray(data.order))
    for (const item of data.order) {
      const { id, order } = object(item)
      const n = numeric(order)
      if (typeof id === 'string' && Number.isInteger(n) && n >= 0 && n < 1024)
        ordered.set(displayKey(id), n + 1)
    }
  const matched: DevicePatch[] = []
  for (const d of devices) {
    const key = displayKey(d.id)
    if (!key || devices.filter((item) => displayKey(item.id) === key).length !== 1) continue
    const patch: Partial<Monitor> = {}
    const name = names.get(key)
    if (
      typeof name === 'string' &&
      name.trim() &&
      Array.from(name).length <= 64 &&
      !/\p{Cc}/u.test(name)
    )
      patch.name = name.trim()
    if (ordered.has(key)) patch.order = ordered.get(key)
    const canUseShortId = devices.filter((item) => instance(item.id) === instance(d.id)).length === 1
    const hide = hidden.get(key) ?? (canUseShortId ? hidden.get(instance(d.id)) : undefined)
    if (typeof hide === 'boolean') patch.hidden = hide
    const sameName = devices.filter((item) => item.name.toUpperCase() === d.name.toUpperCase())
    const prev = curves.get(key) ?? (sameName.length === 1 ? curves.get(displayKey(d.name)) : undefined)
    const curve = curveFromLegacy(prev)
    const invalid = prev !== undefined && !curve
    if (curve) patch.curve = curve
    if (Object.keys(patch).length || invalid)
      matched.push({
        id: d.id,
        title: sameName.length > 1 ? sameName.indexOf(d) + 1 + ' · ' + d.name : d.name,
        patch,
        invalid,
        selected: !!Object.keys(patch).length,
      })
  }
  return { devices: matched, general, useGeneral: !!Object.keys(general).length }
}
