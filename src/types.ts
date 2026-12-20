import type languages from './i18n/languages.json'
export type Language = keyof typeof languages
export type Page = 'home' | 'displays' | 'presets' | 'auto' | 'shortcuts' | 'settings'
export type Theme = 'system' | 'light' | 'dark'
export type Levels = Record<string, number>
export type SceneIcon = 'focus' | 'read' | 'cinema' | 'night' | 'dawn' | 'custom'
export type Preset = { id: string; name: string; icon: SceneIcon; level: number; values: Levels }
export type Monitor = {
  name: string
  artwork?: number
  hidden: boolean
  order: number
  curve: number[]
  code: number
  verifyWrites?: boolean
}
export type Point = {
  minute: number
  level: number
  values: Levels
  anchor: 'clock' | 'sunrise' | 'sunset'
  offset: number
}
export type Schedule = {
  enabled: boolean
  smooth: boolean
  latitude: number
  longitude: number
  points: Point[]
}
export type ShortcutAction =
  'up' | 'down' | 'set' | 'panel' | 'preset' | 'pause' | 'sleep' | 'link' | 'cycle'
export type Shortcut = {
  action: ShortcutAction
  keys: string
  enabled: boolean
  target: string
  value: number
  preset: string
}
export type Settings = {
  schema: number
  language: Language
  theme: Theme
  animatedHeader: boolean
  ecoMode?: boolean
  linked: boolean
  step: number
  wheel: boolean
  invertScroll: boolean
  osd: boolean
  relative: boolean
  wheelTarget: string
  nativePanel: boolean
  keepWarm: number
  monitors: Record<string, Monitor>
  presets: Preset[]
  shortcuts: Shortcut[]
  schedule: Schedule
  idle: { enabled: boolean; minutes: number; level: number }
  profiles: { program: string; preset: string }[]
  restore: boolean
}
export type Reading = { value: number; min: number; max: number }
export type Device = {
  id: string
  name: string
  kind: 'ddc' | 'wmi' | 'sdr' | 'unsupported'
  width: number
  height: number
  refresh: number
  primary: boolean
  artwork: number
  connector: string
  x: number
  y: number
  hdr: boolean
  hdrSupported?: boolean | null
  hdrLimited?: boolean
  hdrSwitchable?: boolean
  hdrSource?: string
  identity?: string
  requestedRaw?: number | null
  observedRaw?: number | null
  verification?: string
  ddc: boolean
  code: number
  brightness: number | null
  timedOut?: boolean
  interrupted?: boolean
  brightnessError?: string
  values: Record<number, Reading>
  errors: Record<number, string>
  pending: Record<number, number>
  stats: {
    submitted: number
    merged: number
    writes: number
    retries: number
    failures: number
    lastMs: number
    intervalMs?: number
    checks?: number
    mismatches?: number
    readErrors?: number
  }
}
export type Snapshot = { devices: Device[]; scanning: boolean; generation: number; revision: number }
export type Automation = {
  pausedUntil: number
  manualUntil: number
  idle: boolean
  profile: string
  times: number[]
}
export type Bootstrap = {
  settings: Settings
  snapshot: Snapshot
  automation: Automation
  demo: boolean
  page: Page
  selection?: string
  autostart: boolean
  warning: string
}
export const LIGHT = 256,
  SDR = 257,
  CONTRAST = 18,
  VOLUME = 98,
  INPUT = 96,
  POWER = 214
export const defaultMonitor = (): Monitor => ({
  name: '',
  hidden: false,
  order: 0,
  code: 16,
  curve: [0, 25, 50, 75, 100],
})
export const iconNames: SceneIcon[] = ['focus', 'read', 'cinema', 'night', 'dawn', 'custom']
export function defaults(): Settings {
  return {
    schema: 1,
    language: 'zh',
    theme: 'system',
    animatedHeader: true,
    ecoMode: false,
    linked: false,
    step: 5,
    wheel: true,
    invertScroll: false,
    osd: true,
    nativePanel: true,
    keepWarm: 30,
    relative: false,
    wheelTarget: 'all',
    monitors: {},
    restore: false,
    presets: iconNames
      .slice(0, 4)
      .map((icon, i) => ({ id: icon, name: '', icon, level: [75, 50, 32, 15][i], values: {} })),
    shortcuts: (['up', 'down', 'panel'] as const).map((action, i) => ({
      keys: 'Ctrl+Alt+' + ['ArrowUp', 'ArrowDown', 'KeyL'][i],
      action,
      enabled: false,
      target: 'all',
      value: 5,
      preset: '',
    })),
    schedule: {
      enabled: false,
      smooth: true,
      latitude: 31.23,
      longitude: 121.47,
      points: [450, 630, 1080, 1350].map((minute, i) => ({
        minute,
        level: [54, 82, 58, 22][i],
        values: {},
        anchor: 'clock',
        offset: 0,
      })),
    },
    idle: { enabled: false, minutes: 10, level: 15 },
    profiles: [],
  }
}
