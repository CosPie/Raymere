<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import X from '@lucide/svelte/icons/x'
  import { t } from '../model.svelte'
  let {
    title,
    close,
    children,
    width = 420,
  }: { title: string; close: () => void; children: Snippet; width?: number } = $props()
  let dialog!: HTMLDialogElement
  onMount(() => {
    dialog.showModal()
    return () => dialog?.close()
  })
</script>

<dialog
  bind:this={dialog}
  aria-label={title}
  style:--dialog={width + 'px'}
  oncancel={(e) => {
    e.preventDefault()
    close()
  }}
  onpointerdown={(e) => {
    const r = dialog.getBoundingClientRect()
    if (
      e.target === dialog &&
      (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
    )
      close()
  }}
>
  <div class="spread top">
    <h2>{title}</h2>
    <button class="icon" aria-label={t('关闭', 'Close')} onclick={close}><X /></button>
  </div>
  {@render children()}
</dialog>

<style>
  dialog {
    color: var(--ink);
    border: 1px solid var(--line);
    background: var(--raised);
    box-shadow: var(--shadow);
    padding: 22px 24px;
    width: min(var(--dialog), calc(100vw - 34px));
    border-radius: 18px;
    max-height: calc(100dvh - 28px);
    overflow: auto;
  }
  dialog::backdrop {
    background: #14171e51;
  }
  .top {
    margin-bottom: 16px;
  }
  .top button {
    margin-right: -5px;
  }
  @media (prefers-reduced-motion: no-preference) {
    :global(html:not(.keyboard)) dialog[open] {
      animation: arrive 0.16s var(--ease);
    }
  }
  @keyframes arrive {
    from {
      transform: translateY(4px);
    }
  }
</style>
