import { test, expect, type Page } from '@playwright/test'

async function desktop(page: Page, query = '') {
  await page.route(/\/\?desktop-bridge/, async (route) => {
    const response = await route.fetch()
    await route.fulfill({
      response,
      body: (await response.text()).replace('/src/main.ts', '/tests/window-bridge.ts'),
    })
  })
  await page.goto('/?desktop-bridge&' + query)
}
async function calls(page: Page, id: string) {
  return page.evaluate(
    (command) => window.testBridge.calls.filter((c) => c.command === command).map((c) => c.args),
    id,
  )
}

test('HDR reconnect keeps the other slider live and replaces the warning on recovery', async ({
  page,
}) => {
  await desktop(page, 'offline=1&interrupted&recovering')
  const sliders = page.locator('.main-slider input')
  await expect(page.locator('.recovery')).toContainText('正在恢复亮度控制')
  await expect(sliders).toHaveCount(1)
  await expect(sliders).toBeEnabled()
  await expect(sliders).toHaveValue('48')
  await page.evaluate(() => window.testBridge.incoming(3, 56, 2))
  await expect(sliders).toHaveCount(2)
  await expect(sliders.first()).toHaveValue('56')
  await expect(page.locator('.recovery')).toHaveCount(0)
  await expect.poll(() => calls(page, 'brightness')).toHaveLength(0)
})
test('after recovery expires the interrupted row can retry instead of claiming DDC was disabled', async ({
  page,
}) => {
  await desktop(page, 'offline=1&interrupted')
  const warning = page.locator('button.unavailable')
  await expect(warning).toContainText('亮度连接中断')
  await expect(warning).toHaveAttribute('title', 'No DDC/CI handle')
  await warning.click()
  await expect.poll(() => calls(page, 'rescan')).toHaveLength(1)
})
test('opening, expanding and collapsing sends the actual content height', async ({ page }) => {
  await page.setViewportSize({ width: 384, height: 450 })
  await desktop(page, 'panel')
  const panel = page.locator('.flyout')
  await expect(panel).toBeVisible()
  const height = async () => Math.ceil(await panel.evaluate((el) => el.getBoundingClientRect().height))
  const initial = await height()
  await expect.poll(() => calls(page, 'window_ready')).toEqual([{ height: initial }])
  await page.locator('.extras').first().click()
  expect(await height()).toBeGreaterThan(initial + 80)
  await expect.poll(async () => (await calls(page, 'panel_height')).at(-1)?.height).toBe(await height())
  await page.locator('.extras').first().click()
  await expect.poll(async () => (await calls(page, 'panel_height')).at(-1)?.height).toBe(initial)
  await page.locator('.device-name').nth(1).click()
  await expect.poll(() => calls(page, 'open')).toEqual([{ page: 'displays', id: 'demo-2' }])
  await page.keyboard.press('Escape')
  await expect.poll(() => calls(page, 'dismiss')).toHaveLength(1)
})

test('burst input sends one frame and stale driver replies cannot snap the thumb backwards', async ({
  page,
}) => {
  await desktop(page)
  const slider = page.locator('.main-slider input').first()
  await expect(slider).toHaveValue('72')
  await slider.evaluate((node) => {
    window.testBridge.pending = true
    const input = node as HTMLInputElement
    for (let n = 1; n <= 79; n++) {
      input.value = String(n)
      input.dispatchEvent(new Event('input', { bubbles: true }))
    }
  })
  await expect
    .poll(() => calls(page, 'brightness'))
    .toEqual([{ levels: { 'demo-1': 79 }, generation: 1 }])
  await page.evaluate(() => window.testBridge.incoming(8, 14))
  await expect(slider).toHaveValue('79')
  await page.evaluate(() => {
    window.testBridge.pending = false
    window.testBridge.resolve()
  })
  await page.evaluate(() => window.testBridge.incoming(9, 76))
  await page.evaluate(() => window.testBridge.incoming(7, 5))
  await expect(slider).toHaveValue('76')
})

test('a rejected preference write rolls back instead of silently changing state', async ({ page }) => {
  await desktop(page)
  const toggle = page.getByRole('switch', { name: '亮度绑定' })
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
  await page.evaluate(() => (window.testBridge.failSave = true))
  await toggle.click()
  await expect(page.getByRole('status')).toContainText('快捷键已被占用')
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
  await page.evaluate(() => (window.testBridge.failSave = false))
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-checked', 'true')
  await expect.poll(() => page.evaluate(() => window.testBridge.settings.linked)).toBe(true)
  expect(await calls(page, 'brightness')).toEqual([])
})
test('picture choice persists by id, survives discovery and rolls back a failed save without monitor writes', async ({
  page,
}) => {
  await desktop(page, 'page=displays')
  await page.locator('button.picker').click()
  const choices = page.locator('.choices button')
  await choices.nth(7).click()
  await expect
    .poll(() => page.evaluate(() => window.testBridge.settings.monitors['demo-1']?.artwork))
    .toBe(7)
  await page.evaluate(() => window.testBridge.incoming(7, 45, 2))
  await expect(choices.nth(7)).toHaveAttribute('aria-pressed', 'true')
  await page.evaluate(() => (window.testBridge.failSave = true))
  await choices.nth(4).click()
  await expect(page.getByRole('status')).toContainText('快捷键已被占用')
  await expect(choices.nth(7)).toHaveAttribute('aria-pressed', 'true')
  for (const type of ['brightness', 'control', 'set_hdr', 'rescan'])
    expect(await calls(page, type)).toEqual([])
})

test('matching sends only changed peers and never changes the binding preference', async ({ page }) => {
  await desktop(page, 'panel&count=3&offline=1')
  const match = page.getByRole('button', { name: '同步亮度', exact: true })
  await expect(match).toHaveAttribute('title', /48% · Surface Laptop/)
  await match.click()
  await expect
    .poll(() => calls(page, 'brightness'))
    .toEqual([{ levels: { 'demo-3': 48 }, generation: 1 }])
  await match.click()
  expect(await calls(page, 'brightness')).toHaveLength(1)
  expect(await calls(page, 'save')).toEqual([])
})

test('IPC bootstrap failures never present fictional hardware as a real display', async ({ page }) => {
  await desktop(page, 'broken')
  await expect(page.locator('.empty')).toContainText('IPC offline')
  await expect(page.locator('.device-name')).toHaveCount(0)
  await expect.poll(() => calls(page, 'window_ready')).toHaveLength(1)
})
test('expanded controls re-probe once after re-detection on each surface', async ({ page }) => {
  for (const query of ['', 'panel', 'page=displays']) {
    await desktop(page, query)
    const advanced = query === 'page=displays'
    if (advanced) await page.locator('.tabs button').filter({ hasText: 'DDC/CI' }).click()
    else await page.locator('.extras').first().click()
    const expected = advanced ? [18, 98, 96] : [18, 98]
    const read = async () => (await calls(page, 'control')).map((c) => c.feature)
    await expect.poll(read).toEqual(expected)
    await page.evaluate(() => window.testBridge.incoming(2, 63, 2))
    await expect.poll(read).toEqual([...expected, ...expected])
    await page.evaluate(() => window.testBridge.incoming(3, 45, 2))
    await page.evaluate(() => new Promise(requestAnimationFrame))
    expect(await read()).toEqual([...expected, ...expected])
  }
})

test('rejected brightness and volume commands reconcile from the engine cache', async ({ page }) => {
  await desktop(page)
  const light = page.locator('.main-slider input').first()
  await expect(light).toHaveValue('72')
  await page.evaluate(() => (window.testBridge.rejectCommands = true))
  await light.press('ArrowRight')
  await expect.poll(() => calls(page, 'snapshot')).toHaveLength(1)
  await expect(light).toHaveValue('72')
  await page.locator('.extras').first().click()
  const volume = page.getByRole('slider', { name: /音量/ })
  await expect(volume).toHaveValue('42')
  await volume.press('ArrowRight')
  await expect.poll(() => calls(page, 'snapshot')).toHaveLength(2)
  await expect(volume).toHaveValue('42')
})

test('a hotplug snapshot supersedes the previous display’s pending adjustment', async ({ page }) => {
  await desktop(page)
  const light = page.locator('.main-slider input').first()
  await expect(light).toHaveValue('72')
  await page.evaluate(() => (window.testBridge.pending = true))
  await light.press('ArrowRight')
  await expect.poll(() => calls(page, 'brightness')).toHaveLength(1)
  await page.evaluate(() => window.testBridge.incoming(3, 31, 2))
  await expect(light).toHaveValue('31')
  await page.evaluate(() => window.testBridge.resolve())
  await page.evaluate(() => window.testBridge.incoming(4, 73, 1))
  await expect(light).toHaveValue('31')
})

test('manual hold can be released in one action from both schedule surfaces', async ({ page }) => {
  for (const section of ['home', 'auto']) {
    await desktop(page, 'manual&page=' + section)
    await page.getByRole('button', { name: '恢复计划' }).click()
    await expect.poll(() => calls(page, 'pause')).toEqual([{ minutes: 0 }])
    await expect(page.getByRole('button', { name: '暂停 1 小时' })).toBeVisible()
  }
})
test('input switch requires fresh confirmation if the display reconnects', async ({ page }) => {
  await desktop(page, 'page=displays')
  await page.locator('.tabs button').filter({ hasText: 'DDC/CI' }).click()
  await page.getByRole('button', { name: '切换', exact: true }).click()
  await page.evaluate(() => window.testBridge.incoming(2, 52, 2))
  await expect.poll(async () => (await calls(page, 'control')).length).toBe(6)
  await page.getByRole('button', { name: '确认发送' }).click()
  await expect(page.getByRole('status')).toContainText('显示器已重新检测')
  expect((await calls(page, 'control')).filter((c) => c.value !== null)).toHaveLength(0)
  await page.getByRole('button', { name: '切换', exact: true }).click()
  await page.getByRole('button', { name: '确认发送' }).click()
  await expect
    .poll(async () => (await calls(page, 'control')).at(-1))
    .toMatchObject({ generation: 2, feature: 96, id: 'demo-1', value: 17 })
})

test('unsaved calibration survives detection for the same screen only', async ({ page }) => {
  await desktop(page, 'page=displays')
  await page.getByRole('button', { name: '亮度校准' }).click()
  const field = page.locator('.knots input').nth(2)
  await field.fill('61')
  await page.evaluate(() => window.testBridge.incoming(2, 42, 2))
  await expect(field).toHaveValue('61')
  await page.locator('.chooser button').nth(1).click()
  await expect(field).toHaveValue('50')
})

test('HDR needs confirmation and cannot switch a reconnected display', async ({ page }) => {
  await desktop(page, 'page=displays')
  const start = page.getByRole('button', { name: '开启 HDR' })
  await start.click()
  await expect(page.getByRole('dialog')).toContainText('短暂黑屏')
  expect(await calls(page, 'set_hdr')).toHaveLength(0)
  await page.keyboard.press('Escape')
  await start.click()
  await page.evaluate(() => window.testBridge.incoming(8, 49, 2))
  await page.getByRole('dialog').getByRole('button', { name: '开启 HDR' }).click()
  expect(await calls(page, 'set_hdr')).toHaveLength(0)
  await start.click()
  await page.getByRole('dialog').getByRole('button', { name: '开启 HDR' }).click()
  await expect
    .poll(() => calls(page, 'set_hdr'))
    .toEqual([{ id: 'demo-1', enabled: true, generation: 2 }])
})
test('per-display readback and memory saver persist without overwriting other screens', async ({
  page,
}) => {
  await desktop(page, 'page=displays')
  await page.locator('.tabs button').last().click()
  await page.getByRole('switch', { name: '写入后回读' }).click()
  await expect
    .poll(() => page.evaluate(() => window.testBridge.settings.monitors['demo-1']?.verifyWrites))
    .toBe(true)
  await page.locator('aside .bottom button').last().click()
  await page.getByRole('switch', { name: '节省内存模式' }).click()
  await expect(page.getByRole('switch', { name: '动态山水头图' })).toBeDisabled()
  await expect.poll(() => page.evaluate(() => window.testBridge.settings.ecoMode)).toBe(true)
  expect(
    await page.evaluate(() => window.testBridge.settings.monitors['demo-2']?.verifyWrites),
  ).toBeFalsy()
})

test('a settled readback while the pointer is down takes effect only after release', async ({
  page,
}) => {
  await desktop(page)
  const slider = page.locator('.main-slider input').first()
  await expect(slider).toHaveValue('72')
  await slider.dispatchEvent('pointerdown', { isPrimary: true })
  await slider.evaluate((node) => {
    const input = node as HTMLInputElement
    input.value = '81'
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await expect.poll(() => calls(page, 'brightness')).toHaveLength(1)
  await page.evaluate(() => window.testBridge.incoming(3, 69))
  await expect(slider).toHaveValue('81')
  await slider.dispatchEvent('pointerup')
  await expect(slider).toHaveValue('69')
})

test('HDR shortcuts on home and flyout confirm only the selected output', async ({ page }) => {
  for (const panel of [false, true]) {
    await page.setViewportSize(panel ? { width: 384, height: 600 } : { width: 804, height: 657 })
    await desktop(page, panel ? 'panel&hdr' : '')
    await expect(page.locator('.main-slider input')).toHaveCount(2)
    await expect(page.locator('.main-slider button, aside [aria-label="快速面板"]')).toHaveCount(0)
    const toggle = page.locator('.hdr')
    await expect(toggle).toHaveCount(1)
    await expect(toggle).toHaveAttribute('aria-pressed', String(panel))
    await toggle.click()
    const dialog = page.getByRole('dialog')
    await expect(dialog).toContainText('DELL U2723QE')
    await dialog.getByRole('button', { name: '取消' }).click()
    expect(await calls(page, 'set_hdr')).toHaveLength(0)
    await toggle.click()
    await dialog.getByRole('button', { name: panel ? '关闭 HDR' : '开启 HDR' }).click()
    await expect
      .poll(() => calls(page, 'set_hdr'))
      .toEqual([{ id: 'demo-1', enabled: !panel, generation: 1 }])
  }
})
test('expanding and scrolling preserve the full header and transparent title bar', async ({ page }) => {
  await page.setViewportSize({ width: 804, height: 657 })
  await desktop(page, 'count=3')
  const hero = page.locator('.landscape')
  await expect(hero).toBeVisible()
  const edge = () => hero.evaluate((el) => el.getBoundingClientRect().right)
  expect(await edge()).toBe(804)
  await page.locator('.extras').first().click()
  const thumb = page.locator('.thumb')
  await expect(thumb).toBeVisible()
  const box = (await thumb.boundingBox())!
  await page.mouse.move(box.x + 4, box.y + 5)
  await page.mouse.down()
  await page.mouse.move(box.x + 4, box.y + 35)
  await page.mouse.up()
  await expect(page.locator('.caption')).toHaveClass(/scrolled/)
  await expect(page.locator('.caption')).toHaveClass(/overArt/)
  await expect(page.locator('.caption')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  expect(await edge()).toBe(804)
  await page.locator('main').evaluate((el) => (el.scrollTop = el.scrollHeight))
  await expect(page.locator('.caption')).not.toHaveClass(/overArt/)
})
