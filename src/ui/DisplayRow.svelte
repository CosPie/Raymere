<script lang="ts">
  import { untrack } from 'svelte'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import Settings2 from '@lucide/svelte/icons/settings-2'
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert'
  import LoaderCircle from '@lucide/svelte/icons/loader-circle'
  import Volume2 from '@lucide/svelte/icons/volume-2'
  import Contrast from '@lucide/svelte/icons/contrast'
  import SunMedium from '@lucide/svelte/icons/sun-medium'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import type { Device } from '../types'
  import { LIGHT, SDR, VOLUME, CONTRAST } from '../types'
  import {
    displayName,
    hdrAction,
    hdrBusy,
    requestHdr,
    t,
    ui,
    adjust,
    flush,
    flushControls,
    go,
    probe,
    retry,
    percent,
    setControl,
    beginDrag,
    endDrag,
  } from '../model.svelte'
  import Slider from './Slider.svelte'
  import Screen from './Screen.svelte'
  import Value from './Value.svelte'
  let {
    device: d,
    compact = false,
    single = false,
  }: { device: Device; compact?: boolean; single?: boolean } = $props()
  let expanded = $state(false)
  let tooltipAbove = $state(true)
  function placeTooltip(e: Event) {
    const label = e.currentTarget as HTMLElement
    const tooltip = label.nextElementSibling
    if (!tooltip) return
    const top = label.closest('.flyout, .workspace')?.getBoundingClientRect().top ?? 0
    tooltipAbove =
      label.getBoundingClientRect().top - Math.max(0, top) >= tooltip.clientHeight + (compact ? 8 : 48)
  }
  let name = $derived(displayName(d))
  let controls = $derived([
    ...(d.ddc ? [CONTRAST, VOLUME].filter((f) => f !== d.code) : []),
    ...(d.values[SDR] ? [SDR] : []),
  ])
  let spec = $derived(
    [
      d.width && d.height ? d.width + ' × ' + d.height : '',
      d.refresh ? d.refresh + ' Hz' : '',
      d.kind === 'wmi' ? t('内置屏幕', 'Built-in') : d.connector,
    ]
      .filter(Boolean)
      .join('   ·   '),
  )
  const title = (feature: number) =>
    feature === VOLUME
      ? t('音量', 'Volume')
      : feature === SDR
        ? t('SDR 亮度', 'SDR level')
        : t('对比度', 'Contrast')
  let channel = $derived(name + ' ' + t('亮度', 'brightness'))
  function set(v: number) {
    adjust(d.id, v)
  }
  function toggle() {
    if (!controls.length) {
      void go('displays', d.id)
      return
    }
    expanded = !expanded
  }
  // Re-probe the open row when detection replaces its hardware handles.
  // Control responses also update the snapshot, so track only its generation.
  let generation = $derived(ui.snapshot.generation)
  $effect(() => {
    if (!expanded || !generation) return
    untrack(() => {
      for (const f of controls) if (f !== SDR) probe(d, f)
    })
  })
  function changeFeature(feature: number, n: number) {
    const range = d.values[feature]
    setControl(d, feature, Math.round((n * (range.max - range.min)) / 100 + range.min))
  }
  function detailTitle() {
    return controls.length
      ? expanded
        ? t('收起附加控制', 'Hide controls')
        : t('更多控制', 'More controls')
      : t('显示器设置', 'Display settings')
  }
</script>

<article class={['device', { compact, single, expanded }]}>
  <div class="body">
    <div class="illustration"><Screen device={d} small={compact} large={single && !compact} /></div>
    <div class="content">
      <div class="row label-row">
        <div class="identity grow">
          <div class="row" style="gap:9px">
            <h3 class="grow-name">
              <button
                class="device-name"
                aria-label={name + ' · ' + t('显示器设置', 'Display settings')}
                onclick={() => go('displays', d.id)}
                onpointerenter={placeTooltip}
                onfocus={placeTooltip}
              >
                <span class="truncate">{name}</span>
              </button>
              <span class={['full-name', { above: tooltipAbove }]} aria-hidden="true">
                {name}<small>{spec}</small>
              </span>
            </h3>
            {#if d.primary && !compact && !single}<span class="tag">{t('主屏', 'Main')}</span>{/if}
            {#if (d.hdrSwitchable || (ui.demo && d.hdrSupported)) && !d.hdrLimited}
              <button
                class="hdr"
                aria-pressed={d.hdr}
                aria-label={name + ' · ' + hdrAction(d)}
                title={hdrAction(d)}
                disabled={hdrBusy(d)}
                onclick={() => requestHdr(d)}
              >
                {#if ui.switchingHdr === d.id}<LoaderCircle class="spinning" />{:else}<span
                    class="indicator"
                  ></span>{/if}
                HDR
              </button>
            {:else if d.hdr}<span class="tag on">HDR</span>{/if}
          </div>
          {#if !compact}<div class="meta truncate" title={spec}>{spec}</div>{/if}
        </div>
        {#if d.brightness !== null}
          <Value
            value={d.brightness}
            label={channel}
            small={compact}
            oninput={(v) => {
              set(v)
              flush()
            }}
          />
          <button
            class={['icon extras', { small: compact }]}
            aria-label={name + ' ' + detailTitle()}
            title={detailTitle()}
            aria-expanded={controls.length > 0 ? expanded : undefined}
            onclick={toggle}
          >
            {#if controls.length}<ChevronDown />{:else}<Settings2 />{/if}
          </button>
        {:else}
          {#if d.interrupted && ui.snapshot.scanning}
            <LoaderCircle class="spinning" />
          {:else}
            <button class="subtle" disabled={ui.snapshot.scanning} onclick={retry}>
              {t('重新检测', 'Retry')}
            </button>
          {/if}
        {/if}
      </div>
      {#if d.brightness !== null}
        <div class="main-slider">
          <Slider
            value={d.brightness}
            label={channel}
            oninput={set}
            oncommit={flush}
            onstart={beginDrag}
            onend={endDrag}
          />
        </div>
      {:else}
        {#if d.interrupted && ui.snapshot.scanning}
          <p class="recovery" role="status">
            {t('正在恢复亮度控制…', 'Reconnecting brightness control…')}
          </p>
        {:else if d.interrupted}
          <button class="unavailable" title={d.brightnessError} onclick={retry}>
            <TriangleAlert />{t('亮度连接中断，点击重试', 'Brightness connection lost. Click to retry.')}
          </button>
        {:else if d.timedOut}
          <button class="unavailable" disabled={ui.snapshot.scanning} onclick={retry}>
            <TriangleAlert />{t('显示器响应超时，点击重新检测', 'Display timed out. Click to retry.')}
          </button>
        {:else if d.connector === 'Internal' || d.kind === 'wmi'}
          <button class="unavailable" disabled={ui.snapshot.scanning} onclick={retry}>
            <TriangleAlert />{t(
              '内屏亮度不可用，点击重新检测',
              'Built-in brightness unavailable. Click to retry.',
            )}
          </button>
        {:else}
          <p class="unavailable">
            <TriangleAlert />{t(
              '未读到亮度，请检查 DDC/CI 后重试。',
              'Could not read brightness. Check DDC/CI and retry.',
            )}
          </p>
        {/if}
      {/if}
    </div>
  </div>
  {#if d.verification === 'mismatch' || d.verification === 'unreadable'}
    <div class="io-error row" role="status">
      <TriangleAlert />{d.verification === 'mismatch'
        ? t('设备读数与目标不一致', 'Display differs from target')
        : t('回读失败', 'Readback failed')}
    </div>
  {/if}
  {#if d.errors[LIGHT]}
    <div class="io-error row" title={d.errors[LIGHT]}>
      <TriangleAlert />{t(
        '设备未响应，已回到上次确认的亮度。',
        'The display did not respond. Last known level restored.',
      )}
      <button class="action" onclick={retry}>{t('重试', 'Retry')}</button>
    </div>
  {/if}
  {#if expanded && d.brightness !== null}
    <div class="more">
      {#each controls as feature}
        {const r = $derived(d.values[feature])}
        <div class="control">
          <span class="row">
            {#if feature === VOLUME}<Volume2 />{:else if feature === SDR}<SunMedium />{:else}<Contrast
              />{/if}
            {title(feature)}
          </span>
          {#if d.errors[feature]}
            <button class="subtle" title={d.errors[feature]} onclick={() => probe(d, feature)}>
              {t('读取失败 · 重试', 'Unavailable · Retry')}
            </button>
          {:else if r && r.max > r.min}
            <Slider
              small
              value={percent(r)}
              label={name + ' ' + title(feature)}
              oninput={(v) => changeFeature(feature, v)}
              oncommit={flushControls}
            />
            <Value
              small
              value={percent(r)}
              label={name + ' ' + title(feature)}
              oninput={(v) => {
                changeFeature(feature, v)
                flushControls()
              }}
            />
          {:else if d.pending[feature] || !r}
            <span class="muted row"><LoaderCircle class="spinning" />{t('读取中', 'Reading')}</span>
          {:else}<small>{t('设备未提供范围', 'No range reported')}</small>{/if}
        </div>
      {/each}
      <div class="row end">
        <button class="subtle settings-link" onclick={() => go('displays', d.id)}>
          {t('显示器设置', 'Display settings')}<ChevronRight />
        </button>
      </div>
    </div>
  {/if}
</article>

<style>
  .device {
    padding: 20px 0;
    --pic: 84px;
    --gap: 25px;
  }
  :global(.device) + .device {
    border-top: 1px solid var(--line);
  }
  .body {
    display: flex;
    align-items: center;
    gap: var(--gap);
  }
  .illustration {
    width: var(--pic);
    display: grid;
    place-items: center;
    flex: none;
  }
  .content {
    flex: 1;
    min-width: 0;
  }
  .label-row {
    min-height: 38px;
    gap: 9px;
  }
  h3 {
    font-size: 16px;
    font-weight: 730;
    letter-spacing: -0.018em;
  }
  .grow-name {
    min-width: 0;
    position: relative;
  }
  .device-name {
    display: flex;
    max-width: 100%;
    justify-content: flex-start;
    letter-spacing: inherit;
    border-radius: 4px;
  }
  .device-name:hover {
    color: var(--accent-text);
  }
  .full-name {
    position: absolute;
    z-index: 3;
    top: calc(100% + 6px);
    left: -5px;
    visibility: hidden;
    pointer-events: none;
    width: max-content;
    max-width: min(290px, 46vw);
    background: var(--btn);
    color: var(--btn-text);
    font-size: 12px;
    line-height: 1.55;
    font-weight: 600;
    padding: 8px 11px;
    letter-spacing: 0;
    overflow-wrap: anywhere;
    border-radius: 8px;
    box-shadow: var(--shadow);
  }
  .compact .full-name {
    max-width: 240px;
  }
  .full-name.above {
    top: auto;
    bottom: calc(100% + 6px);
  }
  .full-name small {
    display: block;
    color: inherit;
    opacity: 0.87;
    font-weight: 500;
  }
  .device-name:focus-visible + .full-name {
    visibility: visible;
  }
  @media (hover: hover) {
    .device-name:hover + .full-name {
      visibility: visible;
      transition: visibility 0s 0.42s;
    }
  }
  .meta {
    font-size: 12px;
    line-height: 1.6;
    color: var(--muted);
    margin-top: 3px;
    white-space: pre;
    font-weight: 520;
  }
  .hdr {
    display: inline-flex;
    flex: none;
    gap: 5px;
    min-height: 24px;
    padding: 0 8px;
    border: 1px solid var(--line-strong);
    background: transparent;
    border-radius: 7px;
    color: var(--body);
    font-size: 11px;
    font-weight: 720;
    letter-spacing: 0.025em;
  }
  .hdr .indicator {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    border: 1.3px solid currentColor;
  }
  .hdr :global(svg.lucide) {
    width: 11px;
    height: 11px;
  }
  .hdr[aria-pressed='true'] {
    color: var(--accent-text);
    background: var(--active);
    border-color: color-mix(in srgb, var(--accent-text) 24%, transparent);
  }
  .hdr[aria-pressed='true'] .indicator {
    background: currentColor;
  }
  .hdr:hover:enabled {
    border-color: var(--accent-text);
    color: var(--accent-text);
  }
  .compact .hdr {
    padding: 0 6px;
    gap: 4px;
  }
  .extras {
    margin-right: -5px;
    margin-left: 1px;
    color: var(--muted);
  }
  .extras :global(svg) {
    transition: transform 0.16s var(--ease);
  }
  .expanded .extras {
    background: var(--soft);
    color: var(--accent-text);
  }
  .expanded .extras :global(svg) {
    transform: rotate(180deg);
  }
  .main-slider {
    margin-top: 5px;
  }
  .device.single {
    --pic: 113px;
    --gap: 32px;
    padding: 24px 0 27px;
  }
  .single h3 {
    font-size: 19px;
  }
  .single .meta {
    font-size: 13px;
  }
  .single .main-slider {
    margin-top: 10px;
  }
  .more {
    padding-left: calc(var(--pic) + var(--gap));
    margin-top: 11px;
    display: grid;
    gap: 5px;
  }
  .control {
    display: grid;
    gap: 16px;
    grid-template-columns: 108px minmax(0, 1fr) 48px;
    min-height: 33px;
    align-items: center;
  }
  .control > span {
    color: var(--body);
    font-size: 13px;
  }
  .control .muted,
  .control > button,
  .control > small {
    grid-column: 2/-1;
    justify-self: end;
    color: var(--muted);
    font-size: 12px;
  }
  .control :global(svg.lucide) {
    width: 16px;
    height: 16px;
  }
  .settings-link {
    margin-right: -8px;
  }
  .settings-link :global(svg.lucide) {
    width: 14px;
    height: 14px;
  }
  .recovery {
    font-size: 12px;
    color: var(--muted);
    margin-top: 6px;
  }
  .unavailable,
  .io-error {
    font-size: 12px;
    color: var(--danger);
    margin-top: 6px;
    display: flex;
    gap: 7px;
    align-items: center;
  }
  .unavailable :global(svg),
  .io-error :global(svg) {
    width: 15px;
    height: 15px;
  }
  .compact {
    --gap: 12px;
    --pic: 46px;
    position: relative;
    padding: 15px 0 12px;
  }
  .compact .illustration {
    position: absolute;
    left: 0;
    top: 17px;
  }
  .compact .label-row {
    padding-left: 58px;
    gap: 5px;
    min-height: 35px;
  }
  .compact h3 {
    font-size: 14px;
  }
  .compact .main-slider {
    margin-top: 9px;
  }
  .compact .more {
    padding: 0;
    margin-top: 8px;
  }
  .compact .control {
    grid-template-columns: 82px minmax(0, 1fr) 43px;
    gap: 9px;
  }
  .compact .control > span {
    gap: 6px;
    font-size: 12px;
    line-height: 1.2;
  }
  .compact .unavailable {
    margin-top: 12px;
  }
  @container (max-width:640px) {
    .device:not(.compact) {
      --gap: 18px;
    }
    .control {
      grid-template-columns: 90px minmax(0, 1fr) 48px;
      gap: 10px;
    }
    .single .meta {
      font-size: 12px;
    }
  }
  @container (max-width:520px) {
    .device:not(.compact) .illustration {
      display: none;
    }
    .more {
      padding-left: 0;
    }
    .control {
      grid-template-columns: 80px minmax(0, 1fr) 46px;
      gap: 10px;
    }
    .meta {
      white-space: normal;
    }
    h3 {
      font-size: 14px;
    }
    .single h3 {
      font-size: 16px;
    }
    .label-row {
      gap: 4px;
    }
  }
</style>
