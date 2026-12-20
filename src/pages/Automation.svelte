<script lang="ts">
  import Sun from '@lucide/svelte/icons/sun'
  import Moon from '@lucide/svelte/icons/moon'
  import Clock3 from '@lucide/svelte/icons/clock-3'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import Plus from '@lucide/svelte/icons/plus'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Sunrise from '@lucide/svelte/icons/sunrise'
  import Sunset from '@lucide/svelte/icons/sunset'
  import Timer from '@lucide/svelte/icons/timer'
  import AppWindow from '@lucide/svelte/icons/app-window'
  import Check from '@lucide/svelte/icons/check'
  import X from '@lucide/svelte/icons/x'
  import MapPin from '@lucide/svelte/icons/map-pin'
  import {
    ui,
    t,
    clock,
    hour,
    manual,
    paused,
    togglePause,
    change,
    copy,
    clamp,
    displayName,
    active,
    sceneName,
    ask,
    notify,
  } from '../model.svelte'
  import type { Point, Levels } from '../types'
  import Toggle from '../ui/Toggle.svelte'
  import Modal from '../ui/Modal.svelte'
  import Slider from '../ui/Slider.svelte'
  import Value from '../ui/Value.svelte'

  let cfg = $derived(ui.cfg.schedule)
  let selected = $state('')
  let editor = $state<Point | null>(null)
  let editing = $state(-1)
  let separate = $state(false)
  let error = $state('')
  let busy = $state(false)
  let profile = $state<{ program: string; preset: string } | null>(null)
  let profileIndex = $state(-1)
  let coords = $state<{ lat: number; lon: number } | null>(null)
  let temporary = $state<{ index: number; level: number } | null>(null)
  let isOn = $derived(cfg.enabled || ui.cfg.idle.enabled || ui.cfg.profiles.length > 0)
  let points = $derived(
    cfg.points
      .map((p, i) => ({
        original: i,
        minute: p.anchor === 'clock' || !p.anchor ? p.minute : (ui.automation.times[i] ?? p.minute),
        level: temporary?.index === i ? temporary.level : (p.values[selected] ?? p.level),
        anchor: p.anchor,
        offset: p.offset,
      }))
      .sort((a, b) => a.minute - b.minute),
  )
  let nowMinute = $derived(new Date(ui.now).getHours() * 60 + new Date(ui.now).getMinutes())
  let next = $derived(points.find((p) => p.minute > nowMinute) ?? points[0])
  function xy(x: number, y: number) {
    return ((x / 1440) * 640).toFixed(2) + ',' + ((100 - y) * 1.24 + 6).toFixed(2)
  }
  function curve() {
    const first = points[0],
      last = points.at(-1)!
    const hour0 = cfg.smooth
      ? last.level +
        ((first.level - last.level) * (1440 - last.minute)) /
          Math.max(1, 1440 - last.minute + first.minute)
      : last.level
    let path = 'M' + xy(0, hour0)
    let previous = hour0
    for (const p of points) {
      if (!cfg.smooth) path += 'L' + xy(p.minute, previous)
      path += 'L' + xy(p.minute, p.level)
      previous = p.level
    }
    return path + 'L' + xy(1440, hour0)
  }
  function addPoint(i = -1) {
    editing = i
    error = ''
    let m = 720
    while (cfg.points.some((p) => p.minute === m)) m = (m + 15) % 1440
    editor =
      i < 0 ? { anchor: 'clock', minute: m, offset: 0, level: 65, values: {} } : copy(cfg.points[i])
    separate = Object.keys(editor.values).length > 0
  }
  async function savePoint() {
    if (!editor || busy) return
    const p = copy(editor)
    if (
      cfg.points.some(
        (item, i) =>
          i !== editing &&
          item.anchor === p.anchor &&
          (p.anchor === 'clock' ? p.minute === item.minute : p.offset === item.offset),
      )
    ) {
      error = t('该时间已存在，请调整后再保存。', 'This time is already in use.')
      return
    }
    if (!separate) p.values = {}
    else for (const d of active()) p.values[d.id] ??= p.level
    busy = true
    const ok = await change((s) => {
      if (editing < 0) s.schedule.points.push(p)
      else s.schedule.points[editing] = p
    })
    busy = false
    if (ok) editor = null
    else error = ui.toast
  }
  const toMinutes = (text: string) => {
    const [h, m] = text.split(':').map(Number)
    return h * 60 + m
  }
  function editProfile(i = -1) {
    profileIndex = i
    error = ''
    profile = i < 0 ? { program: '', preset: ui.cfg.presets[0].id } : copy(ui.cfg.profiles[i])
  }
  async function saveProfile() {
    if (!profile || busy) return
    const p = copy(profile)
    const exe = p.program.trim()
    if (!exe || /[\\/:*?"<>|]/.test(exe)) {
      error = t('请输入程序文件名，例如 Code.exe。', 'Enter an app filename such as Code.exe.')
      return
    }
    p.program = exe.toLowerCase().endsWith('.exe') ? exe : exe + '.exe'
    if (
      ui.cfg.profiles.some(
        (r, i) => i !== profileIndex && r.program.toLowerCase() === p.program.toLowerCase(),
      )
    ) {
      error = t('此应用已有规则。', 'This app already has a rule.')
      return
    }
    busy = true
    const ok = await change((s) => {
      if (profileIndex < 0) s.profiles.push(p)
      else s.profiles[profileIndex] = p
    })
    busy = false
    if (ok) profile = null
    else error = ui.toast
  }
  let chart!: HTMLElement
  let dragging: { id: number; index: number; y: number; moved: boolean } | null = null
  function down(event: PointerEvent, i: number) {
    if (!event.isPrimary || event.button !== 0 || dragging) return
    const node = event.currentTarget as HTMLElement
    node.setPointerCapture(event.pointerId)
    dragging = { id: event.pointerId, index: i, y: event.clientY, moved: false }
  }
  function move(event: PointerEvent) {
    if (!dragging || dragging.id !== event.pointerId) return
    if (!dragging.moved && Math.abs(event.clientY - dragging.y) < 3) return
    const rect = chart.getBoundingClientRect()
    dragging.moved = true
    temporary = {
      index: dragging.index,
      level: clamp(100 - (((event.clientY - rect.top) * 136) / rect.height - 6) / 1.24),
    }
  }
  function up(e: PointerEvent) {
    if (!dragging || dragging.id !== e.pointerId) return
    const i = dragging.index
    if (dragging.moved && temporary) {
      const v = temporary.level
      void change((s) => {
        if (selected) s.schedule.points[i].values[selected] = v
        else s.schedule.points[i].level = v
      })
    } else addPoint(i)
    temporary = null
    dragging = null
  }
  function removePoint(i: number) {
    ask(
      t('删除时间点？', 'Delete time point?'),
      t('其余时间点会自动衔接。', 'The adjacent levels will be joined.'),
      t('删除', 'Delete'),
      () => void change((s) => s.schedule.points.splice(i, 1)),
    )
  }
</script>

<div class="padded">
  <header class="page-head">
    <div>
      <h1>{t('自动调节', 'Automation')}</h1>
      <p>
        {#if paused()}{t('已暂停至 ', 'Paused until ')}{hour(ui.automation.pausedUntil)}
        {:else if manual()}{t('手动亮度保持到 ', 'Manual level held until ')}{hour(
            ui.automation.manualUntil,
          )}
        {:else if cfg.enabled && next}{t('下一次调节 ', 'Next point ')}{clock(next.minute)} · {next.level}%
        {:else}{t(
            '让亮度随时间、使用状态和前台应用变化。',
            'Adapt brightness to the time, inactivity and foreground app.',
          )}{/if}
      </p>
    </div>
    {#if isOn || paused()}<button class="secondary" onclick={() => togglePause()}>
        {#if paused()}<Play />{t('恢复', 'Resume')}{:else if manual()}<Play />{t(
            '恢复计划',
            'Resume schedule',
          )}{:else}<Pause />{t('暂停 1 小时', 'Pause 1 hour')}{/if}
      </button>{/if}
  </header>
  <section class="group">
    <div class="section-head">
      <h2 class="row"><Clock3 />{t('按时间调节', 'Daily schedule')}</h2>
      <Toggle
        label={t('按时间调节', 'Daily schedule')}
        checked={cfg.enabled}
        onchange={(v) => change((s) => (s.schedule.enabled = v))}
      />
    </div>
    <div class="planner">
      <div class="spread chart-actions">
        <div class="segmented">
          <button aria-pressed={cfg.smooth} onclick={() => change((s) => (s.schedule.smooth = true))}>
            {t('渐变', 'Gradual')}
          </button>
          <button aria-pressed={!cfg.smooth} onclick={() => change((s) => (s.schedule.smooth = false))}>
            {t('定时', 'Steps')}
          </button>
        </div>
        <select aria-label={t('曲线目标', 'Schedule display')} bind:value={selected}>
          <option value="">{t('默认曲线', 'Default curve')}</option>
          {#each active() as d}<option value={d.id}>{displayName(d)}</option>{/each}
        </select>
      </div>
      <div class="photo">
        <div class="chart" bind:this={chart}>
          <svg aria-hidden="true" viewBox="0 0 640 136" preserveAspectRatio="none">
            <defs>
              <linearGradient id="daylight" x1="0" x2="0" y1="0" y2="1">
                <stop offset="0%" stop-color="var(--accent)" stop-opacity=".26" />
                <stop offset="100%" stop-color="var(--track-from)" stop-opacity=".025" />
              </linearGradient>
            </defs>
            {#each [6, 37, 68, 99, 130] as y}<path
                d={'M0 ' + y + 'H640'}
                fill="none"
                stroke="var(--line)"
                stroke-width="1"
                vector-effect="non-scaling-stroke"
                stroke-dasharray={y === 130 ? 'none' : '3 4'}
              />{/each}
            <path d={curve() + 'L640 130H0Z'} fill="url(#daylight)" />
            <path
              d={curve()}
              fill="none"
              stroke="var(--accent)"
              stroke-linejoin="round"
              stroke-width="2.4"
              vector-effect="non-scaling-stroke"
            />
            <path
              d={'M' + (nowMinute * 640) / 1440 + ' 3v127'}
              stroke="var(--muted)"
              stroke-dasharray="3 3"
              vector-effect="non-scaling-stroke"
            />
          </svg>
          {#each points as p (p.original)}
            <button
              class={['point', { moving: temporary?.index === p.original }]}
              style:left={(p.minute * 100) / 1440 + '%'}
              style:top={(((100 - p.level) * 1.24 + 6) * 100) / 136 + '%'}
              aria-label={clock(p.minute) + ' · ' + p.level + '%'}
              title={t('拖动调节，单击编辑', 'Drag to adjust or click to edit')}
              onpointerdown={(e) => down(e, p.original)}
              onpointermove={move}
              onpointerup={up}
              onpointercancel={() => {
                temporary = null
                dragging = null
              }}
              onclick={(e) => {
                if (e.detail === 0) addPoint(p.original)
              }}
            >
              <span class={{ below: p.level > 78 }}>{p.level}%</span>
            </button>
          {/each}
        </div>
        <div class="spread axis">
          <span>00:00</span><span>06:00</span><span>12:00</span><span>18:00</span><span>24:00</span>
        </div>
      </div>
    </div>
    <div class="points">
      {#each points as p (p.original)}
        <div class="pill">
          <button onclick={() => addPoint(p.original)}>
            {#if p.anchor === 'sunrise'}<Sunrise />{:else if p.anchor === 'sunset'}<Sunset
              />{:else if p.minute >= 1140 || p.minute < 360}<Moon />{:else}<Sun />{/if}
            {clock(p.minute)} <span>{p.level}%</span>
          </button>
          {#if points.length > 2}
            <button
              class="remove"
              aria-label={t('删除时间点 ', 'Delete point ') + clock(p.minute)}
              title={t('删除时间点', 'Delete point')}
              onclick={() => removePoint(p.original)}
            >
              <X />
            </button>
          {/if}
        </div>
      {/each}
      <button
        class="icon"
        disabled={points.length >= 24}
        aria-label={t('添加时间点', 'Add time point')}
        title={t('添加时间点', 'Add time point')}
        onclick={() => addPoint()}
      >
        <Plus />
      </button>
    </div>
    <div class="spread tip">
      <small>
        {t(
          '拖动圆点调节亮度，点击编辑时间。手动亮度保持到下一个时间点。',
          'Drag a point to adjust it. Manual changes hold until the next point.',
        )}
      </small>
      <button
        class="subtle"
        onclick={() => {
          error = ''
          coords = { lat: cfg.latitude, lon: cfg.longitude }
        }}
      >
        <MapPin />{t('日出日落', 'Sun times')}
      </button>
    </div>
  </section>
  <section class="group">
    <div class="section-head">
      <h2 class="row"><Timer />{t('空闲时调暗', 'Dim when idle')}</h2>
      <Toggle
        label={t('空闲时调暗', 'Dim when idle')}
        checked={ui.cfg.idle.enabled}
        onchange={(v) => change((s) => (s.idle.enabled = v))}
      />
    </div>
    <div class="setting">
      <label>
        {t('空闲时长', 'After')}
        <input
          type="number"
          min="1"
          max="720"
          value={ui.cfg.idle.minutes}
          onchange={(e) => {
            const n = clamp(+e.currentTarget.value, 1, 720)
            e.currentTarget.value = String(n)
            void change((s) => (s.idle.minutes = n))
          }}
        />
        {t('分钟', 'minutes')}
      </label>
      <div class="row idle">
        <Slider
          small
          label={t('空闲亮度', 'Idle brightness')}
          value={ui.cfg.idle.level}
          oninput={(v) => (ui.cfg.idle.level = v)}
          oncommit={() => change(() => {})}
        />
        <Value
          small
          label={t('空闲亮度', 'Idle brightness')}
          value={ui.cfg.idle.level}
          oninput={(v) => change((s) => (s.idle.level = v))}
        />
      </div>
    </div>
    <small>
      {t(
        '只调暗更亮的屏幕，恢复操作时还原原有亮度。',
        'Only dims brighter screens. Previous levels return when you are active.',
      )}
    </small>
  </section>
  <section class="group">
    <div class="section-head">
      <h2 class="row"><AppWindow />{t('应用场景', 'App profiles')}</h2>
      <button
        class="subtle"
        disabled={!ui.cfg.presets.length || ui.cfg.profiles.length >= 64}
        onclick={() => editProfile()}
      >
        <Plus />{t('添加应用', 'Add app')}
      </button>
    </div>
    <p>
      {t(
        '指定的程序位于前台时应用场景，离开后恢复。只在本机匹配程序文件名。',
        'Apply a scene while an app is in front. Only the executable name is compared locally.',
      )}
    </p>
    {#each ui.cfg.profiles as r, i}
      {const p = $derived(ui.cfg.presets.find((s) => s.id === r.preset))}
      <div class="setting">
        <h3 class="truncate">{r.program}</h3>
        <div class="actions">
          <span>{p ? sceneName(p) : '—'}</span>
          <button
            class="icon small"
            aria-label={t('编辑规则', 'Edit rule')}
            onclick={() => editProfile(i)}
          >
            <Pencil />
          </button>
          <button
            class="icon small danger"
            aria-label={t('删除规则', 'Delete rule')}
            onclick={() =>
              ask(
                t('删除应用规则？', 'Delete profile?'),
                r.program,
                t('删除', 'Delete'),
                () => void change((s) => s.profiles.splice(i, 1)),
              )}
          >
            <Trash2 />
          </button>
        </div>
      </div>
    {/each}
  </section>
</div>
{#if editor}
  <Modal
    title={editing < 0 ? t('添加时间点', 'Add point') : t('编辑时间点', 'Edit point')}
    close={() => (editor = null)}
  >
    <form
      class="stack"
      onsubmit={(e) => {
        e.preventDefault()
        void savePoint()
      }}
    >
      <div class="row">
        <label class="field grow">
          {t('依据', 'Anchor')}
          <select bind:value={editor.anchor}>
            <option value="clock">{t('固定时间', 'Clock time')}</option><option value="sunrise">
              {t('日出', 'Sunrise')}
            </option><option value="sunset">{t('日落', 'Sunset')}</option>
          </select>
        </label>
        <label class="field">
          {editor.anchor === 'clock' ? t('时间', 'Time') : t('备用时间', 'Fallback')}
          <input
            type="time"
            required
            value={clock(editor.minute)}
            onchange={(e) => {
              if (editor && e.currentTarget.value) editor.minute = toMinutes(e.currentTarget.value)
            }}
          />
        </label>
      </div>
      {#if editor.anchor !== 'clock'}
        <label>
          {t('偏移分钟', 'Minute offset')}<input
            type="number"
            min="-180"
            max="180"
            required
            bind:value={editor.offset}
          />
        </label>
        <small>
          {t('日出日落坐标', 'Sun coordinates')} · {cfg.latitude}, {cfg.longitude} · {t(
            '极昼极夜使用备用时间',
            'Fallback for polar regions',
          )}
        </small>
      {/if}
      <div>
        <div class="spread">
          {t('默认亮度', 'Default level')}<Value
            small
            label={t('默认亮度', 'Default level')}
            value={editor.level}
            oninput={(v) => {
              if (editor) editor.level = v
            }}
          />
        </div>
        <Slider
          label={t('默认亮度', 'Default level')}
          value={editor.level}
          oninput={(v) => {
            if (editor) editor.level = v
          }}
        />
      </div>
      {#if active().length || separate}
        <div class="spread">
          {t('分别设置每块屏幕', 'Per-display levels')}<Toggle
            small
            label={t('分屏设置', 'Per display')}
            checked={separate}
            onchange={(v) => (separate = v)}
          />
        </div>
      {/if}
      {#if separate}{#each active() as d}
          <div>
            <div class="spread">
              <span class="truncate">{displayName(d)}</span><strong>
                {editor.values[d.id] ?? editor.level}%
              </strong>
            </div>
            <Slider
              small
              label={displayName(d)}
              value={editor.values[d.id] ?? editor.level}
              oninput={(v) => {
                if (editor) editor.values[d.id] = v
              }}
            />
          </div>
        {/each}{/if}
      {#if error}<small class="danger">{error}</small>{/if}
      <div class="row end">
        <button type="button" class="secondary" onclick={() => (editor = null)}>
          {t('取消', 'Cancel')}
        </button><button class="primary" disabled={busy}><Check />{t('保存', 'Save')}</button>
      </div>
    </form>
  </Modal>
{/if}
{#if profile}
  <Modal title={t('应用场景', 'App profile')} close={() => (profile = null)}>
    <form
      class="stack"
      onsubmit={(e) => {
        e.preventDefault()
        void saveProfile()
      }}
    >
      <label class="field">
        {t('程序文件名', 'Executable name')}<input
          placeholder="Code.exe"
          maxlength="240"
          required
          bind:value={profile.program}
        />
      </label>
      <label class="field">
        {t('使用场景', 'Apply scene')}<select bind:value={profile.preset}>
          {#each ui.cfg.presets as s}<option value={s.id}>{sceneName(s)}</option>{/each}
        </select>
      </label>
      {#if error}<small class="danger">{error}</small>{/if}
      <div class="row end">
        <button type="button" class="secondary" onclick={() => (profile = null)}>
          {t('取消', 'Cancel')}
        </button><button class="primary" disabled={busy}><Check />{t('保存', 'Save')}</button>
      </div>
    </form>
  </Modal>
{/if}
{#if coords}
  <Modal title={t('日出日落', 'Sunrise and sunset')} close={() => (coords = null)}>
    <form
      class="stack"
      onsubmit={async (e) => {
        e.preventDefault()
        const v = coords
        if (
          v &&
          (await change((s) => {
            s.schedule.latitude = v.lat
            s.schedule.longitude = v.lon
          }))
        )
          coords = null
        else error = ui.toast
      }}
    >
      <p>
        {t(
          '按本机时区和下方坐标离线估算。在时间点中选择「日出」或「日落」即可生效。默认坐标为上海。',
          'Calculated offline in your system time zone. Select sunrise or sunset in a time point. Default location is Shanghai.',
        )}
      </p>
      <div class="row">
        <label class="field grow">
          {t('纬度（北正南负）', 'Latitude (N+)')}<input
            type="number"
            step="any"
            min="-90"
            max="90"
            required
            bind:value={coords.lat}
          />
        </label>
        <label class="field grow">
          {t('经度（东正西负）', 'Longitude (E+)')}<input
            type="number"
            step="any"
            min="-180"
            max="180"
            required
            bind:value={coords.lon}
          />
        </label>
      </div>
      {#if error}<small class="danger">{error}</small>{/if}
      <div class="row end">
        <button type="button" class="secondary" onclick={() => (coords = null)}>
          {t('取消', 'Cancel')}
        </button><button class="primary"><Check />{t('保存', 'Save')}</button>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .planner {
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 15px;
    padding: 15px 20px;
  }
  .chart-actions select {
    height: 31px;
    font-size: 12px;
    max-width: 46%;
  }
  .chart-actions button {
    font-size: 12px;
    padding: 3px 11px;
  }
  .photo {
    padding: 0 11px;
  }
  .chart {
    width: 100%;
    height: clamp(116px, 18cqw, 165px);
    margin-top: 23px;
    position: relative;
  }
  .chart svg {
    width: 100%;
    height: 100%;
  }
  .point {
    position: absolute;
    margin: -13px 0 0 -13px;
    width: 26px;
    height: 26px;
    touch-action: none;
    cursor: ns-resize;
  }
  .point::before {
    content: '';
    width: 9px;
    height: 9px;
    border-radius: 50%;
    border: 2.5px solid var(--accent);
    background: var(--paper);
  }
  .point:hover::before,
  .point.moving::before {
    box-shadow: 0 0 0 5px var(--halo);
  }
  .point span {
    position: absolute;
    font-size: 11px;
    color: var(--body);
    font-weight: 680;
    top: -14px;
    pointer-events: none;
  }
  .point span.below {
    top: 24px;
  }
  .point.moving {
    z-index: 1;
  }
  .point.moving span,
  .point:hover span {
    background: var(--paper);
    border-radius: 5px;
    padding: 0 4px;
  }
  .axis {
    color: var(--quiet);
    font-size: 11px;
    font-weight: 580;
    margin: 4px -10px 0;
  }
  .points {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    margin: 14px 0 7px;
  }
  .pill {
    display: flex;
    align-items: center;
    border: 1px solid var(--line);
    background: var(--field);
    border-radius: 8px;
    min-height: 34px;
  }
  .pill button {
    font-size: 12px;
    font-weight: 680;
    gap: 7px;
    padding: 6px 5px 6px 10px;
  }
  .pill button:hover {
    color: var(--accent-text);
  }
  .pill :global(svg.lucide) {
    width: 14px;
    height: 14px;
    color: var(--muted);
  }
  .pill .remove {
    padding: 3px 7px 3px 3px;
  }
  .pill .remove:hover :global(svg.lucide) {
    color: var(--danger);
  }
  .pill .remove :global(svg.lucide) {
    width: 12px;
    height: 12px;
  }
  .pill span {
    color: var(--muted);
  }
  .tip {
    margin-right: -8px;
  }
  .tip small {
    font-size: 12px;
  }
  .setting {
    border: 0;
    padding-top: 4px;
    padding-bottom: 10px;
    flex-wrap: wrap;
  }
  .idle {
    width: min(48%, 288px);
  }
  .field.grow input {
    width: 100%;
  }
  @container (max-width:530px) {
    .planner {
      padding: 12px;
    }
    .tip {
      flex-wrap: wrap;
    }
    .setting .idle {
      width: 100%;
    }
  }
</style>
