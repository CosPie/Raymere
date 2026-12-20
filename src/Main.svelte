<script lang="ts">
  import { onMount } from 'svelte'
  import SunMedium from '@lucide/svelte/icons/sun-medium'
  import Monitor from '@lucide/svelte/icons/monitor'
  import Layers3 from '@lucide/svelte/icons/layers'
  import Clock3 from '@lucide/svelte/icons/clock-3'
  import Keyboard from '@lucide/svelte/icons/keyboard'
  import Minus from '@lucide/svelte/icons/minus'
  import X from '@lucide/svelte/icons/x'
  import Copy from '@lucide/svelte/icons/copy'
  import Square from '@lucide/svelte/icons/square'
  import Settings from '@lucide/svelte/icons/settings'
  import { appName, go, ui, native, win, closeWindow, t, fail, run } from './model.svelte'
  import type { Page } from './types'
  import OverlayScroll from './ui/OverlayScroll.svelte'
  import Language from './ui/Language.svelte'
  import Home from './pages/Home.svelte'
  import SceneEditor from './ui/SceneEditor.svelte'
  import Displays from './pages/Displays.svelte'
  import Automation from './pages/Automation.svelte'
  import Presets from './pages/Presets.svelte'
  import Hotkeys from './pages/Hotkeys.svelte'
  import Preferences from './pages/Preferences.svelte'

  const links = $derived([
    { id: 'home', text: t('亮度控制', 'Brightness'), icon: SunMedium },
    { id: 'displays', text: t('显示器', 'Displays'), icon: Monitor },
    { id: 'presets', text: t('场景预设', 'Scenes'), icon: Layers3 },
    { id: 'auto', text: t('自动调节', 'Automation'), icon: Clock3 },
    { id: 'shortcuts', text: t('快捷键', 'Shortcuts'), icon: Keyboard },
  ] as const)
  let workspace = $state<HTMLElement>()
  let scrolled = $state(false)
  let overArt = $state(true)
  $effect(() => {
    if (ui.page) workspace?.scrollTo(0, 0)
  })
  onMount(() => {
    if (!win) return
    const update = async () => {
      ui.maximized = !!(await win?.isMaximized())
    }
    const unsub = win.onResized(update)
    void update()
    let last = performance.now()
    const listener = () => {
      ui.now = Date.now()
      if (performance.now() - last > 4000) {
        void run('refresh')
        last = performance.now()
      }
    }
    window.addEventListener('focus', listener)
    return () => {
      window.removeEventListener('focus', listener)
      void unsub.then((f) => f())
    }
  })
  function drag(e: MouseEvent) {
    if (!native || e.button !== 0 || (e.target as HTMLElement).closest('button,a,input,select')) return
    if (e.detail === 2) void win?.toggleMaximize().catch(fail)
    else void win?.startDragging().catch(fail)
  }
</script>

<div class={['main', { home: ui.page === 'home' }]}>
  <aside>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="brand" onmousedown={drag}>
      <img src="/mark.svg" alt="" width="34" height="34" draggable="false" />
      <span>{appName()}</span>
    </div>
    <nav aria-label={t('导航', 'Navigation')}>
      {#each links as item}
        <button
          class="nav"
          title={item.text}
          aria-current={ui.page === item.id ? 'page' : undefined}
          aria-label={item.text}
          onclick={() => go(item.id as Page)}
        >
          <item.icon /><span>{item.text}</span>
        </button>
      {/each}
    </nav>
    <div class="grow"></div>
    {#if ui.demo}<span
        class="demo tag"
        title={t('使用模拟设备，不会更改系统', 'Simulated devices. System settings are untouched.')}
      >
        {t('演示模式', 'Demo')}
      </span>{/if}
    <div class="bottom">
      <Language compact />
      <button
        title={t('设置', 'Settings')}
        class="nav"
        aria-label={t('设置', 'Settings')}
        aria-current={ui.page === 'settings' ? 'page' : undefined}
        onclick={() => go('settings')}
      >
        <Settings /><span>{t('设置', 'Settings')}</span>
      </button>
    </div>
  </aside>
  <main
    class="workspace"
    bind:this={workspace}
    onscroll={() => {
      scrolled = (workspace?.scrollTop ?? 0) > 4
    }}
  >
    {#if ui.message}<div class="warning notice danger spread">
        <span>{ui.message}</span><button
          class="icon"
          aria-label={t('关闭', 'Close')}
          onclick={() => (ui.message = '')}
        >
          <X />
        </button>
      </div>{/if}
    {#if ui.page === 'displays'}<Displays />
    {:else if ui.page === 'presets'}<Presets />
    {:else if ui.page === 'auto'}<Automation />
    {:else if ui.page === 'shortcuts'}<Hotkeys />
    {:else if ui.page === 'settings'}<Preferences />
    {:else}<Home />{/if}
  </main>
  {#if ui.page === 'home' && workspace}<OverlayScroll viewport={workspace} bind:overArt />{/if}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['caption', { browser: !native, scrolled, overArt }]} onmousedown={drag}>
    {#if native}
      <button
        title={t('最小化', 'Minimize')}
        aria-label={t('最小化', 'Minimize')}
        onclick={() => win?.minimize().catch(fail)}
      >
        <Minus />
      </button>
      <button
        title={ui.maximized ? t('还原', 'Restore') : t('最大化', 'Maximize')}
        aria-label={ui.maximized ? t('还原', 'Restore') : t('最大化', 'Maximize')}
        onclick={() => win?.toggleMaximize().catch(fail)}
      >
        {#if ui.maximized}<Copy class="restore" />{:else}<Square />{/if}
      </button>
      <button
        class="close"
        title={t('关闭到托盘', 'Close to tray')}
        aria-label={t('关闭到托盘', 'Close to tray')}
        onclick={closeWindow}
      >
        <X />
      </button>
    {/if}
  </div>
</div>
{#if ui.editing}<SceneEditor />{/if}

<style>
  .main {
    height: 100%;
    display: grid;
    grid-template-columns: var(--nav-width) minmax(0, 1fr);
    overflow: hidden;
  }
  aside {
    display: flex;
    flex-direction: column;
    background: var(--side);
    border-right: 1px solid var(--line);
    padding: 0 14px 15px;
    gap: 20px;
    min-height: 0;
    overflow-y: auto;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 27px 0 16px 11px;
    font-size: 20px;
    letter-spacing: -0.055em;
    font-weight: 800;
    cursor: default;
  }
  .brand img {
    flex-shrink: 0;
  }
  nav,
  .bottom {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .bottom {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }
  .nav {
    height: 43px;
    justify-content: flex-start;
    gap: 13px;
    font-size: 14px;
    padding: 0 15px;
    color: var(--body);
    font-weight: 580;
    min-width: 0;
    white-space: nowrap;
    border-radius: 10px;
  }
  .nav :global(svg) {
    width: 18px;
    height: 18px;
    stroke-width: 1.8;
  }
  .nav:hover {
    background: var(--hover);
    color: var(--ink);
  }
  .nav[aria-current='page'] {
    color: var(--accent-text);
    background: var(--active);
    font-weight: 690;
  }
  .nav[aria-current='page'] :global(svg) {
    stroke-width: 2;
  }
  .demo {
    background: none;
    color: var(--muted);
    align-self: center;
    font-weight: 600;
    border: 1px solid var(--line-strong);
  }
  .caption {
    position: fixed;
    top: 0;
    left: var(--nav-width);
    right: 0;
    z-index: 4;
    height: 36px;
    display: flex;
    justify-content: flex-end;
    color: var(--body);
    background: var(--canvas);
  }
  .home .caption {
    background: transparent;
    color: #382e26;
  }
  :global([data-theme='dark']) .home .caption {
    color: #fff4df;
  }
  /* The header already handles dragging. Keep its refresh button available
     when it passes underneath the caption. */
  .home .caption.overArt {
    pointer-events: none;
  }
  .home .caption.overArt button {
    pointer-events: auto;
  }
  .home .caption.overArt.scrolled:not(.browser) {
    background: radial-gradient(
      ellipse 220px 55px at 100% 0%,
      color-mix(in srgb, var(--canvas) 86%, transparent) 0 53%,
      transparent 100%
    );
  }
  .home .caption.scrolled:not(.overArt):not(.browser) {
    background: color-mix(in srgb, var(--canvas) 75%, transparent);
    backdrop-filter: blur(14px);
  }
  @media (forced-colors: none) {
    .home .workspace {
      scrollbar-width: none;
    }
    .home .workspace::-webkit-scrollbar {
      display: none;
    }
  }
  .main:not(.home) .caption.scrolled {
    box-shadow: 0 1px 0 var(--line);
  }
  .caption.browser {
    pointer-events: none;
    background: transparent;
    box-shadow: none;
  }
  .caption button {
    border-radius: 0;
    width: 45px;
    cursor: default;
  }
  .caption :global(svg.lucide) {
    width: 13px;
    height: 13px;
    stroke-width: 1.7;
  }
  .caption :global(svg.lucide.restore) {
    transform: rotate(90deg);
  }
  .caption .close :global(svg) {
    width: 16px;
    height: 16px;
  }
  .caption button:hover {
    background: var(--hover);
  }
  .caption .close:hover {
    background: #be3230;
    color: #fffaf3;
  }
  .workspace {
    overflow-y: auto;
    scroll-padding-block: 46px 14px;
    min-width: 0;
    overscroll-behavior: contain;
    container-type: inline-size;
    position: relative;
  }
  .warning {
    margin: 44px var(--gutter) 0;
    position: relative;
    z-index: 1;
  }
  @media (max-width: 900px) {
    aside {
      padding-inline: 10px;
    }
    .brand {
      padding-left: 5px;
      gap: 6px;
      font-size: 18px;
    }
    .nav {
      padding: 0 12px;
      gap: 10px;
      font-size: 13px;
    }
    .brand img {
      width: 30px;
      height: 30px;
    }
  }
  @media (max-width: 780px) {
    .brand span,
    .nav span {
      display: none;
    }
    .brand,
    .nav {
      padding-inline: 0;
      justify-content: center;
    }
    .demo {
      font-size: 10px;
      padding: 2px;
    }
  }
  @media (max-width: 550px) {
    .main {
      display: flex;
      flex-direction: column-reverse;
    }
    aside {
      flex-direction: row;
      padding: 6px 8px;
      justify-content: space-between;
      gap: 2px;
      border: 0;
      border-top: 1px solid var(--line);
      overflow: visible;
    }
    aside .grow,
    .brand,
    .demo {
      display: none;
    }
    nav,
    .bottom {
      flex-direction: row;
      flex: auto;
      gap: 2px;
      padding: 0;
      border: 0;
    }
    .nav {
      flex: auto;
      height: 42px;
    }
    .workspace {
      flex: 1;
      min-height: 0;
    }
  }
  @media (max-height: 600px) and (min-width: 551px) {
    aside {
      gap: 10px;
      padding-bottom: 7px;
    }
    .brand {
      padding-block: 15px 6px;
    }
    .nav {
      height: 38px;
    }
    .bottom {
      padding-top: 8px;
    }
  }
</style>
