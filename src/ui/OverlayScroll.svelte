<script lang="ts">
  import { onMount } from 'svelte'
  // Keep native scrolling (wheel, keys and touch). Only the visible thumb
  // floats over the art, so expanding a display never changes its crop.
  let { viewport, overArt = $bindable(true) }: { viewport: HTMLElement; overArt: boolean } = $props()
  let thumb!: HTMLDivElement
  let ratio = 0
  let drag: { y: number; scroll: number } | undefined
  onMount(() => {
    const top = 40
    const art = viewport.querySelector<HTMLElement>('.landscape')
    let artBottom = 0
    function position() {
      const y = viewport.scrollTop
      overArt = artBottom - y >= 36
      thumb.style.transform = 'translateY(' + y * ratio + 'px)'
    }
    function measure() {
      artBottom = art ? art.offsetTop + art.offsetHeight : 0
      const height = viewport.clientHeight
      const overflow = viewport.scrollHeight - height
      const rail = height - top - 5
      const length = Math.max(32, (rail * height) / viewport.scrollHeight)
      ratio = overflow > 0 ? Math.max(0, (rail - length) / overflow) : 0
      thumb.hidden = !ratio
      thumb.style.top = top + 'px'
      thumb.style.height = length + 'px'
      position()
    }
    const observer = new ResizeObserver(measure)
    observer.observe(viewport)
    for (const el of viewport.children) observer.observe(el)
    viewport.addEventListener('scroll', position, { passive: true })
    measure()
    return () => {
      observer.disconnect()
      viewport.removeEventListener('scroll', position)
    }
  })
</script>

<div
  aria-hidden="true"
  class="thumb"
  bind:this={thumb}
  hidden
  onpointerdown={(e) => {
    if (e.button !== 0 || !e.isPrimary || !ratio) return
    thumb.setPointerCapture(e.pointerId)
    drag = { y: e.clientY, scroll: viewport.scrollTop }
  }}
  onpointermove={(e) => {
    if (drag && ratio && thumb.hasPointerCapture(e.pointerId))
      viewport.scrollTop = drag.scroll + (e.clientY - drag.y) / ratio
  }}
  onlostpointercapture={() => (drag = undefined)}
  onwheel={(e) => {
    viewport.scrollTop +=
      e.deltaY * (e.deltaMode === 1 ? 36 : e.deltaMode === 2 ? viewport.clientHeight : 1)
  }}
></div>

<style>
  .thumb {
    position: fixed;
    z-index: 3;
    right: 1px;
    width: 11px;
    touch-action: none;
  }
  .thumb::before {
    position: absolute;
    content: '';
    inset: 0 3px 0 4px;
    border-radius: 5px;
    background: var(--muted);
    opacity: 0.36;
  }
  .thumb:hover::before,
  .thumb:active::before {
    opacity: 0.72;
    inset-inline: 2px;
  }
  @media (forced-colors: active) {
    .thumb {
      display: none;
    }
  }
</style>
