<script lang="ts">
  import { onMount, type Component } from 'svelte'
  import CircleCheck from '@lucide/svelte/icons/circle-check'
  import CircleAlert from '@lucide/svelte/icons/circle-alert'
  import X from '@lucide/svelte/icons/x'
  import {
    ui,
    appName,
    win,
    closeWindow,
    panel,
    start,
    loadLanguage,
    fail,
    t,
    run,
    native,
    flush,
    flushControls,
  } from './model.svelte'
  import Modal from './ui/Modal.svelte'
  const system = matchMedia('(prefers-color-scheme: dark)')
  let dark = $state(system.matches)
  let visible = $state(!document.hidden)
  let Surface = $state<Component | null>(null)
  // The graph's time marker must keep up even when the native schedule
  // status is unchanged. Never poll in a hidden or closed window.
  $effect(() => {
    if (
      !visible ||
      panel ||
      (ui.page !== 'auto' &&
        !(ui.page === 'home' && (ui.automation.pausedUntil || ui.automation.manualUntil)))
    )
      return
    let timer: ReturnType<typeof setTimeout>
    const update = () => {
      const now = Date.now()
      ui.now = now
      timer = setTimeout(update, 60000 - (now % 60000) + 5)
    }
    update()
    return () => clearTimeout(timer)
  })
  $effect(() => {
    const root = document.documentElement
    root.dataset.theme = ui.cfg.theme === 'system' ? (dark ? 'dark' : 'light') : ui.cfg.theme
    if (ui.ready)
      document.title =
        appName() +
        (panel ? ' · ' + t('快速调节', 'Quick controls') : ui.demo ? ' · ' + t('演示', 'Demo') : '')
    root.lang = ui.cfg.language === 'zh' ? 'zh-CN' : ui.cfg.language
    void loadLanguage(ui.cfg.language).catch(fail)
    root.classList.toggle('keyboard', ui.keyboard)
  })
  onMount(() => {
    system.addEventListener('change', (e) => {
      dark = e.matches
    })
    document.addEventListener(
      'pointerdown',
      () => {
        ui.keyboard = false
      },
      true,
    )
    document.addEventListener(
      'keydown',
      () => {
        ui.keyboard = true
      },
      true,
    )
    document.addEventListener('visibilitychange', () => {
      visible = !document.hidden
      if (document.hidden) {
        flush()
        flushControls()
      } else ui.now = Date.now()
    })
    if (native)
      document.addEventListener('contextmenu', (e) => {
        if (!(e.target as HTMLElement)?.closest('input,textarea,code,.selectable')) e.preventDefault()
      })
    async function boot() {
      Surface = (panel ? await import('./Flyout.svelte') : await import('./Main.svelte')).default
      await start()
    }
    boot().catch((e) => {
      ui.error = String(e)
      if (native) void run('window_ready', { height: 260 })
    })
  })
  function key(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open]')) return
    if (panel) void closeWindow()
    else if (ui.toast) ui.toast = ''
  }
</script>

<svelte:window onkeydown={key} />
{#if ui.error}
  <div class="empty">
    <CircleAlert />
    <h2>{t('无法载入控制面板', 'Unable to open controls')}</h2>
    <p class="selectable">{ui.error}</p>
    <div class="row">
      <button class="secondary" onclick={() => location.reload()}>
        {t('重新载入', 'Reload')}
      </button><button class="subtle" onclick={() => win?.close()}>{t('关闭', 'Close')}</button>
    </div>
  </div>
{:else if ui.ready && Surface}
  <Surface />
  {#if ui.confirm}
    {const item = $derived(ui.confirm!)}
    <Modal title={item.title} close={() => (ui.confirm = null)} width={380}>
      <p>{item.body}</p>
      <div class="row end" style="margin-top:22px">
        <button class="secondary" onclick={() => (ui.confirm = null)}>{t('取消', 'Cancel')}</button>
        <button
          class="primary"
          onclick={() => {
            const action = item.run
            ui.confirm = null
            action()
          }}
        >
          {item.label}
        </button>
      </div>
    </Modal>
  {/if}
  {#if ui.toast && !document.querySelector('dialog[open]')}
    <div class={['toast', { bad: ui.toastError }]} role="status">
      {#if ui.toastError}<CircleAlert />{:else}<CircleCheck />{/if}
      <span>{ui.toast}</span><button
        class="icon small"
        aria-label={t('关闭提示', 'Dismiss')}
        onclick={() => (ui.toast = '')}
      >
        <X />
      </button>
    </div>
  {/if}
{:else}
  <div class="loading"><img src="/mark.svg" width="34" height="34" alt="" /></div>
{/if}

<style>
  .loading {
    height: 100%;
    display: grid;
    place-items: center;
  }
  .toast {
    z-index: 50;
    position: fixed;
    bottom: 18px;
    width: max-content;
    max-width: calc(100vw - 30px);
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 10px 9px 15px;
    border-radius: 12px;
    color: var(--btn-text);
    background: var(--btn);
    font-size: 13px;
    box-shadow: var(--shadow);
    overflow-wrap: anywhere;
  }
  .toast .icon {
    color: inherit;
    opacity: 0.7;
  }
  .toast.bad {
    background: #8b372c;
    color: #fff3eb;
  }
  .toast .icon:hover {
    background: #bbbbbb33;
  }
</style>
