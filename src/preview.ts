// Browser-only interaction sandbox. Desktop releases discover real hardware.
// It is deliberately identified in the UI and never used on IPC errors.
import {
  defaults,
  LIGHT,
  SDR,
  VOLUME,
  CONTRAST,
  INPUT,
  type Bootstrap,
  type Device,
  type Settings,
} from './types'

export function preview(settings: Settings = defaults()): Bootstrap {
  const q = new URLSearchParams(location.search)
  const count = Math.min(12, Math.max(0, Number(q.get('count') ?? '2')))
  const devices: Device[] = Array.from({ length: count }, (_, i) => {
    const internal = i === 1
    const unsupported = q.get('offline') === 'all' || q.get('offline') === String(i + 1)
    const value = [72, 48, 35, 68][i % 4]
    const reading = (n: number) => ({ value: n, min: 0, max: 100 })
    const hdr = i === 0 && q.has('hdr')
    return {
      name: q.has('twins')
        ? 'DELL U2723QE'
        : q.has('long') && i === 0
          ? 'LG UltraFine Display Professional Edition — 32UQ950-W'
          : ['DELL U2723QE', 'Surface Laptop', 'LG UltraFine', 'BenQ PD3220U'][i % 4],
      id: 'demo-' + (i + 1),
      kind: unsupported ? 'unsupported' : internal ? 'wmi' : 'ddc',
      connector: internal ? 'Internal' : i === 0 ? 'DisplayPort' : 'HDMI',
      primary: i === 0,
      artwork: i % 8,
      width: internal ? 2256 : 3840,
      height: internal ? 1504 : 2160,
      refresh: 60,
      x: i * 3840,
      y: 0,
      hdr,
      hdrSupported: !internal,
      hdrSwitchable: !internal,
      identity: 'demo',
      observedRaw: unsupported ? null : value,
      ddc: !internal && !unsupported,
      code: 16,
      brightness: unsupported ? null : value,
      values: unsupported
        ? {}
        : {
            [LIGHT]: reading(value),
            ...(!internal
              ? { [VOLUME]: reading(42), [CONTRAST]: reading(65), [INPUT]: reading(15) }
              : {}),
            ...(hdr ? { [SDR]: { value: 3200, min: 1000, max: 6000 } } : {}),
          },
      pending: {},
      errors: {},
      stats: { submitted: 0, merged: 0, writes: 0, retries: 0, failures: 0, lastMs: 0 },
    }
  })
  return {
    settings,
    demo: true,
    page: 'home',
    autostart: false,
    warning: '',
    snapshot: { scanning: false, generation: 1, revision: 1, devices },
    automation: {
      times: settings.schedule.points.map((p) => p.minute),
      pausedUntil: 0,
      manualUntil: 0,
      idle: false,
      profile: '',
    },
  }
}
