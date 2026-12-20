// Loaded by a Playwright interception of our own index.html, never imported
// from the production bundle. Exercises the real Tauri branch and its events.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks'
import { emit } from '@tauri-apps/api/event'
import { preview } from '../src/preview'
import type { Page, Settings } from '../src/types'

const search = new URLSearchParams(location.search)
const initial = preview()
if (search.has('interrupted')) {
  initial.snapshot.scanning = search.has('recovering')
  initial.snapshot.devices[0].interrupted = true
  initial.snapshot.devices[0].brightnessError = 'No DDC/CI handle'
}
if (search.has('manual')) {
  initial.settings.schedule.enabled = true
  initial.automation.manualUntil = Math.floor(Date.now() / 1000) + 3600
}
initial.demo = false
initial.page = (search.get('page') as Page) || 'home'
interface TestBridge {
  calls: { command: string; args: Record<string, unknown> }[]
  pending: boolean
  rejectCommands: boolean
  failSave: boolean
  resolve: () => void
  incoming: (revision: number, level: number, generation?: number) => Promise<void>
  settings: Settings
}
declare global {
  interface Window {
    testBridge: TestBridge
  }
}
const bridge: TestBridge = {
  calls: [],
  pending: false,
  rejectCommands: false,
  failSave: false,
  resolve: () => {},
  settings: initial.settings,
  async incoming(revision, level, generation = 1) {
    const snapshot = structuredClone(initial.snapshot)
    snapshot.revision = revision
    snapshot.generation = generation
    snapshot.devices[0].brightness = level
    snapshot.devices[0].interrupted = false
    snapshot.scanning = false
    if (generation >= initial.snapshot.generation && revision >= initial.snapshot.revision)
      initial.snapshot = structuredClone(snapshot)
    await emit('monitors', snapshot)
  },
}
Object.assign(window, { isTauri: true, testBridge: bridge })
mockWindows(search.has('panel') ? 'panel' : 'main')
mockIPC(
  async (command, args) => {
    const data = (args ?? {}) as Record<string, unknown>
    bridge.calls.push({ command, args: structuredClone(data) })
    switch (command) {
      case 'initial':
        if (search.has('broken')) throw Error('IPC offline')
        return structuredClone(initial)
      case 'snapshot':
        return structuredClone(initial.snapshot)
      case 'pause':
        initial.automation.manualUntil = 0
        initial.automation.pausedUntil = 0
        await emit('automation', structuredClone(initial.automation))
        break
      case 'control':
        if (bridge.rejectCommands && data.value !== null) throw Error('device.none')
        break
      case 'brightness':
        if (bridge.rejectCommands) throw Error('device.none')
        if (bridge.pending) await new Promise<void>((resolve) => (bridge.resolve = resolve))
        break
      case 'plugin:window|is_maximized':
        return false
      case 'save':
        if (bridge.failSave) throw Error('shortcut.conflict Ctrl+F9')
        bridge.settings = structuredClone(data.settings) as Settings
        await emit('settings', bridge.settings)
        break
    }
    return null
  },
  { shouldMockEvents: true },
)
await import('../src/main')
