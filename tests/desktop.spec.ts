import { test, expect, type Page } from '@playwright/test'
import languages from '../src/i18n/languages.json' with { type: 'json' }
import AxeBuilder from '@axe-core/playwright'

const errors = new WeakMap<Page, string[]>()
test.beforeEach(async ({ page }) => {
  const messages: string[] = []
  errors.set(page, messages)
  page.on('pageerror', (e) => messages.push(e.message))
})
test.afterEach(async ({ page }) => expect(errors.get(page)).toEqual([]))

async function open(page: Page, param = '') {
  await page.goto('/?' + param)
  await expect(page.locator('.workspace,.flyout')).toBeVisible()
  await page.evaluate(() => document.fonts.ready)
}
const level = (page: Page, i = 0) => page.locator('.main-slider input').nth(i)
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const toggle = (page: Page, name: string) => page.getByRole('switch', { name, exact: true })

test('pointer drag, wheel, precise edit, linkage and keyboard boundaries', async ({ page }) => {
  await open(page)
  const slider = level(page)
  await expect(slider).toHaveValue('72')
  const box = await slider.boundingBox()
  if (!box) throw Error('No slider')
  await page.mouse.move(box.x + 20, box.y + 12)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width * 0.5, box.y + 42, { steps: 14 })
  await page.mouse.up()
  await expect(slider).toHaveValue('50')
  await slider.hover()
  await page.mouse.wheel(0, -100)
  await expect(slider).toHaveValue('55')
  await page.keyboard.down('Shift')
  await page.mouse.wheel(0, 100)
  await page.keyboard.up('Shift')
  await expect(slider).toHaveValue('54')
  await expect(level(page, 1)).toHaveValue('48')
  await toggle(page, '亮度绑定').click()
  await slider.press('ArrowRight')
  await expect(level(page, 1)).toHaveValue('49')
  await slider.press('End')
  await expect(level(page, 1)).toHaveValue('89')
  await slider.press('Home')
  await expect(level(page, 1)).toHaveValue('0')
  await page.locator('.device button.value').first().click()
  await page.locator('input.value').fill('33')
  await page.locator('input.value').press('Enter')
  await expect(level(page, 1)).toHaveValue('29')
  await page.locator('.device button.value').first().click()
  await page.locator('input.value').fill('45')
  await page.locator('input.value').press('Escape')
  await expect(slider).toHaveValue('33')
})

test('presets capture per-monitor levels, apply, reorder and confirm delete', async ({ page }) => {
  await open(page)
  await button(page, '保存当前').click()
  const modal = page.getByRole('dialog')
  await modal.getByRole('textbox').first().fill('双屏绘画')
  await modal.getByRole('button', { name: '保存', exact: true }).click()
  await expect(modal).toHaveCount(0)
  await page.locator('.quick button').nth(1).click()
  await expect(level(page, 1)).toHaveValue('75')
  await page.locator('.quick button').first().click()
  await expect(level(page)).toHaveValue('72')
  await expect(level(page, 1)).toHaveValue('48')
  await button(page, '场景预设').click()
  await expect(page.locator('.scene h3').first()).toHaveText('双屏绘画')
  await page.locator('aside select').selectOption('de')
  await expect(page.locator('.scene h3').nth(1)).toHaveText('Hell')
  await expect(page.locator('.scene h3').first()).toHaveText('双屏绘画')
  await page.locator('aside select').selectOption('zh')
  await button(page, '下移').first().click()
  await expect(page.locator('.scene h3').nth(1)).toHaveText('双屏绘画')
  await button(page, '删除').nth(1).click()
  await modal.getByRole('button', { name: '取消' }).click()
  await expect(page.locator('.scene')).toHaveCount(5)
  await button(page, '删除').nth(1).click()
  await modal.getByRole('button', { name: '删除' }).click()
  await expect(page.locator('.scene')).toHaveCount(4)
})

test('relative linking preserves the original offset after clipping during a single drag', async ({
  page,
}) => {
  await open(page, 'page=shortcuts')
  await page.getByLabel('多屏绑定方式').selectOption('relative')
  await page.getByLabel('滚轮控制的屏幕').selectOption('primary')
  await button(page, '亮度控制').click()
  await toggle(page, '亮度绑定').click()
  const box = await level(page).boundingBox()
  if (!box) throw Error('No track')
  const x = (n: number) => box.x + 8.5 + ((box.width - 17) * n) / 100
  const y = box.y + box.height / 2
  await page.mouse.move(x(72), y)
  await page.mouse.down()
  await page.mouse.move(x(6), y, { steps: 12 })
  await expect(level(page, 1)).toHaveValue('0')
  await page.mouse.move(x(72), y, { steps: 13 })
  await page.mouse.up()
  await expect(level(page, 1)).toHaveValue('48')
  await level(page, 1).press('ArrowLeft')
  await expect(level(page)).toHaveValue('71')
  await button(page, '快捷键').click()
  await expect(page.getByLabel('滚轮控制的屏幕')).toHaveValue('primary')
})

test('offline laptop points to rescan instead of monitor menus', async ({ page }) => {
  await open(page, 'offline=2')
  const second = page.locator('.device').nth(1)
  await expect(second).toContainText('内屏亮度不可用')
  await expect(second).not.toContainText('DDC/CI')
  await second.locator('.unavailable').click()
  await expect(page.locator('.summary button')).toBeDisabled()
})

test('display order, aliases, visibility and calibration validation', async ({ page }) => {
  await open(page, 'page=displays')
  await button(page, '识别此屏').click()
  await expect(page.getByRole('status')).toContainText('DELL U2723QE · 3840 × 2160')
  await page.getByLabel('显示名称').fill('书房')
  await page.getByLabel('显示名称').press('Enter')
  await button(page, '下移').click()
  await button(page, '亮度控制').click()
  await expect(page.locator('.identity h3 button').nth(1)).toHaveText('书房')
  await page.locator('.device-name').nth(1).click()
  await button(page, '亮度校准').click()
  await page.locator('.knots input').nth(1).fill('60')
  await expect(button(page, '保存校准')).toBeDisabled()
  await page.locator('.knots input').nth(1).fill('19')
  await button(page, '保存校准').click()
  await button(page, '常规').click()
  await toggle(page, '在亮度面板中显示').click()
  await button(page, '亮度控制').click()
  await expect(page.locator('.device')).toHaveCount(1)
  await expect(page.locator('.device-name')).toHaveText('Surface Laptop')
})

test('identity follows the selected display after reordering and hiding its twin', async ({ page }) => {
  await open(page, 'page=displays&twins')
  await page.locator('.chooser button').nth(1).click()
  await button(page, '上移').click()
  await button(page, '识别此屏').click()
  await expect(page.getByRole('status')).toContainText('2 · DELL U2723QE')
  await page.locator('.chooser button').nth(1).click()
  await toggle(page, '在亮度面板中显示').click()
  await button(page, '亮度控制').click()
  await expect(page.locator('.device-name')).toHaveText('2 · DELL U2723QE')
})

test('advanced controls, raw command and power confirmations', async ({ page }) => {
  await open(page, 'hdr')
  await page.locator('.extras').first().click()
  await expect(page.locator('.more input[type=range]')).toHaveCount(3)
  await page.locator('.more input').first().press('End')
  await expect(page.locator('.more input').first()).toHaveValue('100')
  await button(page, '显示器设置').click()
  await button(page, 'DDC/CI').click()
  await button(page, '待机').click()
  await expect(page.getByRole('dialog')).toContainText('电源键')
  await page.keyboard.press('Escape')
  await button(page, '切换').click()
  await expect(page.getByRole('dialog')).toContainText('输入源')
  await page.keyboard.press('Escape')
  await page.locator('summary').click()
  await page.getByLabel('VCP 编号', { exact: true }).fill('0xfff')
  await expect(button(page, '发送')).toBeDisabled()
})

test('calibration points are draggable and cannot cross their neighbours', async ({ page }) => {
  await open(page, 'page=displays')
  await button(page, '亮度校准').click()
  const dot = page.locator('.knot').nth(2)
  const field = page.locator('.knots input').nth(2)
  const box = await dot.boundingBox()
  if (!box) throw Error('Missing calibration point')
  const x = box.x + box.width / 2,
    y = box.y + box.height / 2
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + 10, y - 165, { steps: 9 })
  await page.mouse.up()
  await expect(field).toHaveValue('74')
  await dot.press('ArrowDown')
  await expect(field).toHaveValue('73')
  await dot.press('Home')
  await expect(field).toHaveValue('26')
  await dot.press('Shift+ArrowUp')
  await expect(field).toHaveValue('31')
  await expect(dot).toHaveAttribute('aria-valuetext', '31%')
  await expect(button(page, '保存校准')).toBeEnabled()
  await button(page, '恢复线性').click()
  await expect(field).toHaveValue('50')
})

test('same-name displays are numbered, long labels clear the track', async ({ page }) => {
  await open(page, 'twins&panel')
  await expect(page.locator('.device-name')).toHaveText(['1 · DELL U2723QE', '2 · DELL U2723QE'])
  await open(page, 'long&panel')
  await page.keyboard.press('Tab')
  await page.locator('.device-name').first().focus()
  const hint = page.locator('.full-name').first()
  await expect(hint).toBeVisible()
  const h = await hint.boundingBox(),
    r = await level(page).boundingBox()
  expect(h!.y + h!.height).toBeLessThan(r!.y)
  await level(page).focus()
  await expect(hint).not.toBeVisible()
})

test('schedule drag, time-point editor, pause, idle and app rules', async ({ page }) => {
  await open(page, 'page=auto')
  await toggle(page, '按时间调节').click()
  await button(page, '暂停 1 小时').click()
  await button(page, '恢复').click()
  const p = page.locator('.point').first()
  const r = await p.boundingBox()
  if (!r) throw Error('Missing time point')
  await page.mouse.move(r.x + 13, r.y + 13)
  await page.mouse.down()
  await page.mouse.move(r.x + 13, r.y - 19, { steps: 5 })
  await page.mouse.up()
  await expect(p).not.toContainText('54%')
  await p.click()
  const dialog = page.getByRole('dialog')
  await dialog.locator('input[type=time]').fill('08:21')
  await dialog.getByRole('button', { name: '保存' }).click()
  await expect(page.locator('.points')).toContainText('08:21')
  await button(page, '添加时间点').click()
  await dialog.getByRole('button', { name: '保存' }).click()
  await expect(page.locator('.point')).toHaveCount(5)
  await toggle(page, '空闲时调暗').click()
  await button(page, '添加应用').click()
  await dialog.getByRole('textbox').fill('Code')
  await dialog.getByRole('button', { name: '保存' }).click()
  await expect(page.getByText('Code.exe')).toBeVisible()
})

test('custom key recording, rejection of duplicates and removal', async ({ page }) => {
  await open(page, 'page=shortcuts')
  await button(page, '添加快捷键').click()
  const modal = page.getByRole('dialog')
  await modal.getByRole('textbox').press('Control+Alt+ArrowUp')
  await modal.getByRole('button', { name: '保存' }).click()
  await expect(modal.getByRole('alert')).toBeVisible()
  await modal.getByRole('textbox').press('Control+Shift+Digit3')
  await modal.getByRole('button', { name: '保存' }).click()
  await expect(page.locator('.binding')).toHaveCount(4)
  await expect(page.locator('.binding').last()).toContainText('Shift')
  await button(page, '删除').last().click()
  await modal.getByRole('button', { name: '删除' }).click()
  await expect(page.locator('.binding')).toHaveCount(3)
})

test('the sidebar, browser title and quick panel use the selected product name', async ({ page }) => {
  await open(page)
  for (const [language, name] of [
    ['zh', '映昼'],
    ['zh-TW', '映晝'],
    ['en', 'Raymere'],
    ['ja', 'Raymere'],
  ]) {
    await page.locator('aside select').selectOption(language)
    await expect(page.locator('aside .brand span')).toHaveText(name)
    await expect(page).toHaveTitle(new RegExp('^' + name + ' · '))
  }
  for (const [language, name] of [
    ['zh', '映昼'],
    ['en', 'Raymere'],
  ]) {
    await open(page, 'panel&lang=' + language)
    await expect(page.locator('footer .subtle')).toHaveText(name)
  }
})

test('live theme, English, configuration export and reset', async ({ page }) => {
  await open(page, 'page=settings')
  await button(page, '暮色').click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await page.getByLabel('界面语言').selectOption('en')
  await expect(page.locator('h1')).toHaveText('Settings')
  const download = page.waitForEvent('download')
  await button(page, 'Export').click()
  expect((await download).suggestedFilename()).toBe('Raymere.json')
  await button(page, 'Reset').click()
  await page.getByRole('dialog').getByRole('button', { name: 'Reset' }).click()
  await expect(page.locator('h1')).toHaveText('设置')
})

test('tray panel exposes scene buttons and linked adjustments', async ({ page }) => {
  await open(page, 'panel&theme=dark')
  await button(page, '亮度绑定').click()
  await expect(level(page, 1)).toHaveValue('48')
  await level(page).press('ArrowLeft')
  await expect(level(page, 1)).toHaveValue('47')
  await button(page, '同步亮度').click()
  await expect(level(page, 1)).toHaveValue('71')
  await expect(button(page, '解除亮度绑定')).toHaveAttribute('aria-pressed', 'true')
  await page.locator('.quick button').last().click()
  await expect(level(page)).toHaveValue('15')
  await button(page, '让所有屏幕休眠').click()
  await expect(page.getByRole('dialog')).toContainText('唤醒')
  await page.keyboard.press('Escape')
  await expect(page.locator('.flyout')).toBeVisible()
})
test('60 and 40 become 75 and 50. Matching is independent of binding', async ({ page }) => {
  for (const view of ['', 'panel']) {
    await open(page, view)
    const input = async (index: number, value: number) => {
      await page.locator('.device button.value').nth(index).click()
      await page.locator('input.value').fill(String(value))
      await page.locator('input.value').press('Enter')
    }
    await input(0, 60)
    await input(1, 40)
    await (view ? button(page, '亮度绑定') : toggle(page, '亮度绑定')).click()
    await expect(level(page, 1)).toHaveValue('40')
    await input(0, 75)
    await expect(level(page, 1)).toHaveValue('50')
    await (view ? button(page, '解除亮度绑定') : toggle(page, '亮度绑定')).click()
    await button(page, '同步亮度').click()
    await expect(level(page, 1)).toHaveValue('75')
    await level(page, 1).press('ArrowLeft')
    await expect(level(page)).toHaveValue('75')
    await expect(level(page, 1)).toHaveValue('74')
  }
})
test('empty, unsupported, long names, focused controls', async ({ page }) => {
  await open(page, 'count=0')
  await expect(page.getByText('未找到显示器')).toBeVisible()
  await open(page, 'count=1&offline=all')
  await expect(page.locator('.unavailable')).toBeVisible()
  await expect(page.getByRole('slider')).toHaveCount(0)
  await open(page, 'panel&long')
  await page.keyboard.press('Tab')
  await page.locator('.device-name').first().focus()
  await expect(page.locator('.full-name').first()).toBeVisible()
  await expect(page.locator('.full-name').first()).toContainText('32UQ950-W')
})

test('sidebar and settings share all languages without changing brightness', async ({ page }) => {
  await open(page)
  const picker = page.locator('aside select')
  await expect(picker.locator('option')).toHaveText(Object.values(languages))
  const scene = page.locator('.quick button').first()
  await expect(scene).toHaveAttribute('title', '明亮 · 75%')
  await scene.click()
  const names = {
    'zh-TW': '明亮',
    en: 'Bright',
    ja: '明るめ',
    ko: '밝게',
    de: 'Hell',
    fr: 'Clair',
    es: 'Brillante',
    zh: '明亮',
  }
  for (const [code, name] of Object.entries(names)) {
    await picker.selectOption(code)
    await expect(page.locator('html')).toHaveAttribute('lang', code === 'zh' ? 'zh-CN' : code)
    await expect(scene).toHaveAttribute('title', name + ' · 75%')
    await expect(level(page)).toHaveValue('75')
    await expect(scene).toHaveAttribute('aria-pressed', 'true')
  }
  await button(page, '设置').click()
  await page.getByLabel('界面语言').selectOption('fr')
  await expect(page.locator('h1')).toHaveText('Paramètres')
  await expect(picker).toHaveValue('fr')
  await picker.selectOption('ja')
  await expect(page.locator('h1')).toHaveText('設定')
  await expect(page.locator('main select').first()).toHaveValue('ja')
  await page.reload()
  await expect(page.locator('.quick button').first()).toHaveAttribute('title', '明るめ · 75%')
  await open(page, 'panel&lang=de')
  await expect(page.locator('.quick button').first()).toHaveAttribute('title', 'Hell · 75%')
})
test('all pages fit minimum desktop width in every language', async ({ page }) => {
  test.setTimeout(60000)
  await page.setViewportSize({ width: 700, height: 506 })
  for (const lang of Object.keys(languages)) {
    await open(page, 'count=3&long&lang=' + lang)
    const pages = ['home', 'displays', 'presets', 'auto', 'shortcuts', 'settings']
    await expect(page.locator('button.nav')).toHaveCount(pages.length)
    for (const [index, name] of pages.entries()) {
      await page.locator('button.nav').nth(index).click()
      const over = await page.locator('.workspace').evaluate((el) => el.scrollWidth - el.clientWidth)
      expect(over, lang + ' / ' + name).toBeLessThanOrEqual(1)
    }
  }
})

test('accessibility scan for both brightness surfaces', async ({ page }) => {
  for (const view of ['theme=light', 'theme=dark', 'panel&theme=dark', 'panel&theme=light']) {
    await open(page, view)
    const analysis = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa']).analyze()
    const failures = analysis.violations.map((v) => [
      v.id,
      ...v.nodes.map((n) => n.failureSummary + ' ' + n.target.join(', ')),
    ])
    expect.soft(failures, view).toEqual([])
  }
})

test('accessibility scan for advanced settings and calibration controls', async ({ page }) => {
  test.setTimeout(60_000)
  for (const theme of ['light', 'dark']) {
    for (const section of ['displays', 'curve', 'ddc', 'presets', 'auto', 'shortcuts', 'settings']) {
      const displays = section === 'curve' || section === 'ddc'
      await open(page, 'theme=' + theme + '&page=' + (displays ? 'displays' : section))
      if (displays)
        await page
          .locator('.tabs button')
          .nth(section === 'curve' ? 1 : 2)
          .click()
      const analysis = await new AxeBuilder({ page })
        .withTags(['wcag2a', 'wcag2aa', 'wcag21aa'])
        .analyze()
      const failures = analysis.violations.map((v) => [
        v.id,
        ...v.nodes.map((n) => n.target.join(' ') + ' ' + n.failureSummary),
      ])
      expect.soft(failures, theme + ' ' + section).toEqual([])
    }
  }
})

test('forced colors and reduced motion retain keyboard controls', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active', reducedMotion: 'reduce' })
  await open(page, 'panel')
  await level(page).focus()
  await level(page).press('ArrowRight')
  await expect(level(page)).toHaveValue('73')
  await expect(level(page)).toBeFocused()
  await expect(level(page)).toBeVisible()
  const motion = await page
    .locator('.icon')
    .first()
    .evaluate((el) => getComputedStyle(el).transitionDuration)
  expect(motion).toBe('0s')
})

test('display picture changes only the selected twin and restores its assigned picture', async ({
  page,
}) => {
  await open(page, 'page=displays&twins')
  const changePicture = button(page, '更换图片')
  const cards = page.locator('.chooser button')
  const glass = page.locator('.device-art .glass')
  await expect(page.locator('.choices img')).toHaveCount(0)
  await cards.nth(1).click()
  await changePicture.click()
  await expect(page.locator('.choices img')).toHaveCount(8)
  await expect(button(page, '月下飞瀑')).toHaveAttribute('aria-pressed', 'true')
  await button(page, '春樱双鹤').click()
  await expect(glass.nth(0)).toHaveCSS('background-image', /screens\/0\.webp/)
  await expect(glass.nth(1)).toHaveCSS('background-image', /screens\/6\.webp/)
  await page.keyboard.press('Escape')
  await expect(changePicture).toBeFocused()
  await button(page, '上移').click()
  await button(page, '亮度控制').click()
  await expect(glass.first()).toHaveCSS('background-image', /screens\/6\.webp/)
  await button(page, '显示器').click()
  await changePicture.click()
  await button(page, '恢复默认').click()
  await expect(glass.first()).toHaveCSS('background-image', /screens\/1\.webp/)
  await expect(button(page, '恢复默认')).toBeDisabled()
})

test('eight paintings stay with their displays across reorder and navigation', async ({ page }) => {
  await open(page, 'page=displays&twins&count=8')
  const glass = page.locator('.device-art .glass')
  await expect(glass).toHaveCount(8)
  const pictures = () =>
    glass.evaluateAll((nodes) => nodes.map((el) => getComputedStyle(el).backgroundImage))
  const before = await pictures()
  expect(new Set(before).size).toBe(8)
  await glass.evaluateAll(async (nodes) => {
    for (const node of nodes) {
      const image = new Image()
      image.src = getComputedStyle(node).backgroundImage.slice(5, -2)
      await image.decode()
      if (image.naturalWidth !== 384) throw Error('Missing artwork')
    }
  })
  await page.locator('.chooser button').nth(1).click()
  await button(page, '上移').click()
  await expect.poll(pictures).toEqual([before[1], before[0], ...before.slice(2)])
  await button(page, '亮度控制').click()
  await expect.poll(pictures).toEqual([before[1], before[0], ...before.slice(2)])
})
