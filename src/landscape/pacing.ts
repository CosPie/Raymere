// Every display callback is observed, even when a 60 Hz landscape skips this slot.
// Only a completed GPU timer result may change the GPU limit.
export function createPacer() {
  let last = 0,
    next = 0,
    interval = -1,
    periods: number[] = [],
    samples: number[] = [],
    busy = 0,
    clearSince = 0
  let limit = Infinity,
    refresh = 0,
    ms = 0,
    observed = 0
  function reset() {
    last = next = refresh = observed = ms = busy = clearSince = 0
    limit = Infinity
    interval = -1
    periods.length = samples.length = 0
  }
  function observe(t: number) {
    const d = t - last
    if (last && d > 0 && d < 85) {
      periods.push(d)
      if (periods.length === 24) {
        // Estimate the display interval without counting occasional missed callbacks.
        periods.sort((a, b) => a - b)
        const base = periods[5]
        const near = periods.filter((n) => Math.abs(n - base) < base * 0.14)
        const hz = Math.round((1000 * near.length) / near.reduce((a, b) => a + b, 0))
        if (!refresh || Math.abs(refresh - hz) > Math.max(1.5, refresh * 0.025)) refresh = hz
        periods.length = 0
      }
    }
    last = t
  }
  function gpu(value: number, t: number) {
    if (!(value > 0 && Number.isFinite(value))) return
    samples.push(value)
    if (samples.length > 5) samples.shift()
    if (samples.length < 3) return
    const median = samples.slice().sort((a, b) => a - b)[samples.length >> 1]
    ms = ms ? ms * 0.72 + median * 0.28 : median
    if (!refresh) return
    // Reserve headroom for compositing. Prefer even display divisors on the way down.
    const native = refresh
    const current = Math.min(observed, limit)
    const divisor = Math.max(1, Math.ceil((native * ms) / 720))
    const sustainable = Math.max(1, Math.round(native / divisor))
    if (ms * current > 820) {
      clearSince = 0
      if (++busy >= 3) {
        limit = sustainable
        busy = 0
      }
    } else {
      busy = 0
      if (limit !== Infinity && (ms * native < 660 || (sustainable > limit && ms * sustainable < 680))) {
        if (!clearSince) clearSince = t
        if (t - clearSince >= 1400) {
          limit = ms * native < 660 ? Infinity : sustainable
          clearSince = 0
        }
      } else clearSince = 0
    }
  }
  function due(t: number, interactive: boolean) {
    observe(t)
    observed = interactive ? refresh : Math.min(60, refresh || 60)
    const cap = Math.min(limit, interactive ? Infinity : 60)
    const step = cap === Infinity ? 0 : 1000 / cap
    if (step !== interval) {
      next = t
      interval = step
    }
    // Preserve fractional deadlines for e.g. 144 Hz -> 60 fps, without catch-up bursts.
    if (step && t + 0.45 < next) return false
    next = step ? (t - next >= step ? t : next) + step : 0
    return true
  }
  return { reset, due, gpu }
}
