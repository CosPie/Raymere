import { test, expect } from '@playwright/test'
import { createPacer } from '../src/landscape/pacing'
import { World } from '../src/landscape/world'

test('landscape keeps fractional deadlines and tracks the browser during interaction', () => {
  for (const hz of [50, 59.94, 60, 75, 90, 120, 144, 165, 240, 360]) {
    const clock = createPacer()
    for (const moving of [false, true]) {
      let frames = 0
      for (let i = 0; i < Math.round(hz * 4); i++) {
        if (clock.due((moving ? 4000 : 0) + Math.round((i * 10000) / hz) / 10, moving)) frames++
      }
      expect(Math.abs(frames / 4 - (moving ? hz : Math.min(hz, 60)))).toBeLessThan(0.3)
    }
  }
})

test('GPU pacing rejects isolated stalls, backs off under pressure and recovers with headroom', () => {
  const clock = createPacer()
  let now = 0
  let lastSample = -Infinity
  function count(cost: number) {
    let frames = 0
    for (let i = 0; i < 120; i++) {
      now += 1000 / 120
      if (clock.due(now, true)) {
        frames++
        // Sample rendered frames by elapsed time, just as the WebGL timer does.
        if (now - lastSample >= 48) {
          lastSample = now
          clock.gpu(cost, now)
        }
      }
    }
    return frames
  }
  expect(count(0.7)).toBe(120)
  clock.gpu(90, now)
  expect(count(0.7)).toBe(120)
  count(24)
  expect(count(24)).toBe(30)
  expect(count(0.6)).toBe(30)
  count(0.6)
  count(0.6)
  expect(count(0.6)).toBe(120)
})

test('the print uses the approved coatings and only responds with ripples over water', () => {
  const day = new World(false),
    night = new World(true)
  expect(day.coating.material).toEqual([0.2, 90 / 61, 0.24 + 0.0102 * 60, 68 / 56])
  expect(night.coating.material).toEqual([0.2, 100 / 61, 0.24 + 0.0102 * 80, 68 / 56])
  day.point(0.6, 0.24, 818, 194, true, 0)
  expect(day.drops[2]).toBe(-1)
  day.point(0.6, 0.95, 818, 194, true, 300)
  expect(day.drops[2]).toBe(0)
  day.tick(0.017, 317)
  expect(day.amount).toBeGreaterThan(0)
  day.leave()
  for (let i = 0; i < 170; i++) day.tick(0.017, 334 + 17 * i)
  expect(day.drops[2]).toBe(-1)
  expect(day.moving).toBe(false)
})

test('no renderer in the quick panel or with reduced motion, and the switch persists across navigation', async ({
  page,
}) => {
  const imports: string[] = []
  page.on('request', (r) => {
    if (r.url().includes('/landscape/renderer')) imports.push(r.url())
  })
  await page.goto('/?panel=1')
  await expect(page.locator('.flyout')).toBeVisible()
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/')
  await expect(page.locator('header.landscape')).toBeVisible()
  const settings = page.getByRole('button', { name: '设置', exact: true })
  const home = page.getByRole('button', { name: '亮度控制', exact: true })
  await settings.click()
  const opt = page.getByRole('switch', { name: '动态山水头图' })
  await opt.click()
  await expect(opt).toHaveAttribute('aria-checked', 'false')
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await home.click()
  await expect(page.locator('header.landscape')).toBeVisible()
  await page.waitForTimeout(500)
  expect(imports).toHaveLength(0)
  await expect(page.locator('header.landscape canvas')).toHaveCount(0)
})

test('eligible GPUs draw without errors, suspend on blur and release on navigation', async ({
  page,
}) => {
  const warnings: string[] = []
  page.on('console', (m) => {
    if (/WebGL: INVALID|Landscape unavailable|Shader link failed/.test(m.text())) warnings.push(m.text())
  })
  await page.addInitScript(() => {
    const proto = WebGL2RenderingContext.prototype
    const draw = proto.drawArrays
    const data = { frames: 0 }
    Object.assign(window, { landscapeStats: data })
    proto.drawArrays = function (...args) {
      if (args[2] === 3) data.frames++
      draw.apply(this, args)
    }
  })
  await page.goto('/')
  const header = page.locator('header.landscape')
  await expect(header).toBeVisible()
  const gpu = await page.evaluate(() => {
    const gl = document
      .createElement('canvas')
      .getContext('webgl2', { failIfMajorPerformanceCaveat: true, powerPreference: 'low-power' })
    const ext = gl?.getExtension('WEBGL_debug_renderer_info')
    const name = gl && ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : ''
    gl?.getExtension('WEBGL_lose_context')?.loseContext()
    return /geforce|radeon|intel.*graphics|apple m\d/i.test(name) && !/swiftshader|software/i.test(name)
  })
  test.skip(!gpu, 'Requires a hardware WebGL 2 renderer')
  const frames = () =>
    page.evaluate(
      () => (window as unknown as { landscapeStats: { frames: number } }).landscapeStats.frames,
    )
  await expect(header.locator('canvas')).toBeVisible()
  await expect.poll(frames).toBeGreaterThan(5)
  // Every backing buffer mutation must be followed by an actual draw before
  // the browser can composite it. A paused canvas must retain its last frame.
  const canvas = header.locator('canvas')
  const original = await canvas.evaluate((c) => (c as HTMLCanvasElement).width)
  await page.evaluate(() => window.dispatchEvent(new Event('blur')))
  await header.evaluate((el) => (el.style.width = '71%'))
  await page.waitForTimeout(170)
  expect(await canvas.evaluate((c) => (c as HTMLCanvasElement).width)).toBe(original)
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect.poll(() => canvas.evaluate((c) => (c as HTMLCanvasElement).width)).toBeLessThan(original)
  const allocations = await canvas.evaluate(async (c) => {
    let changes = 0
    const obs = new MutationObserver((list) => {
      changes += list.length
    })
    obs.observe(c, { attributes: true, attributeFilter: ['width'] })
    for (let step = 0; step < 15; step++) {
      await new Promise(requestAnimationFrame)
      c.parentElement!.style.width = 72 + step + '%'
    }
    await new Promise((resolve) => setTimeout(resolve, 250))
    obs.disconnect()
    c.parentElement!.style.removeProperty('width')
    return changes
  })
  expect(allocations).toBeLessThan(5)
  await expect.poll(() => canvas.evaluate((c) => (c as HTMLCanvasElement).width)).toBe(original)
  await header.hover()
  await page.evaluate(() => window.dispatchEvent(new Event('blur')))
  const frozen = await frames()
  await page.waitForTimeout(190)
  expect(await frames()).toBe(frozen)
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect.poll(frames).toBeGreaterThan(frozen)
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await expect(page.locator('.landscape canvas')).toHaveCount(0)
  const stopped = await frames()
  await page.waitForTimeout(150)
  expect(await frames()).toBe(stopped)
  expect(warnings).toEqual([])
})
