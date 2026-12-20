<script lang="ts">
  import { untrack } from 'svelte'
  import ArrowDown from '@lucide/svelte/icons/arrow-down'
  import ArrowUp from '@lucide/svelte/icons/arrow-up'
  import LocateFixed from '@lucide/svelte/icons/locate-fixed'
  import RotateCw from '@lucide/svelte/icons/rotate-cw'
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal'
  import Spline from '@lucide/svelte/icons/spline'
  import Cpu from '@lucide/svelte/icons/cpu'
  import Activity from '@lucide/svelte/icons/activity'
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw'
  import Power from '@lucide/svelte/icons/power'
  import RefreshCw from '@lucide/svelte/icons/refresh-cw'
  import {
    ui,
    t,
    sorted,
    displayName,
    hdrAction,
    hdrBusy,
    requestHdr,
    mon,
    updateMonitor,
    change,
    copy,
    retry,
    ask,
    notify,
    native,
    run,
    fail,
    clamp,
    probe,
    setControl,
    percent,
    flushControls,
  } from '../model.svelte'
  import { defaultMonitor, CONTRAST, VOLUME, INPUT, POWER, SDR, LIGHT, type Device } from '../types'
  import Screen from '../ui/Screen.svelte'
  import ArtworkPicker from '../ui/ArtworkPicker.svelte'
  import Toggle from '../ui/Toggle.svelte'
  import Empty from '../ui/Empty.svelte'
  import Slider from '../ui/Slider.svelte'
  import Value from '../ui/Value.svelte'

  let devices = $derived(sorted())
  let device = $derived(devices.find((d) => d.id === ui.selected) || devices[0])
  let tab = $state('basic')
  function checkLabel(d: Device) {
    switch (d.verification) {
      case 'checking':
      case 'pending':
      case 'reading':
        return t('处理中…', 'Pending…')
      case 'sent':
        return t('已提交，未回读', 'Sent without readback')
      case 'verified':
        return t('回读一致', 'Verified')
      case 'failed':
        return t('写入失败', 'Write failed')
      case 'mismatch':
        return t('设备读数与目标不一致', 'Display differs from target')
      case 'unreadable':
        return t('回读失败', 'Readback failed')
      default:
        return '—'
    }
  }
  function identify(d: Device) {
    if (native) void run('identify', { id: d.id })
    else notify(displayName(d) + ' · ' + d.width + ' × ' + d.height)
  }
  let customCode = $state('0x10')
  let raw = $state(50)
  let brightnessCode = $state('0x10')
  let draftCurve = $state(defaultMonitor().curve)
  let curveValid = $derived(
    draftCurve.every(
      (v, i, a) => Number.isInteger(v) && v >= 0 && v <= 100 && (i === 0 || v > a[i - 1]),
    ),
  )
  let draggingKnot = $state(-1)
  const low = (i: number) => (i ? draftCurve[i - 1] + 1 : 0)
  const high = (i: number) => (i < 4 ? draftCurve[i + 1] - 1 : 100)
  function moveKnot(e: PointerEvent, i: number) {
    const dot = e.currentTarget as SVGGElement
    if (draggingKnot !== i || !dot.hasPointerCapture(e.pointerId)) return
    const matrix = dot.ownerSVGElement?.getScreenCTM()
    if (!matrix) return
    const point = new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix.inverse())
    draftCurve[i] = clamp((142 - point.y) / 1.3, low(i), high(i))
  }
  function knotKey(e: KeyboardEvent, i: number) {
    const step = e.shiftKey ? 5 : 1
    const v = draftCurve[i]
    const values: Record<string, number> = {
      ArrowUp: v + step,
      ArrowRight: v + step,
      ArrowLeft: v - step,
      ArrowDown: v - step,
      PageUp: v + 10,
      PageDown: v - 10,
      Home: low(i),
      End: high(i),
    }
    if (!Object.hasOwn(values, e.key)) return
    e.preventDefault()
    draftCurve[i] = clamp(values[e.key], low(i), high(i))
  }
  let hex = (n: number) => '0x' + n.toString(16).toUpperCase().padStart(2, '0')
  let tabs = $derived([
    { id: 'basic', name: t('常规', 'General'), icon: SlidersHorizontal },
    { id: 'curve', name: t('亮度校准', 'Calibration'), icon: Spline },
    { id: 'ddc', name: 'DDC/CI', icon: Cpu },
    { id: 'stats', name: t('诊断', 'Diagnostics'), icon: Activity },
  ])
  let features = $derived(
    device
      ? [
          ...(device.ddc ? [CONTRAST, VOLUME].filter((f) => f !== device.code) : []),
          ...(device.values[SDR] ? [SDR] : []),
        ]
      : [],
  )
  const featureName = (n: number) =>
    n === CONTRAST
      ? t('对比度', 'Contrast')
      : n === VOLUME
        ? t('音量', 'Volume')
        : t('SDR 内容亮度', 'SDR white level')
  function control(device: Device, code: number, v: number) {
    const range = device.values[code]
    setControl(device, code, Math.round(range.min + (v * (range.max - range.min)) / 100))
  }
  function getCode(value: string) {
    if (!/^(0x[0-9a-f]{1,2}|\d{1,3})$/i.test(value.trim()) || Number(value) > 255) return -1
    return Number(value)
  }
  let code = $derived(getCode(customCode))
  let current = $derived(device?.values[code === device?.code ? LIGHT : code])
  let target = $derived(device?.id ?? '')
  let selectedGeneration = $derived(ui.snapshot.generation)
  // A rescan or unrelated preference change must not erase unsaved points.
  let savedCurve = $derived(mon(target).curve.join(','))
  let savedCode = $derived(mon(target).code)
  $effect(() => {
    if (target) draftCurve = savedCurve.split(',').map(Number)
  })
  $effect(() => {
    if (target) brightnessCode = hex(savedCode)
  })
  $effect(() => {
    if (tab !== 'ddc' || !target || !selectedGeneration) return
    untrack(() => {
      if (device.ddc) {
        for (const n of [CONTRAST, VOLUME, INPUT]) if (n !== device.code) probe(device, n)
      }
    })
  })
  function select(d: Device) {
    ui.selected = d.id
    customCode = '0x10'
    if (!d.ddc && tab === 'ddc' && !d.values[SDR]) tab = 'basic'
  }
  function reorder(d: Device, by: number) {
    const ids = devices.map((dev) => dev.id)
    const i = ids.indexOf(d.id)
    ids.splice(i, 1)
    ids.splice(i + by, 0, d.id)
    void change((c) => {
      ids.forEach((id, index) => {
        const m = c.monitors[id] ?? defaultMonitor()
        m.order = index + 1
        c.monitors[id] = m
      })
    })
  }
  async function saveCurve() {
    const curve = copy(draftCurve)
    if (await updateMonitor(device.id, (m) => (m.curve = curve)))
      notify(t('校准曲线已保存', 'Calibration saved'))
  }
  function setCode() {
    const v = getCode(brightnessCode)
    if (v < 0 || [0, 4, 5, 6, 8, 96, 214].includes(v)) return fail('settings.monitor')
    const d = device
    ask(
      t('更换亮度控制通道？', 'Change the brightness channel?'),
      t(
        '确认 {value} 是连续型亮度控制。切换后将重新检测显示器。',
        'Confirm that {value} is a continuous brightness feature. Displays will be scanned again.',
        hex(v),
      ),
      t('更换通道', 'Change channel'),
      () => {
        void updateMonitor(d.id, (m) => (m.code = v))
      },
    )
  }
  function confirmWrite(d: Device, feature: number, value: number) {
    if (!Number.isInteger(value) || value < 0 || value > 65535 || feature < 0) return fail('value.range')
    const generation = selectedGeneration
    const warning =
      feature === POWER
        ? t(
            '部分显示器需要按实体电源键才能再次唤醒。',
            'Some monitors require the physical power button to wake.',
          )
        : feature === INPUT
          ? t(
              '切换输入源后，当前电脑可能失去画面和控制连接。',
              'Switching inputs may disconnect video and control from this computer.',
            )
          : t(
              '请核对显示器的 VCP 说明。错误的指令可能修改设备设置或中断显示。',
              'Check your monitor documentation. An incorrect VCP value can change settings or interrupt video.',
            )
    ask(
      t('发送硬件指令？', 'Send hardware command?'),
      displayName(d) + ' · ' + hex(feature) + ' → ' + value + '。 ' + warning,
      t('确认发送', 'Send'),
      () => {
        if (ui.snapshot.scanning || generation !== ui.snapshot.generation || device?.id !== d.id)
          return fail('device.changed')
        setControl(device, feature, value, true)
        notify(t('指令已提交', 'Command submitted'))
      },
    )
  }
  const sourceName = (v: number) =>
    (
      ({
        1: 'VGA 1',
        2: 'VGA 2',
        3: 'DVI 1',
        4: 'DVI 2',
        15: 'DisplayPort 1',
        16: 'DisplayPort 2',
        17: 'HDMI 1',
        18: 'HDMI 2',
      }) as Record<number, string>
    )[v] || t('厂商定义', 'Vendor-specific')
  let source = $state(17)
</script>

<div class="padded">
  <header class="page-head">
    <div>
      <h1>{t('显示器', 'Displays')}</h1>
      <p>{t('管理显示顺序、校准亮度和硬件控制。', 'Arrange, calibrate and manage display hardware.')}</p>
    </div>
    <button class="secondary" onclick={retry} disabled={ui.snapshot.scanning}>
      <RotateCw class={ui.snapshot.scanning ? 'spinning' : ''} />{t('重新检测', 'Scan again')}
    </button>
  </header>
  {#if device}
    <div class="chooser">
      {#each devices as screen (screen.id)}
        <button aria-pressed={device.id === screen.id} onclick={() => select(screen)}>
          <Screen device={screen} small />
          <div class="grow">
            <h3 class="truncate" title={displayName(screen)}>{displayName(screen)}</h3>
            <small>
              {mon(screen.id).hidden
                ? t('已隐藏', 'Hidden')
                : screen.kind === 'wmi'
                  ? t('内置屏幕', 'Built-in')
                  : screen.connector} · {screen.width} × {screen.height}
            </small>
          </div>
        </button>
      {/each}
    </div>
    <div class="tabs">
      {#each tabs as item}
        <button
          class={{ current: tab === item.id }}
          aria-pressed={tab === item.id}
          onclick={() => (tab = item.id)}
        >
          <item.icon />{item.name}
        </button>
      {/each}
    </div>
    {#key device.id}
      {#if tab === 'basic'}
        <div class="group">
          <div class="setting">
            <div>
              <h3>{t('显示名称', 'Display name')}</h3>
              <small>{device.name}</small>
            </div>
            <input
              style="width:min(42%,255px)"
              aria-label={t('显示名称', 'Display name')}
              placeholder={device.name}
              value={mon(device.id).name}
              maxlength="64"
              onchange={(e) => {
                const text = e.currentTarget.value.trim()
                void updateMonitor(device.id, (m) => (m.name = text))
              }}
              onkeydown={(e) => {
                if (e.key === 'Enter') e.currentTarget.blur()
              }}
            />
          </div>
          <ArtworkPicker {device} />
          {#if devices.length > 1}
            <div class="setting">
              <div>
                <h3>{t('显示顺序', 'Display order')}</h3>
                <small>
                  {t('在控制中心和托盘中同步排序。', 'Used in the main window and tray panel.')}
                </small>
              </div>
              <div class="row">
                <button class="secondary" onclick={() => identify(device)}>
                  <LocateFixed />{t('识别此屏', 'Identify')}
                </button>
                <button
                  class="icon"
                  disabled={devices[0].id === device.id}
                  aria-label={t('上移', 'Move up')}
                  onclick={() => reorder(device, -1)}
                >
                  <ArrowUp />
                </button>
                <span>{devices.findIndex((d) => d.id === device.id) + 1} / {devices.length}</span>
                <button
                  class="icon"
                  disabled={devices.at(-1)?.id === device.id}
                  aria-label={t('下移', 'Move down')}
                  onclick={() => reorder(device, 1)}
                >
                  <ArrowDown />
                </button>
              </div>
            </div>
          {/if}
          <div class="setting">
            <div>
              <h3>{t('在亮度面板中显示', 'Show in brightness panels')}</h3>
              <small>
                {t(
                  '隐藏后不参与联动、场景与自动调节。',
                  'Hidden displays are excluded from linked controls, scenes and automation.',
                )}
              </small>
            </div>
            <Toggle
              label={t('在亮度面板中显示', 'Show in brightness panels')}
              checked={!mon(device.id).hidden}
              onchange={(v) => updateMonitor(device.id, (m) => (m.hidden = !v))}
            />
          </div>
          <div class="setting">
            <div>
              <h3>{t('亮度通道', 'Brightness channel')}</h3>
              <small>
                {device.width} × {device.height} · {device.refresh || '—'} Hz · {device.hdr
                  ? 'HDR'
                  : 'SDR'}
              </small>
            </div>
            <span class="tag">
              {device.kind === 'ddc'
                ? 'DDC/CI · ' + hex(device.code)
                : device.kind === 'wmi'
                  ? 'WMI'
                  : device.kind === 'sdr'
                    ? 'HDR / SDR'
                    : t('不可用', 'Unavailable')}
            </span>
          </div>
          <div class="setting">
            <div>
              <h3>Windows HDR</h3>
              <small>
                {device.hdrLimited
                  ? t('当前连接或系统策略受限', 'Limited by connection or policy')
                  : device.hdr
                    ? t('已开启', 'Enabled')
                    : device.hdrSupported === true
                      ? t('支持，未开启', 'Supported, off')
                      : device.hdrSupported === false
                        ? t('当前连接不支持', 'Unsupported on this connection')
                        : t('无法确认支持情况', 'Support unknown')}
              </small>
            </div>
            {#if device.hdrSwitchable && !device.hdrLimited}
              <button class="secondary" disabled={hdrBusy(device)} onclick={() => requestHdr(device)}>
                {ui.switchingHdr === device.id ? t('处理中…', 'Pending…') : hdrAction(device)}
              </button>
            {/if}
          </div>
        </div>
        {#if device.brightness === null}
          <p class="notice">
            {device.interrupted
              ? ui.snapshot.scanning
                ? t('正在恢复亮度控制…', 'Reconnecting brightness control…')
                : t('亮度连接中断，点击重试', 'Brightness connection lost. Click to retry.')
              : device.timedOut
                ? t(
                    '驱动响应超时。请确认屏幕处于唤醒状态，稍后重新检测。其他屏幕仍可调节。',
                    'Driver timed out. Wake the display, then scan again. Other displays are still available.',
                  )
                : device.connector === 'Internal' || device.kind === 'wmi'
                  ? t(
                      '尚未读到内屏的亮度。请确认 Windows 显示设置中可调节亮度，唤醒屏幕后重新检测。',
                      'Built-in brightness is unavailable. Check whether Windows Display settings can adjust brightness, wake the screen and scan again.',
                    )
                  : t(
                      '打开显示器的实体菜单，启用 DDC/CI 后重新检测。如果使用扩展坞，请尝试直连电脑。部分电视、虚拟显示器和转接器没有可用通道。',
                      'Enable DDC/CI in the monitor menu and scan again. If using a dock, try a direct cable. Some adapters, virtual displays and TVs do not expose brightness.',
                    )}
            {#if device.interrupted && !ui.snapshot.scanning}
              <button class="action" onclick={retry}>{t('重新检测', 'Retry')}</button>
            {/if}
          </p>
        {/if}
      {:else if tab === 'curve'}
        <p>
          {t(
            '上下拖动圆点或填写数值，设置滑杆各位置对应的实际亮度。保存后，下次调节时生效。',
            'Drag the points or edit the values to map the slider to hardware brightness. Save to use the curve on your next adjustment.',
          )}
        </p>
        <div class="curve">
          <svg
            viewBox="0 0 300 154"
            role="group"
            aria-label={t('亮度校准曲线', 'Brightness calibration curve')}
          >
            {#each [0, 1, 2, 3, 4] as i}
              <path
                d={'M10 ' + (142 - 32.5 * i) + 'H290M' + (10 + 70 * i) + ' 12V142'}
                stroke="var(--line)"
                stroke-width="1"
              />
            {/each}
            <path d="M10 142L290 12" stroke="var(--quiet)" stroke-dasharray="3 4" fill="none" />
            {#if curveValid}
              <polyline
                points={draftCurve.map((v, i) => 10 + 70 * i + ',' + (142 - 1.3 * v)).join(' ')}
                fill="none"
                stroke="var(--accent)"
                stroke-width="2.3"
              />
              {#each draftCurve as v, i}
                <g
                  class={['knot', { dragging: draggingKnot === i }]}
                  transform={'translate(' + (10 + 70 * i) + ' ' + (142 - 1.3 * v) + ')'}
                  role="slider"
                  tabindex="0"
                  aria-label={t('滑杆在 {value}% 时的实际亮度', 'Output at {value}%', i * 25)}
                  aria-valuenow={v}
                  aria-valuemin={low(i)}
                  aria-valuemax={high(i)}
                  aria-valuetext={v + '%'}
                  aria-orientation="vertical"
                  onpointerdown={(e) => {
                    if (e.button !== 0) return
                    draggingKnot = i
                    e.currentTarget.setPointerCapture(e.pointerId)
                  }}
                  onpointermove={(e) => moveKnot(e, i)}
                  onlostpointercapture={() => (draggingKnot = -1)}
                  onkeydown={(e) => knotKey(e, i)}
                >
                  <circle r="11" fill="transparent" class="hit" />
                  <circle r="4" fill="var(--canvas)" stroke="var(--handle)" stroke-width="2" />
                </g>
              {/each}
            {/if}
          </svg>
          <div class="knots">
            <div class="knot-head">
              <span>{t('滑杆位置', 'Slider')}</span><span>{t('实际亮度', 'Output')}</span>
            </div>
            {#each draftCurve as v, i}
              <label class={{ active: draggingKnot === i }}>
                <span>{i * 25}%</span><input
                  type="number"
                  min="0"
                  max="100"
                  bind:value={draftCurve[i]}
                  aria-label={t('滑杆在 {value}% 时的实际亮度', 'Output at {value}%', i * 25)}
                /><span>%</span>
              </label>
            {/each}
          </div>
        </div>
        {#if !curveValid}<p class="danger">
            {t('请输入从小到大的五个整数，范围 0–100。', 'Use five increasing integers from 0 to 100.')}
          </p>{/if}
        <div class="spread">
          <button class="subtle" onclick={() => (draftCurve = defaultMonitor().curve)}>
            <RotateCcw />{t('恢复线性', 'Reset to linear')}
          </button>
          <button class="primary" disabled={!curveValid} onclick={saveCurve}>
            {t('保存校准', 'Save calibration')}
          </button>
        </div>
      {:else if tab === 'ddc'}
        {#if !device.ddc && !features.length}
          <p class="notice">
            {t(
              '此屏幕没有可用的 DDC/CI 通道。内置屏幕通常通过 WMI 调节亮度。',
              'No DDC/CI channel. Built-in screens usually use WMI for brightness.',
            )}
          </p>
        {/if}
        {#each features as feature}
          {const r = $derived(device.values[feature])}
          <div class="setting">
            <div>
              <h3>{featureName(feature)}</h3>
              <small>
                {feature === SDR
                  ? t('实验性 · 仅 HDR 开启时可用', 'Experimental · HDR only')
                  : 'VCP ' + hex(feature)}
              </small>
            </div>
            {#if device.errors[feature]}
              <button
                class="subtle"
                title={device.errors[feature]}
                onclick={() => probe(device, feature)}
              >
                <RefreshCw />{t('不支持或未响应 · 重试', 'Unavailable · Retry')}
              </button>
            {:else if r && r.max > r.min}
              <div class="row feature">
                <Slider
                  label={featureName(feature)}
                  value={percent(r)}
                  oninput={(v) => control(device, feature, v)}
                  oncommit={flushControls}
                />
                <Value
                  small
                  label={featureName(feature)}
                  value={percent(r)}
                  oninput={(v) => {
                    control(device, feature, v)
                    flushControls()
                  }}
                />
              </div>
            {:else}<small>
                {device.pending[feature]
                  ? t('正在读取…', 'Reading…')
                  : t('没有可用范围', 'No range reported')}
              </small>{/if}
          </div>
        {/each}
        {#if device.ddc}
          <div class="setting">
            <div>
              <h3>{t('输入源', 'Input source')}</h3>
              <small>
                {device.values[INPUT]
                  ? sourceName(device.values[INPUT].value) + ' · ' + hex(device.values[INPUT].value)
                  : t('VCP 0x60 · 依设备而异', 'VCP 0x60 · Device-specific')}
              </small>
            </div>
            <div class="row">
              <select aria-label={t('输入源', 'Input source')} bind:value={source}>
                {#each [17, 18, 15, 16, 3, 4, 1, 2] as v}<option value={v}>
                    {sourceName(v)}
                  </option>{/each}
              </select>
              <button class="secondary" onclick={() => confirmWrite(device, INPUT, source)}>
                {t('切换', 'Switch')}
              </button>
            </div>
          </div>
          <div class="setting">
            <div>
              <h3>{t('显示器电源', 'Display power')}</h3>
              <small>VCP 0xD6</small>
            </div>
            <div class="row">
              <button class="secondary" onclick={() => confirmWrite(device, POWER, 4)}>
                <Power />{t('待机', 'Standby')}
              </button>
              <button class="secondary" onclick={() => confirmWrite(device, POWER, 1)}>
                {t('唤醒', 'Wake')}
              </button>
            </div>
          </div>
          <details>
            <summary>{t('高级 VCP 控制', 'Advanced VCP controls')}</summary>
            <div class="setting">
              <h3>{t('亮度 VCP 编号', 'Brightness VCP code')}</h3>
              <div class="row">
                <input
                  class="hex"
                  aria-label={t('亮度 VCP 编号', 'Brightness VCP code')}
                  bind:value={brightnessCode}
                />
                <button
                  class="secondary"
                  onclick={setCode}
                  disabled={getCode(brightnessCode) === device.code}
                >
                  {t('更换', 'Change')}
                </button>
              </div>
            </div>
            <div class="setting wrap">
              <div>
                <h3>{t('读取或发送原始值', 'Raw VCP values')}</h3>
                <small>
                  {t('支持十六进制编号，如 0x12。', 'Hex codes such as 0x12 are supported.')}
                </small>
              </div>
              <div class="row wrap">
                <input class="hex" aria-label={t('VCP 编号', 'VCP code')} bind:value={customCode} />
                <button class="secondary" disabled={code < 0} onclick={() => probe(device, code)}>
                  {t('读取', 'Read')}
                </button>
                <input
                  type="number"
                  min="0"
                  max="65535"
                  aria-label={t('原始值', 'Raw value')}
                  bind:value={raw}
                />
                <button
                  class="secondary"
                  disabled={code < 0}
                  onclick={() => confirmWrite(device, code, raw)}
                >
                  {t('发送', 'Send')}
                </button>
              </div>
            </div>
            {#if current}<p class="selectable">
                {hex(code)} · {t('当前值 ', 'Value ')}{current.value} / {current.max || '—'}
              </p>{/if}
          </details>
          {#each Object.entries(device.errors).filter(([k]) => !features.includes(Number(k))) as [key, error]}
            <p class="notice danger selectable">
              {key === String(LIGHT) ? hex(device.code) : hex(+key)} · {error}
            </p>
          {/each}
        {/if}
      {:else}
        <div class="stack">
          <div class="spread wrap">
            <h2>{t('设备标识', 'Device identifier')}</h2>
            <span class="tag">{device.kind.toUpperCase()}</span>
          </div>
          <code class="notice">{device.id}</code>
          {#if device.brightnessError}
            <code class="notice selectable">
              {t('亮度通道', 'Brightness channel')} · {device.brightnessError}
            </code>
          {/if}
          <div class="spread wrap">
            <span>{t('设备匹配', 'Display matching')}</span>
            <strong>
              {device.identity === 'serial'
                ? t('唯一序列号', 'Unique serial')
                : device.identity === 'mirrored'
                  ? t('镜像输出，已停用 DDC', 'Mirrored, DDC disabled')
                  : device.identity === 'demo'
                    ? t('演示', 'Demo')
                    : t('按接口匹配，换线后请核对', 'Port based. Check after reconnecting.')}
            </strong>
          </div>
          {#if device.brightness !== null}
            <div class="setting">
              <div>
                <h3>{t('写入后回读', 'Verify brightness writes')}</h3>
                <small>
                  {t(
                    '调节停止后读取一次设备亮度。若设备响应缓慢，可关闭。',
                    'Read brightness once after adjustment stops. Disable for slow displays.',
                  )}
                </small>
              </div>
              <Toggle
                label={t('写入后回读', 'Verify brightness writes')}
                checked={!!mon(device.id).verifyWrites}
                onchange={(v) => updateMonitor(device.id, (m) => (m.verifyWrites = v))}
              />
            </div>
            <div class="stats">
              <div class="spread">
                <span>{t('目标原始值', 'Raw target')}</span><strong>{device.requestedRaw ?? '—'}</strong>
              </div>
              <div class="spread">
                <span>{t('最近回读', 'Last reading')}</span><strong>{device.observedRaw ?? '—'}</strong>
              </div>
              <div class="spread">
                <span>{t('写入后回读', 'Verify brightness writes')}</span><strong>
                  {checkLabel(device)}
                </strong>
              </div>
              <div class="spread">
                <span>{t('发送间隔', 'Write interval')}</span><strong>
                  {device.stats.intervalMs ? device.stats.intervalMs + ' ms' : '—'}
                </strong>
              </div>
            </div>
          {/if}
          <div class="stats">
            {#each [[t('已提交调节', 'Submitted'), device.stats.submitted], [t('合并的中间值', 'Merged samples'), device.stats.merged], [t('写入任务', 'Write jobs'), device.stats.writes], [t('上次写入耗时', 'Last write time'), device.stats.writes ? device.stats.lastMs + ' ms' : '—'], [t('重试次数', 'Retries'), device.stats.retries], [t('失败次数', 'Failures'), device.stats.failures]] as pair}
              <div class="spread"><span>{pair[0]}</span><strong>{pair[1]}</strong></div>
            {/each}
          </div>
          <p>
            {t(
              '本次运行期间统计。写入耗时仅指驱动调用，包含重试等待，不代表屏幕实际变亮的时间。',
              'Session data. Driver time includes retry waits and excludes panel response time.',
            )}
          </p>
        </div>
      {/if}
    {/key}
  {/if}
  {#if !device}<Empty />{/if}
</div>

<style>
  .chooser {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin: 0 0 24px;
  }
  .chooser button {
    flex: 1 1 220px;
    text-align: left;
    gap: 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 14px 18px;
    max-width: 100%;
    min-width: 0;
  }
  .chooser button:hover {
    background: var(--hover);
  }
  .chooser button[aria-pressed='true'] {
    background: var(--paper);
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--halo);
  }
  .tabs {
    display: flex;
    align-items: center;
    gap: 22px;
    border-bottom: 1px solid var(--line);
    margin-bottom: 17px;
    overflow-x: auto;
  }
  .tabs button {
    padding: 10px 4px 12px;
    font-weight: 600;
    color: var(--muted);
    border-radius: 0;
    position: relative;
    font-size: 13px;
    white-space: nowrap;
  }
  .tabs button.current {
    color: var(--accent-text);
  }
  .tabs button:hover {
    color: var(--ink);
  }
  .tabs button.current::after {
    content: '';
    position: absolute;
    bottom: 0;
    inset-inline: 0;
    height: 2px;
    background: var(--accent);
  }
  .tabs :global(svg) {
    width: 16px;
    height: 16px;
  }
  .curve {
    display: flex;
    gap: 32px;
    align-items: center;
    margin: 18px 0;
    padding: 20px;
    background: var(--soft);
    border-radius: 14px;
  }
  .curve svg {
    flex: 1;
    width: 0;
    max-height: 226px;
    overflow: visible;
  }
  .knot {
    touch-action: none;
    cursor: ns-resize;
    outline: none;
  }
  .knot:hover .hit,
  .knot.dragging .hit,
  .knot:focus-visible .hit {
    fill: var(--halo);
  }
  .knot:focus-visible .hit {
    stroke: var(--accent-text);
    stroke-width: 1;
  }
  .knots .active {
    color: var(--accent-text);
    font-weight: 700;
  }
  .knots {
    display: grid;
    gap: 8px;
  }
  .knot-head {
    display: flex;
    gap: 14px;
    font-size: 11.5px;
    color: var(--muted);
    font-weight: 620;
    white-space: nowrap;
  }
  .knots input {
    height: 31px;
    width: 72px;
  }
  .knots span:first-child {
    width: 42px;
    font-variant-numeric: tabular-nums;
  }
  .feature {
    width: min(58%, 330px);
  }
  details {
    margin: 21px 0;
  }
  summary {
    font-weight: 650;
    cursor: pointer;
    padding: 6px 0;
  }
  .hex {
    width: 74px;
  }
  .stats .spread {
    padding: 11px 0;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
    color: var(--body);
  }
  .stats strong {
    font-size: 14px;
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }
  @container (max-width:580px) {
    .tabs {
      gap: 12px;
    }
    .tabs button {
      padding-inline: 3px;
    }
    .tabs :global(svg) {
      display: none;
    }
    .setting {
      flex-wrap: wrap;
      gap: 10px;
    }
    .curve {
      gap: 13px;
      padding: 12px;
    }
    .knots input {
      width: 54px;
    }
  }
</style>
