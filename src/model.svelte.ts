import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import languages from './i18n/languages.json'
import type { Language } from './types'
import { tick } from 'svelte'
import {
  defaults,
  defaultMonitor,
  LIGHT,
  type Settings,
  type Bootstrap,
  type Snapshot,
  type Device,
  type Automation,
  type Page,
  type Preset,
  type Levels,
  type SceneIcon,
  type Reading,
} from './types'

export const native = isTauri()
export const win = native ? getCurrentWindow() : null
export const query = new URLSearchParams(location.search)
export const panel = native ? win?.label === 'panel' : query.has('panel')
export const ui = $state({
  ready: false,
  error: '',
  page: 'home' as Page,
  selected: '',
  demo: !native,
  snapshot: { devices: [], scanning: true, generation: 0, revision: 0 } as Snapshot,
  cfg: defaults(),
  autostart: false,
  automation: { pausedUntil: 0, manualUntil: 0, profile: '', idle: false, times: [] } as Automation,
  toast: '',
  toastError: false,
  message: '',
  pinned: false,
  switchingHdr: '',
  editing: null as Preset | null,
  confirm: null as { title: string; body: string; label: string; run: () => void } | null,
  keyboard: false,
  now: Date.now(),
  maximized: false,
})
type Dictionary = Record<string, string>
const packs = import.meta.glob<Dictionary>(['./i18n/*.json', '!./i18n/languages.json'], {
  import: 'default',
})
let translations = $state.raw<Partial<Record<Language, Dictionary>>>({})
export function isLanguage(value: string | null): value is Language {
  return value !== null && Object.hasOwn(languages, value)
}
export async function loadLanguage(lang: Language) {
  if (lang === 'zh' || lang === 'en' || translations[lang]) return
  const dictionary = await packs['./i18n/' + lang + '.json']()
  translations = { ...translations, [lang]: dictionary }
}
let selection = 0
export async function selectLanguage(lang: Language) {
  const request = ++selection
  try {
    await loadLanguage(lang)
    if (request === selection) await change((s) => (s.language = lang))
  } catch (error) {
    fail(error)
  }
}
export const appName = () =>
  ui.cfg.language === 'zh' ? '映昼' : ui.cfg.language === 'zh-TW' ? '映晝' : 'Raymere'
export function t(zh: string, en: string, value?: string | number) {
  const lang = ui.cfg.language
  const text = lang === 'zh' ? zh : lang === 'en' ? en : (translations[lang]?.[en] ?? en)
  return value === undefined ? text : text.replace('{value}', () => String(value))
}
export const copy = <T>(data: T): T => JSON.parse(JSON.stringify(data))
export const clamp = (n: number, min = 0, max = 100) => Math.max(min, Math.min(max, Math.round(n)))
export const percent = (r: Reading) =>
  r.max > r.min ? clamp(((r.value - r.min) * 100) / (r.max - r.min)) : 0
export const mon = (id: string) => ui.cfg.monitors[id] ?? defaultMonitor()
export const artworkFor = (d: Device) => {
  const selected = ui.cfg.monitors[d.id]?.artwork
  return selected !== undefined && Number.isInteger(selected) && selected >= 0 && selected < 8
    ? selected
    : d.artwork
}
export const displayName = (d: Device) => {
  const name = mon(d.id).name || d.name
  const matches = ui.snapshot.devices.filter((dev) => (mon(dev.id).name || dev.name) === name)
  if (matches.length < 2) return name
  return matches.findIndex((dev) => dev.id === d.id) + 1 + ' · ' + name
}
export const label = (icon: SceneIcon) =>
  ({
    focus: t('明亮', 'Bright'),
    read: t('阅读', 'Reading'),
    cinema: t('观影', 'Cinema'),
    night: t('夜间', 'Night'),
    dawn: t('晨光', 'Morning'),
    custom: t('自定义', 'Custom'),
  })[icon]
export const sceneName = (preset: Preset) => preset.name || label(preset.icon)
export const sorted = () => [...ui.snapshot.devices].sort((a, b) => mon(a.id).order - mon(b.id).order)
export const visible = () => sorted().filter((d) => !mon(d.id).hidden)
export const active = () => visible().filter((d) => d.brightness !== null)
export const levels = (): Levels => Object.fromEntries(active().map((d) => [d.id, d.brightness!]))
export const mean = (values: Levels) =>
  Math.round(Object.values(values).reduce((a, b) => a + b, 0) / (Object.keys(values).length || 1))
export const clock = (m: number) =>
  [Math.floor(m / 60), m % 60].map((n) => String(n).padStart(2, '0')).join(':')
export const hour = (seconds: number) => {
  const date = new Date(seconds * 1000)
  return clock(date.getHours() * 60 + date.getMinutes())
}
export const paused = () => ui.automation.pausedUntil > Math.floor(ui.now / 1000)
export const manual = () => ui.automation.manualUntil > Math.floor(ui.now / 1000)
export const errorText = (raw: unknown) => {
  const e = raw instanceof Error ? raw.message : String(raw)
  const [key, ...rest] = e.split(' ')
  const dictionary: Record<string, string> = {
    'settings.general': t('配置版本或参数无效', 'Unsupported configuration or value'),
    'settings.monitor': t('检查校准曲线和 VCP 编号', 'Check the calibration curve and VCP code'),
    'settings.preset': t('检查场景名称和亮度', 'Check scene names and levels'),
    'settings.schedule': t(
      '请检查时间是否重复、经纬度是否有效',
      'Check duplicate times and coordinates',
    ),
    'settings.shortcut': t('请检查是否存在重复快捷键', 'Check for duplicate shortcuts'),
    'settings.idle': t('空闲时间应为 1–720 分钟', 'Enter an idle duration of 1–720 minutes'),
    'settings.profile': t('应用名需以 .exe 结尾，且不能重复', 'Use unique app names ending in .exe'),
    'shortcut.invalid': t('快捷键无效，请包含修饰键', 'Use a shortcut with a modifier'),
    'shortcut.conflict': t('快捷键已被占用', 'Shortcut already in use'),
    'hdr.blocked': t('当前连接或系统策略受限', 'Limited by connection or policy'),
    'hdr.failed': t('Windows 无法切换 HDR', 'Windows could not switch HDR'),
    'hdr.unconfirmed': t(
      '未确认切换结果，请检查 Windows 显示设置',
      'Check Windows display settings to confirm the HDR state',
    ),
    'device.changed': t(
      '显示器已重新检测，请核对设备后重试',
      'Displays changed. Check the target and try again.',
    ),
    'device.none': t('没有可调节的显示器，请重新检测', 'No compatible display. Scan again.'),
    'device.timeout': t('显示器响应超时，请重新检测', 'Monitor timed out. Scan again.'),
    'device.ddc': t('此显示器没有可用的 DDC/CI 通道', 'This display has no DDC/CI channel'),
    'device.sdr': t('未检测到 HDR 下的 SDR 亮度控制', 'No SDR brightness control available in HDR'),
    'preset.missing': t('场景不存在，请先创建场景', 'No scene found. Create a scene first.'),
    'device.ambiguous': t('设备 ID 匹配多块屏幕', 'More than one display matches this ID'),
    'value.range': t('数值超出设备范围', 'Value outside the display range'),
    'preview.only': t('预览模式不会修改系统设置', 'Preview does not change system settings'),
    'settings.load': t('配置读取失败，已使用默认值', 'Could not load preferences. Using defaults.'),
  }
  return dictionary[key] ? [dictionary[key], ...rest].join(' ') : e
}
let timer: ReturnType<typeof setTimeout>
export function notify(text: string, error = false) {
  clearTimeout(timer)
  ui.toast = text
  ui.toastError = error
  timer = setTimeout(
    () => {
      ui.toast = ''
    },
    error ? 4800 : 2100,
  )
}
export function fail(e: unknown) {
  notify(errorText(e), true)
}
export function ask(title: string, body: string, button: string, run: () => void) {
  ui.confirm = { title, body, label: button, run }
}

let buffer: Levels = {}
const inflight = new Map<string, number>()
let counter = 0,
  frame = 0
let saving = 0,
  confirmed = defaults()
let writes = Promise.resolve()
const pendingControls = new Map<string, number>()
let controlBuffer = new Map<string, { id: string; feature: number; value: number }>()
let controlFrame = 0
function accept(snapshot: Snapshot) {
  if (snapshot.generation < ui.snapshot.generation || snapshot.revision < ui.snapshot.revision) return
  if (snapshot.generation !== ui.snapshot.generation) {
    // Commands for the retired handles must not mask a freshly detected device.
    buffer = {}
    controlBuffer.clear()
    inflight.clear()
    pendingControls.clear()
    dragStart = undefined
    ratio = undefined
    dragging.clear()
    deferredReading = false
  }
  for (const device of snapshot.devices) {
    const old = ui.snapshot.devices.find((d) => d.id === device.id)
    if (!old) continue
    if (device.interrupted) {
      delete buffer[device.id]
      dragging.delete(device.id)
      inflight.delete(device.id)
      for (const [key, job] of controlBuffer) if (job.id === device.id) controlBuffer.delete(key)
      continue
    }
    if (
      dragging.has(device.id) &&
      !device.pending[LIGHT] &&
      device.brightness !== old.brightness &&
      !(device.id in buffer)
    )
      deferredReading = true
    if (device.id in buffer || inflight.has(device.id) || dragging.has(device.id))
      device.brightness = old.brightness
    for (const code of Object.keys(device.values).map(Number)) {
      const key = device.id + ':' + code
      if (
        old.values[code] &&
        (controlBuffer.has(key) || pendingControls.has(key) || (device.pending[code] && code !== LIGHT))
      ) {
        device.values[code] = copy(old.values[code])
      }
    }
  }
  ui.snapshot = snapshot
}

export async function start() {
  let state: Bootstrap
  if (native) {
    await Promise.all([
      listen<Snapshot>('monitors', (e) => accept(e.payload)),
      listen<Settings>('settings', (e) => {
        if (e.payload.linked !== ui.cfg.linked || e.payload.relative !== ui.cfg.relative)
          ratio = undefined
        confirmed = e.payload
        if (!saving) ui.cfg = e.payload
      }),
      listen<Automation>('automation', (e) => {
        ui.now = Date.now()
        ui.automation = e.payload
      }),
      listen<string>('failure', (e) => fail(e.payload)),
      listen<Page>('navigate', (e) => {
        ui.page = e.payload
      }),
      listen<string>('display-selected', (e) => {
        ui.selected = e.payload
      }),
      listen('panel-opened', () => {
        ui.now = Date.now()
        ui.toast = ''
        ui.confirm = null
        ui.editing = null
      }),
    ])
    state = await invoke<Bootstrap>('initial')
  } else {
    const { preview } = await import('./preview')
    state = preview()
    if (query.get('theme') === 'dark') state.settings.theme = 'dark'
    if (query.get('theme') === 'light') state.settings.theme = 'light'
    const lang = query.get('lang')
    if (isLanguage(lang)) state.settings.language = lang
    if (query.has('page')) state.page = query.get('page') as Page
  }
  await loadLanguage(state.settings.language)
  confirmed = copy(state.settings)
  ui.cfg = state.settings
  ui.automation = state.automation
  ui.demo = state.demo
  ui.autostart = state.autostart
  ui.page = state.page
  ui.selected = state.selection ?? ''
  ui.message = state.warning ? errorText(state.warning) : ''
  accept(state.snapshot)
  // Install the initial palette before mounting the controls so no color
  // transition runs from the opposite theme during the first frame.
  await tick()
  ui.ready = true
  await tick()
  if (native) {
    const height = document.querySelector('.flyout')?.getBoundingClientRect().height ?? 0
    await invoke('window_ready', { height })
  }
}

export function change(update: (cfg: Settings) => void): Promise<boolean> {
  const next = copy(ui.cfg)
  update(next)
  if (next.linked !== ui.cfg.linked || next.relative !== ui.cfg.relative) ratio = undefined
  if (!native && next.language !== ui.cfg.language) {
    query.set('lang', next.language)
    history.replaceState(null, '', '?' + query.toString())
  }
  ui.cfg = next
  if (!native) {
    ui.automation.times = next.schedule.points.map((p) => p.minute)
    return Promise.resolve(true)
  }
  saving++
  let ok = false
  writes = writes.then(async () => {
    try {
      await invoke('save', { settings: next })
      confirmed = next
      ok = true
    } catch (e) {
      fail(e)
    } finally {
      if (!--saving) ui.cfg = copy(confirmed)
    }
  })
  return writes.then(() => ok)
}

export function updateMonitor(id: string, update: (m: ReturnType<typeof defaultMonitor>) => void) {
  return change((cfg) => {
    const value = cfg.monitors[id] ?? defaultMonitor()
    update(value)
    cfg.monitors[id] = value
  })
}

export async function run(command: string, args: Record<string, unknown> = {}) {
  if (!native) {
    fail('preview.only')
    return false
  }
  try {
    await invoke(command, args)
    return true
  } catch (e) {
    fail(e)
    return false
  }
}
export function hdrAction(d: Device) {
  return d.hdr ? t('关闭 HDR', 'Disable HDR') : t('开启 HDR', 'Enable HDR')
}
export function hdrBusy(d: Device) {
  return ui.demo || !!ui.switchingHdr || ui.snapshot.scanning || !!Object.keys(d.pending).length
}
export function requestHdr(d: Device) {
  if (!d.hdrSwitchable || d.hdrLimited || hdrBusy(d)) return
  const { id, hdr } = d
  const generation = ui.snapshot.generation
  const action = hdrAction(d)
  ask(
    action + ' · ' + displayName(d),
    t(
      '此屏可能短暂黑屏。切换后会重新检测显示器。',
      'This display may go black briefly. Displays will be detected again.',
    ),
    action,
    async () => {
      const current = ui.snapshot.devices.find((item) => item.id === id)
      if (
        generation !== ui.snapshot.generation ||
        !current ||
        current.hdr !== hdr ||
        !current.hdrSwitchable ||
        current.hdrLimited ||
        hdrBusy(current)
      )
        return fail('device.changed')
      ui.switchingHdr = id
      try {
        await run('set_hdr', { id, enabled: !hdr, generation })
      } finally {
        ui.switchingHdr = ''
      }
    },
  )
}

export async function go(page: Page, id?: string) {
  if (id) ui.selected = id
  if (panel) {
    if (native) await run('open', { page, id: id ?? null })
    else {
      const params = new URLSearchParams(location.search)
      params.delete('panel')
      params.set('page', page)
      location.search = params.toString()
    }
    return
  }
  ui.page = page
  ui.toast = ''
  document.querySelector('.workspace')?.scrollTo(0, 0)
}
export async function closeWindow() {
  flush()
  flushControls()
  await writes
  if (!native) {
    if (panel) return go('home')
    notify(t('桌面版关闭窗口后常驻托盘', 'The desktop app stays in the tray'))
  } else if (panel) await run('dismiss')
  else await win?.close()
}

// A rejected dispatch never reaches the hardware worker, so no completion
// event will arrive. Recover from Rust's cache even inside the read cooldown.
async function reconcile() {
  try {
    accept(await invoke<Snapshot>('snapshot'))
  } catch {
    void run('refresh')
  }
}
export function flush() {
  cancelAnimationFrame(frame)
  frame = 0
  const values = buffer
  buffer = {}
  if (!native || !Object.keys(values).length) return
  const seq = ++counter
  for (const id in values) inflight.set(id, seq)
  void run('brightness', { levels: values, generation: ui.snapshot.generation }).then((ok) => {
    let latest = false
    for (const id in values) {
      if (inflight.get(id) !== seq) continue
      inflight.delete(id)
      latest = true
    }
    if (latest && !ok) void reconcile()
  })
}
const dragging = new Set<string>()
let deferredReading = false
let dragStart: Levels | undefined
let ratio: { source: string; base: Levels; last: Levels } | undefined
export function beginDrag() {
  dragStart = levels()
}
export function endDrag() {
  dragging.clear()
  dragStart = undefined
  flush()
  // A failure or late read can arrive while the thumb is held stationary.
  if (deferredReading) {
    deferredReading = false
    void reconcile()
  }
}
function submitLevel(d: Device, v: number) {
  d.brightness = v
  if (native) buffer[d.id] = v
  else {
    d.values[LIGHT].value = v
    d.stats.submitted++
    d.stats.writes++
  }
}
function reference(targets: Device[]) {
  return targets.find((d) => d.primary) ?? targets[0]
}
export function matchHint() {
  const ref = reference(active())
  return ref
    ? t('同步亮度', 'Match brightness') + ' · ' + ref.brightness + '% · ' + displayName(ref)
    : ''
}
export function matchBrightness() {
  const targets = active()
  if (targets.length < 2) return
  const level = reference(targets).brightness!
  ratio = undefined
  for (const d of targets) if (d.brightness !== level) submitLevel(d, level)
  flush()
}
export function adjust(id: string, level: number) {
  const targets = active().filter((d) => !dragStart || d.id in dragStart)
  const source = targets.find((d) => d.id === id)
  if (!source) return
  const proportional = ui.cfg.linked && !ui.cfg.relative
  // Preserve the unrounded starting ratio for repeated single-step inputs.
  // Rebase if another display, a preset or an external read changed the group.
  if (
    proportional &&
    (!ratio ||
      ratio.source !== id ||
      Object.keys(ratio.last).length !== targets.length ||
      targets.some((d) => ratio?.last[d.id] !== d.brightness))
  ) {
    ratio = { source: id, base: dragStart ?? levels(), last: {} }
  }
  const initial = proportional ? ratio!.base : dragStart
  const from = initial?.[id] ?? source.brightness!
  for (const d of targets) {
    if (d.id !== id && !ui.cfg.linked) continue
    const before = initial?.[d.id] ?? d.brightness!
    const v =
      d.id === id
        ? level
        : clamp(proportional && from > 0 ? (before * level) / from : before + level - from)
    if (dragStart) dragging.add(d.id)
    if (proportional) ratio!.last[d.id] = v
    submitLevel(d, v)
  }
  if (native && !frame) frame = requestAnimationFrame(flush)
}

export function flushControls() {
  cancelAnimationFrame(controlFrame)
  controlFrame = 0
  const prev = controlBuffer
  controlBuffer = new Map()
  if (!native) return
  for (const [key, args] of prev) {
    const seq = ++counter
    pendingControls.set(key, seq)
    void run('control', { ...args, generation: ui.snapshot.generation }).then((ok) => {
      if (pendingControls.get(key) !== seq) return
      pendingControls.delete(key)
      if (!ok) void reconcile()
    })
  }
}
export function setControl(d: Device, feature: number, value: number, immediate = false) {
  const key = d.id + ':' + feature
  if (d.values[feature]) d.values[feature].value = value
  else if (!native) d.values[feature] = { min: 0, max: 100, value }
  controlBuffer.set(key, { id: d.id, feature, value })
  if (immediate) flushControls()
  else if (!controlFrame) controlFrame = requestAnimationFrame(flushControls)
}
export function probe(d: Device, feature: number) {
  if (d.pending[feature]) return
  if (native) void run('control', { id: d.id, feature, value: null, generation: ui.snapshot.generation })
  else if (!d.values[feature]) d.errors[feature] = t('预览设备不支持此功能', 'Not available in preview')
}
export function retry() {
  if (ui.snapshot.scanning) return
  if (native) void run('rescan')
  else {
    ui.snapshot.scanning = true
    setTimeout(() => {
      ui.snapshot.scanning = false
      ui.snapshot.generation++
    }, 520)
  }
}

export async function applyPreset(p: Preset) {
  if (!active().length) return fail('device.none')
  flush()
  if (native && !(await run('preset', { id: p.id }))) return
  if (!native) for (const d of active()) d.brightness = p.values[d.id] ?? p.level
  notify(t('已应用「{value}」', '{value} applied', sceneName(p)))
}
export function sceneEditor(p?: Preset) {
  const map = levels()
  ui.editing = p
    ? copy(p)
    : {
        id: '',
        name: '',
        icon: 'dawn',
        level: Object.keys(map).length ? mean(map) : 60,
        values: new Set(Object.values(map)).size > 1 ? map : {},
      }
}
export function togglePause(minutes = 60) {
  const duration = paused() || manual() ? 0 : minutes
  if (native) void run('pause', { minutes: duration })
  else {
    ui.now = Date.now()
    ui.automation.manualUntil = 0
    ui.automation.pausedUntil = duration ? Math.floor(ui.now / 1000) + duration * 60 : 0
  }
}
export function sleepAll() {
  ask(
    t('让所有屏幕休眠？', 'Sleep all displays?'),
    t('移动鼠标或按键即可唤醒。', 'Move the mouse or press a key to wake them.'),
    t('休眠', 'Sleep'),
    () => {
      if (ui.demo) return fail('preview.only')
      void run('sleep_all')
    },
  )
}
