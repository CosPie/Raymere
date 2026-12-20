import { test, expect, type Page } from '@playwright/test'
import AxeBuilder from '@axe-core/playwright'
import { readFile } from 'node:fs/promises'
import { curveFromLegacy, displayKey, legacy } from '../src/migrate'

const fixture = {
  settingsVer: 'v1.17.2',
  names: { 'demo-1': '书桌', 'demo-2': '移动工作台' },
  order: [
    { id: 'demo-1', order: 1 },
    { id: 'demo-2', order: 0 },
  ],
  remaps: {
    'demo-1': { min: 10, max: 90, calibration: [{ input: 50, output: 40 }] },
    'demo-2': { min: 80, max: 20 },
  },
  scrollShortcut: true,
  scrollShortcutAmount: 2,
  invertScroll: true,
  linkedLevelsActive: true,
  theme: 'dark',
  openAtLogin: true,
  hotkeys: [{ keys: 'x' }],
}

async function choose(page: Page, value: unknown) {
  await page.locator('input[type=file]').setInputFiles({
    name: 'settings.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(value)),
  })
}
test('device paths in DDC, WMI and display config formats match, duplicated models stay separate', () => {
  const a = 'DISPLAY\\ACME123\\1&0&UID22',
    b = 'DISPLAY\\ACME123\\1&0&UID23'
  const original = '\\\\?\\display#acme123#1&0&uid22#{class}'
  expect(displayKey(original)).toBe(a)
  expect(displayKey('DISPLAY\\ACME123\\1&0&UID22_0')).toBe(a)
  const plan = legacy(
    {
      ...fixture,
      names: { [original]: 'First' },
      hideDisplays: { '1&0&UID23': true },
      order: [{ id: 'DISPLAY#ACME123#1&0&UID23', order: 0 }],
      remaps: { ACME: { min: 10, max: 70 }, [a]: { min: '10', max: '90' } },
    },
    [
      { id: a, name: 'ACME' },
      { id: b, name: 'ACME' },
    ],
  )
  expect(plan?.devices.map((d) => d.patch)).toEqual([
    { name: 'First', curve: [10, 30, 50, 70, 90] },
    { hidden: true, order: 1 },
  ])
  expect(legacy({ schema: 1, settingsVer: 'v1.17.2', names: {} }, [])).toBeUndefined()
})
test('conversion accepts monotonic knots and rejects crossing or lossy curves', () => {
  expect(curveFromLegacy(fixture.remaps['demo-1'])).toEqual([10, 25, 40, 65, 90])
  expect(
    curveFromLegacy({
      min: 0,
      max: 100,
      calibration: [
        { input: 20, output: 16 },
        { input: 65, output: 70 },
      ],
    }),
  ).toEqual([0, 22, 52, 79, 100])
  expect(curveFromLegacy({ min: 4, max: 6 })).toBeUndefined()
  expect(
    curveFromLegacy({
      min: 0,
      max: 100,
      calibration: [
        { input: 20, output: 90 },
        { input: 65, output: 70 },
      ],
    }),
  ).toBeUndefined()
  expect(curveFromLegacy({ min: 10, max: 96, calibration: [{ input: 15, output: 4 }] })).toBeUndefined()
  expect(curveFromLegacy('not a curve')).toBeUndefined()
})
test('migration previews choices, skips invalid curves and leaves other settings untouched', async ({
  page,
}) => {
  await page.goto('/?page=settings&theme=light')
  await choose(page, fixture)
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('10% / 25% / 40% / 65% / 90%')
  await expect(dialog).toContainText('已跳过校准')
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await choose(page, fixture)
  // Text on a hardware confirmation must remain readable throughout entry.
  const opacity = await dialog.evaluate((node) =>
    node
      .getAnimations()
      .flatMap((animation) =>
        (animation.effect as KeyframeEffect).getKeyframes().map((frame) => Number(frame.opacity ?? 1)),
      ),
  )
  expect(opacity.every((value) => value === 1)).toBe(true)
  await dialog.getByRole('switch', { name: '导入 Surface Laptop' }).click()
  const result = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa']).analyze()
  expect(result.violations).toEqual([])
  await dialog.getByRole('button', { name: '迁移所选' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: '导出', exact: true }).click()
  const cfg = JSON.parse(await readFile(await (await download).path(), 'utf8'))
  expect(cfg.monitors).toEqual({
    'demo-1': { name: '书桌', order: 2, curve: [10, 25, 40, 65, 90], code: 16, hidden: false },
  })
  expect(cfg.step).toBe(2)
  expect(cfg.invertScroll).toBe(true)
  expect(cfg.linked).toBe(true)
  expect(cfg.presets).toHaveLength(4)
  expect(cfg.shortcuts.every((k: { enabled: boolean }) => !k.enabled)).toBe(true)
  expect(cfg.openAtLogin).toBeUndefined()
  await page.getByRole('button', { name: '亮度控制' }).click()
  const slider = page.locator('.main-slider input').first()
  await expect(slider).toHaveValue('48')
  await slider.hover()
  await page.mouse.wheel(0, -100)
  await expect(slider).toHaveValue('46')
  // The laptop moved first in the list. The primary still leads one-shot matching.
  await expect(page.locator('.main-slider input').last()).toHaveValue('69')
  await page.getByRole('button', { name: '同步亮度', exact: true }).click()
  await expect(slider).toHaveValue('69')
})
test('unknown files cannot silently reset preferences or guess a matching monitor', async ({ page }) => {
  await page.goto('/?page=settings&lang=en&theme=dark&twins')
  await choose(page, { unrelated: 'value' })
  await expect(page.getByRole('status')).toContainText('Unsupported')
  await choose(page, { settingsVer: 'v1.17.2', remaps: { 'DELL U2723QE': { min: 0, max: 85 } } })
  await expect(page.getByRole('dialog')).toContainText('No current displays matched')
  await expect(page.getByRole('button', { name: 'Import selected' })).toBeDisabled()
})
test('automation graph advances with wall time while the window stays open', async ({ page }) => {
  const start = new Date('2026-09-22T07:29:45+08:00')
  await page.clock.install({ time: start })
  await page.goto('/?page=auto')
  const marker = page.locator('path[d$=" 3v127"]')
  await expect(marker).toHaveCount(1)
  const d = await marker.getAttribute('d')
  await page.clock.fastForward(20000)
  await expect(marker).not.toHaveAttribute('d', d!)
})
