<script lang="ts">
  import { onMount } from 'svelte'
  import { landscape } from '../landscape/header'
  import Link2 from '@lucide/svelte/icons/link-2'
  import Equal from '@lucide/svelte/icons/equal'
  import Plus from '@lucide/svelte/icons/plus'
  import Power from '@lucide/svelte/icons/power'
  import RotateCw from '@lucide/svelte/icons/rotate-cw'
  import Clock3 from '@lucide/svelte/icons/clock-3'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import Monitor from '@lucide/svelte/icons/monitor'
  import Pause from '@lucide/svelte/icons/pause'
  import Play from '@lucide/svelte/icons/play'
  import {
    ui,
    t,
    visible,
    active,
    change,
    matchBrightness,
    matchHint,
    go,
    sleepAll,
    retry,
    sceneEditor,
    togglePause,
    hour,
    manual,
    paused,
    native,
    win,
  } from '../model.svelte'
  import DisplayRow from '../ui/DisplayRow.svelte'
  import QuickScenes from '../ui/QuickScenes.svelte'
  import Toggle from '../ui/Toggle.svelte'
  import Empty from '../ui/Empty.svelte'
  const scheme = matchMedia('(prefers-color-scheme: dark)')
  let systemDark = $state(scheme.matches)
  onMount(() => {
    const changed = () => {
      systemDark = scheme.matches
    }
    scheme.addEventListener('change', changed)
    return () => scheme.removeEventListener('change', changed)
  })
  const darkHeader = $derived(ui.cfg.theme === 'system' ? systemDark : ui.cfg.theme === 'dark')
  const animate = $derived(
    !ui.cfg.ecoMode && ui.cfg.animatedHeader !== false && !ui.editing && !ui.confirm,
  )
  let devices = $derived(visible())
  let auto = $derived(
    ui.cfg.schedule.enabled || ui.cfg.idle.enabled || ui.cfg.profiles.length > 0 || paused(),
  )
  let status = $derived(
    paused()
      ? t('暂停至 ', 'Paused until ') + hour(ui.automation.pausedUntil)
      : ui.automation.idle
        ? t('空闲调暗中', 'Dimmed while idle')
        : ui.automation.profile ||
          (manual()
            ? t('手动调节至 ', 'Manual until ') + hour(ui.automation.manualUntil)
            : ui.cfg.schedule.enabled
              ? t('按时间调节', 'Scheduled')
              : ui.cfg.profiles.length
                ? t('按应用调节', 'App profiles')
                : t('空闲时调暗', 'Idle dimming')),
  )
  function drag(e: MouseEvent) {
    if (!native || e.button !== 0 || (e.target as HTMLElement).closest('button')) return
    if (e.detail === 2) void win?.toggleMaximize()
    else void win?.startDragging()
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  class="landscape"
  onmousedown={drag}
  {@attach (node) => (animate ? landscape(node, darkHeader) : undefined)}
>
  <div>
    <h1>{t('屏幕亮度', 'Brightness')}</h1>
    <div class="row summary">
      <Monitor />
      <span>
        {ui.snapshot.scanning && !devices.length
          ? t('正在检测…', 'Scanning…')
          : ui.snapshot.devices.length === 1
            ? t('已连接 {value} 台显示器', '{value} display connected', 1)
            : t('已连接 {value} 台显示器', '{value} displays connected', ui.snapshot.devices.length)}
      </span>
      <button
        class="icon small"
        disabled={ui.snapshot.scanning}
        title={t('重新检测', 'Detect displays')}
        aria-label={t('重新检测', 'Detect displays')}
        onclick={retry}
      >
        <RotateCw class={ui.snapshot.scanning ? 'spinning' : ''} />
      </button>
    </div>
  </div>
</header>
<div class={['content', { single: devices.length === 1 }]}>
  <section>
    <div class="section-head">
      <h2>{t('显示器', 'Displays')}</h2>
      <div class="actions">
        {#if active().length > 1}
          <button
            class="subtle match"
            title={matchHint()}
            aria-label={t('同步亮度', 'Match brightness')}
            onclick={matchBrightness}
          >
            <Equal /><span>{t('同步亮度', 'Match brightness')}</span>
          </button>
          <span class="divider"></span>
          <span
            class="link-label"
            title={ui.cfg.relative
              ? t('联动时保留拖动前的屏间亮度差', 'Preserve brightness differences during a linked drag')
              : t(
                  '拖动时按原有亮度比例调节其他屏幕',
                  'Adjust other displays in proportion to their starting levels',
                )}
          >
            <Link2 />{t('亮度绑定', 'Link brightness')}
          </span>
          <Toggle
            small
            label={t('亮度绑定', 'Link brightness')}
            checked={ui.cfg.linked}
            onchange={(v) => change((c) => (c.linked = v))}
          />
          <span class="divider"></span>
        {/if}
        <button
          class="icon power"
          title={t('让所有屏幕休眠', 'Sleep all displays')}
          aria-label={t('让所有屏幕休眠', 'Sleep all displays')}
          onclick={sleepAll}
        >
          <Power />
        </button>
      </div>
    </div>
    {#each devices as device (device.id)}
      <DisplayRow {device} single={devices.length === 1} />
    {:else}
      <Empty />
    {/each}
  </section>
  <section class="presets">
    <div class="section-head">
      <h2>{t('快捷场景', 'Quick scenes')}</h2>
      <button
        class="subtle save"
        onclick={() => sceneEditor()}
        disabled={!active().length || ui.cfg.presets.length >= 32}
      >
        <Plus />{t('保存当前', 'Save current')}
      </button>
    </div>
    <QuickScenes />
  </section>
  {#if auto}
    <div class="automatic spread">
      <button class="status truncate" onclick={() => go('auto')}>
        <Clock3 /><span class="truncate">{status}</span><ChevronRight />
      </button>
      <button class="subtle" onclick={() => togglePause()}>
        {#if paused()}<Play />{t('恢复', 'Resume')}{:else if manual()}<Play />{t(
            '恢复计划',
            'Resume schedule',
          )}{:else}<Pause />{t('暂停 1 小时', 'Pause 1 hour')}{/if}
      </button>
    </div>
  {:else if devices.length === 1}
    <button class="setup" onclick={() => go('auto')}>
      <Clock3 />{t('设置自动调节', 'Set up automation')}<ChevronRight />
    </button>
  {/if}
</div>

<style>
  .landscape {
    height: clamp(168px, 26.6vh, 255px);
    /* Keep the lake in view on wide displays without covering the controls. */
    min-height: min(22cqw, 40vh);
    padding: 12px var(--gutter) 0;
    padding-left: calc(var(--gutter) + max(0px, (100cqw - 1120px) / 2));
    display: flex;
    align-items: center;
    position: relative;
    background: #fce3bd url('/art/day.webp') center 57% / cover no-repeat;
    color: #30291f;
    cursor: default;
  }
  .landscape > div {
    position: relative;
    margin-top: -4px;
  }
  .landscape :global(canvas) {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  h1 {
    font-size: clamp(29px, 4.1cqw, 40px);
    font-weight: 760;
  }
  .summary {
    margin-top: 10px;
    gap: 8px;
    font-size: 13px;
    color: #594b3d;
    font-weight: 590;
  }
  .summary :global(svg.lucide) {
    width: 16px;
    height: 16px;
  }
  .summary button {
    color: inherit;
  }
  .summary button :global(svg.lucide) {
    width: 14px;
    height: 14px;
  }
  :global([data-theme='dark']) .landscape {
    background-color: #0a1d2e;
    background-image: url('/art/night.webp');
    color: #fff2d9;
  }
  :global([data-theme='dark']) .summary {
    color: #ced7e1;
  }
  .content {
    padding: clamp(19px, 3.7vh, 35px) var(--gutter) 34px;
    max-width: 1120px;
    margin: 0 auto;
  }
  .section-head {
    margin-bottom: 3px;
  }
  .power {
    margin-right: -5px;
  }
  .divider {
    height: 16px;
    width: 1px;
    background: var(--line-strong);
    margin: 0 6px 0 11px;
  }
  .link-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-weight: 570;
    color: var(--body);
    font-size: 13px;
    margin-right: 3px;
  }
  .match {
    gap: 6px;
    font-size: 13px;
    padding: 0 5px;
  }
  .match :global(svg.lucide) {
    width: 17px;
    height: 17px;
  }
  @container (max-width:640px) {
    .match span {
      display: none;
    }
    .match {
      width: 32px;
      justify-content: center;
    }
  }
  .link-label :global(svg.lucide) {
    width: 16px;
    height: 16px;
  }
  .presets {
    border-top: 1px solid var(--line);
    padding-top: clamp(17px, 3vh, 31px);
    margin-top: 7px;
  }
  .presets .section-head {
    margin-bottom: 14px;
  }
  .save {
    margin-right: -8px;
  }
  .automatic,
  .setup {
    margin-top: 21px;
    color: var(--muted);
    font-size: 13px;
  }
  .setup {
    height: 32px;
  }
  .setup:hover,
  .status:hover {
    color: var(--accent-text);
  }
  .automatic :global(svg.lucide),
  .setup :global(svg.lucide) {
    width: 16px;
    height: 16px;
  }
  .status {
    height: 32px;
  }
  .status :global(svg:last-child),
  .setup :global(svg:last-child) {
    width: 14px;
    height: 14px;
  }
  .single {
    padding-top: clamp(22px, 4.5vh, 40px);
  }
  .single .presets {
    padding-top: clamp(22px, 4vh, 40px);
    margin-top: 11px;
  }
  @container (min-width:1020px) {
    .landscape {
      background-size: 100% auto;
      height: clamp(240px, 24cqw, 330px);
    }
  }
  @container (max-width:600px) {
    .landscape {
      height: 158px;
    }
    .summary {
      font-size: 12px;
    }
  }
  @container (max-width:440px) {
    .landscape {
      height: 142px;
    }
    .summary {
      font-size: 11px;
      gap: 5px;
    }
    .link-label {
      font-size: 12px;
    }
    .link-label :global(svg) {
      display: none;
    }
    h1 {
      font-size: 24px;
    }
  }
</style>
