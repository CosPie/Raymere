type Renderer = NonNullable<ReturnType<typeof import('./renderer').open>>
type Battery = EventTarget & { charging: boolean; level: number }

// Svelte attachment mounted exclusively on the control center's home header.
export function landscape(header: HTMLElement, dark: boolean) {
  let visible = false,
    disposed = false,
    loading = false,
    failed = false
  let retire: ReturnType<typeof setTimeout> | undefined
  let generation = 0,
    animation = 0,
    idle = 0
  let renderer: Renderer | undefined, battery: Battery | undefined
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const contrast = matchMedia('(forced-colors: active)')
  const events = new AbortController()
  const signal = events.signal
  let current: HTMLCanvasElement | undefined
  function active() {
    return (
      !disposed &&
      !failed &&
      visible &&
      !document.hidden &&
      !reduced.matches &&
      !contrast.matches &&
      !(battery && !battery.charging && battery.level <= 0.2)
    )
  }
  function stop() {
    cancelAnimationFrame(animation)
    animation = 0
    if (idle) cancelIdleCallback(idle)
    idle = 0
    loading = false
    generation++
    renderer?.world.leave()
  }
  function release() {
    clearTimeout(retire)
    retire = undefined
    stop()
    current?.removeEventListener('webglcontextlost', lost)
    renderer?.dispose()
    renderer = undefined
    current?.remove()
    current = undefined
  }
  function lost() {
    // The CSS painting is always available, including after a driver reset.
    release()
  }
  function frame(t: number) {
    animation = 0
    if (!renderer) return
    renderer.draw(t)
    animation = requestAnimationFrame(frame)
  }
  function blur() {
    stop()
    if (renderer && !retire) retire = setTimeout(release, 4000)
  }
  function sync() {
    if (!active()) return release()
    if (!document.hasFocus()) return blur()
    clearTimeout(retire)
    retire = undefined
    if (renderer) {
      if (!animation) animation = requestAnimationFrame(frame)
      return
    }
    if (!loading && !idle)
      idle = requestIdleCallback(
        () => {
          idle = 0
          void start()
        },
        { timeout: 400 },
      )
  }
  async function start() {
    if (!active() || !document.hasFocus()) return
    loading = true
    const token = ++generation
    try {
      // Begin after the controls have painted. Reuse the browser's decoded CSS asset.
      const image = new Image()
      image.src = dark ? '/art/night.webp' : '/art/day.webp'
      const [module] = await Promise.all([import('./renderer'), image.decode()])
      if (token !== generation || !active() || !document.hasFocus()) return
      current = document.createElement('canvas')
      current.hidden = true
      current.setAttribute('aria-hidden', 'true')
      header.prepend(current)
      current.addEventListener('webglcontextlost', lost)
      renderer = module.open(current, image, dark)
      if (!renderer) {
        failed = true
        release()
        return
      }
      animation = requestAnimationFrame(frame)
    } catch (error) {
      if (token === generation) {
        failed = true
        release()
        if (import.meta.env.DEV) console.warn('Landscape unavailable', error)
      }
    } finally {
      if (token === generation) loading = false
    }
  }
  function point(e: PointerEvent) {
    if (!renderer || !animation || !e.isPrimary) return
    const bounds = header.getBoundingClientRect()
    renderer.world.point(
      (e.clientX - bounds.left) / bounds.width,
      (e.clientY - bounds.top) / bounds.height,
      bounds.width,
      bounds.height,
      e.type === 'pointerdown',
      performance.now(),
    )
  }
  const leave = () => renderer?.world.leave()
  for (const name of ['pointerleave', 'pointercancel', 'lostpointercapture'])
    header.addEventListener(name, leave, { signal })
  header.addEventListener('pointermove', point, { passive: true, signal })
  header.addEventListener('pointerdown', point, { passive: true, signal })
  const view = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    sync()
  })
  view.observe(header)
  const size = new ResizeObserver(() => {
    if (!renderer) return
    const r = header.getBoundingClientRect()
    if (r.width && r.height) renderer.resize(r.width, r.height)
  })
  size.observe(header)
  reduced.addEventListener('change', sync, { signal })
  contrast.addEventListener('change', sync, { signal })
  window.addEventListener('focus', sync, { signal })
  window.addEventListener('blur', blur, { signal })
  window.addEventListener('pagehide', release, { signal })
  window.addEventListener('pageshow', sync, { signal })
  document.addEventListener('visibilitychange', sync, { signal })
  const nav = navigator as Navigator & { getBattery?: () => Promise<Battery> }
  nav
    .getBattery?.()
    .then((b) => {
      if (disposed) return
      battery = b
      b.addEventListener('chargingchange', sync, { signal })
      b.addEventListener('levelchange', sync, { signal })
      sync()
    })
    .catch(() => {})
  return () => {
    disposed = true
    events.abort()
    view.disconnect()
    size.disconnect()
    release()
  }
}
