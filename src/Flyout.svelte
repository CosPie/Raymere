<script lang="ts">
  import { onMount } from 'svelte'
  import Link2 from '@lucide/svelte/icons/link-2'
  import Equal from '@lucide/svelte/icons/equal'
  import Link2Off from '@lucide/svelte/icons/link-2-off'
  import Settings from '@lucide/svelte/icons/settings'
  import Power from '@lucide/svelte/icons/power'
  import RotateCw from '@lucide/svelte/icons/rotate-cw'
  import Clock3 from '@lucide/svelte/icons/clock-3'
  import ChevronRight from '@lucide/svelte/icons/chevron-right'
  import X from '@lucide/svelte/icons/x'
  import PanelTopOpen from '@lucide/svelte/icons/panel-top-open'
  import {
    ui,
    appName,
    t,
    visible,
    active,
    native,
    run,
    change,
    matchBrightness,
    matchHint,
    sleepAll,
    retry,
    go,
    closeWindow,
    paused,
    manual,
    hour,
  } from './model.svelte'
  import DisplayRow from './ui/DisplayRow.svelte'
  import Empty from './ui/Empty.svelte'
  import QuickScenes from './ui/QuickScenes.svelte'

  let devices = $derived(visible())
  let flyout!: HTMLElement
  let linked = $derived(ui.cfg.linked && active().length > 1)
  let linkText = $derived(
    linked ? t('解除亮度绑定', 'Unlink brightness') : t('亮度绑定', 'Link brightness'),
  )
  onMount(() => {
    if (!native) return
    let last = Math.ceil(flyout.getBoundingClientRect().height)
    const observer = new ResizeObserver(() => {
      const height = Math.ceil(flyout.getBoundingClientRect().height)
      if (height !== last && height > 0) {
        last = height
        void run('panel_height', { height })
      }
    })
    observer.observe(flyout)
    return () => observer.disconnect()
  })
</script>

<div class={['host', { preview: !native }]}>
  <section class="flyout" bind:this={flyout}>
    <header>
      <div class="spread">
        <div class="title">
          <h1>{t('屏幕亮度', 'Brightness')}</h1>
          {#if ui.demo}<span class="demo">{t('演示', 'Demo')}</span>{/if}
        </div>
        <div class="actions">
          <button
            class="icon"
            aria-label={t('设置', 'Settings')}
            title={t('设置', 'Settings')}
            onclick={() => go('settings')}
          >
            <Settings />
          </button>
          <button
            class="icon"
            aria-label={t('收起', 'Dismiss')}
            title={t('收起', 'Dismiss')}
            onclick={closeWindow}
          >
            <X />
          </button>
        </div>
      </div>
    </header>
    <div class="rows">
      {#each devices as device (device.id)}
        <DisplayRow {device} compact />
      {:else}
        <Empty />
      {/each}
    </div>
    {#if active().length}
      <div class="scenes"><QuickScenes compact /></div>
    {/if}
    <footer class="spread">
      {#if paused() || ui.cfg.schedule.enabled}
        <button class="subtle" onclick={() => go('auto')}>
          <Clock3 />{paused()
            ? t('暂停至 ', 'Paused until ') + hour(ui.automation.pausedUntil)
            : manual()
              ? t('手动至 ', 'Manual until ') + hour(ui.automation.manualUntil)
              : t('自动调节', 'Scheduled')}<ChevronRight />
        </button>
      {:else}
        <button class="subtle" onclick={() => go('home')}>
          <PanelTopOpen />{appName()}<ChevronRight />
        </button>
      {/if}
      <div class="actions">
        {#if active().length > 1}
          <button
            class="icon"
            title={matchHint()}
            aria-label={t('同步亮度', 'Match brightness')}
            onclick={matchBrightness}
          >
            <Equal />
          </button>
          <button
            class="icon"
            title={linkText}
            aria-label={linkText}
            aria-pressed={linked}
            onclick={() => change((c) => (c.linked = !linked))}
          >
            {#if linked}<Link2 />{:else}<Link2Off />{/if}
          </button>
        {/if}
        <button
          class="icon"
          title={t('重新检测', 'Detect displays')}
          disabled={ui.snapshot.scanning}
          aria-label={t('重新检测', 'Detect displays')}
          onclick={retry}
        >
          <RotateCw class={ui.snapshot.scanning ? 'spinning' : ''} />
        </button>
        <button
          class="icon"
          title={t('让所有屏幕休眠', 'Sleep all displays')}
          aria-label={t('让所有屏幕休眠', 'Sleep all displays')}
          onclick={sleepAll}
        >
          <Power />
        </button>
      </div>
    </footer>
  </section>
</div>

<style>
  .host {
    height: 100%;
    overflow-y: auto;
  }
  .flyout {
    width: 100%;
    background: var(--canvas);
  }
  .preview {
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--line) 84%, var(--muted));
    padding: 18px 0;
  }
  .preview .flyout {
    width: min(384px, 100vw - 20px);
    border-radius: 15px;
    overflow: hidden;
    box-shadow: var(--shadow);
  }
  header {
    height: 98px;
    background: #f9ddc0 url('/art/day-small.webp') center 52% / cover;
    color: #322818;
    padding: 14px 12px 0 21px;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .demo {
    border: 1px solid currentColor;
    font-size: 10px;
    font-weight: 600;
    opacity: 0.7;
    padding: 0 5px;
    border-radius: 4px;
  }
  h1 {
    font-size: 19px;
    font-weight: 740;
  }
  header .icon {
    width: 28px;
    height: 28px;
    color: #3c3026;
    background: #fff2dbf6;
    border-radius: 50%;
  }
  header .icon:hover {
    background: #fff9eb;
  }
  header .icon :global(svg.lucide) {
    width: 16px;
    height: 16px;
  }
  :global([data-theme='dark']) header {
    background: #102c41 url('/art/night-small.webp') center/cover;
    color: #f6f0e2;
  }
  :global([data-theme='dark']) header .icon {
    background: #11253cf2;
    color: #fff4e3;
  }
  :global([data-theme='dark']) header .icon:hover {
    background: #35516b;
  }
  .rows {
    padding: 4px 21px 1px;
  }
  .scenes {
    margin: 0 17px;
    padding: 8px 0 10px;
    border-top: 1px solid var(--line);
  }
  footer {
    padding: 8px 15px 9px 13px;
    border-top: 1px solid var(--line);
    background: var(--side);
  }
  footer .subtle {
    font-weight: 680;
    gap: 7px;
  }
  footer .subtle :global(svg:last-child) {
    width: 13px;
    height: 13px;
    margin-left: -3px;
  }
  footer .icon :global(svg) {
    width: 17px;
    height: 17px;
  }
  footer .icon[aria-pressed='true'] {
    color: var(--accent-text);
    background: var(--active);
  }
</style>
