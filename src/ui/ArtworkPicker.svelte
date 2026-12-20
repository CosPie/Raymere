<script lang="ts">
  import { tick } from 'svelte'
  import Check from '@lucide/svelte/icons/check'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw'
  import { artworkFor, t, updateMonitor } from '../model.svelte'
  import type { Device } from '../types'

  let { device }: { device: Device } = $props()
  let open = $state(false)
  let trigger!: HTMLButtonElement
  let gallery = $state<HTMLDivElement>()
  const selected = $derived(artworkFor(device))
  const names = $derived([
    t('松岸朝阳', 'Sunrise on the lake'),
    t('月下飞瀑', 'Moonlit falls'),
    t('碧水红帆', 'Crimson sail'),
    t('枫桥秋色', 'Autumn bridge'),
    t('雪岭晨光', 'Alpine dawn'),
    t('紫霞楼阁', 'Violet dusk'),
    t('春樱双鹤', 'Cranes in bloom'),
    t('金色梯田', 'Golden terraces'),
  ])
  function choose(index: number) {
    if (index === selected) return
    const { id, artwork } = device
    void updateMonitor(id, (m) => {
      if (index === artwork) delete m.artwork
      else m.artwork = index
    })
  }
  async function toggle() {
    open = !open
    if (open) {
      await tick()
      gallery?.scrollIntoView({ block: 'nearest' })
    }
  }
  function escape(e: KeyboardEvent) {
    if (!open || e.key !== 'Escape' || e.defaultPrevented) return
    e.preventDefault()
    open = false
    trigger.focus()
  }
</script>

<svelte:window onkeydown={escape} />
<div class="pictures">
  <div class="setting">
    <div>
      <h3>{t('显示器图片', 'Display picture')}</h3>
      <small>{names[selected]}</small>
    </div>
    <button class="picker" bind:this={trigger} aria-expanded={open} onclick={toggle}>
      <img src={`/art/screens/${selected}.webp`} alt="" />
      {t('更换图片', 'Change picture')}
      <ChevronDown />
    </button>
  </div>
  {#if open}
    <div class="gallery" bind:this={gallery}>
      <div class="choices" role="group" aria-label={t('显示器图片', 'Display picture')}>
        {#each names as name, index}
          <button
            title={name}
            aria-label={name}
            aria-pressed={index === selected}
            onclick={() => choose(index)}
          >
            <img src={`/art/screens/${index}.webp`} alt="" />
            {#if index === selected}<span><Check /></span>{/if}
          </button>
        {/each}
      </div>
      <div class="spread">
        <small>
          {t('只在映昼中显示，不更改桌面壁纸。', 'Only used in Raymere. Your wallpaper stays the same.')}
        </small>
        <button
          class="subtle"
          disabled={selected === device.artwork}
          onclick={() => choose(device.artwork)}
        >
          <RotateCcw />{t('恢复默认', 'Reset')}
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .pictures {
    border-bottom: 1px solid var(--line);
  }
  .setting {
    border: 0;
  }
  .picker {
    font-size: 13px;
    font-weight: 600;
    gap: 10px;
    padding: 5px 8px 5px 5px;
    color: var(--body);
    text-align: start;
  }
  .picker:hover,
  .picker[aria-expanded='true'] {
    background: var(--hover);
    color: var(--accent-text);
  }
  .picker img {
    width: 64px;
    aspect-ratio: 16/9;
    border-radius: 5px;
  }
  .picker :global(svg.lucide) {
    width: 15px;
    height: 15px;
    flex: none;
  }
  .picker[aria-expanded='true'] :global(svg) {
    transform: rotate(180deg);
  }
  .gallery {
    padding: 1px 3px 12px;
    scroll-margin-block: 12px;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 14px;
    margin: 0 0 13px;
  }
  .choices button {
    position: relative;
    aspect-ratio: 16/9;
    min-width: 0;
  }
  .choices img {
    width: 100%;
    height: 100%;
    border-radius: inherit;
    object-fit: cover;
  }
  .choices button:hover {
    box-shadow: 0 0 0 2px var(--line-strong);
  }
  .choices button[aria-pressed='true'] {
    box-shadow:
      0 0 0 2px var(--canvas),
      0 0 0 4px var(--accent);
  }
  .choices button:focus-visible {
    outline-offset: 5px;
  }
  .choices span {
    position: absolute;
    right: 6px;
    bottom: 6px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: #fffaf1;
    color: #ad4016;
    box-shadow: 0 1px 4px #231b1366;
  }
  .choices :global(svg.lucide) {
    width: 14px;
    height: 14px;
    stroke-width: 3;
  }
  .subtle {
    flex: none;
  }
  @container (max-width:500px) {
    .choices {
      gap: 10px;
    }
    .picker img {
      width: 48px;
    }
    .choices span {
      right: 3px;
      bottom: 3px;
      width: 16px;
      height: 16px;
    }
  }
  @media (forced-colors: active) {
    .choices button[aria-pressed='true'] {
      outline: 2px solid Highlight;
      outline-offset: 2px;
    }
    .choices span {
      background: Canvas;
      color: CanvasText;
    }
  }
</style>
