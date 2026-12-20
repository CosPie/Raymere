<script lang="ts">
  import { clamp, ui } from '../model.svelte'
  let {
    value,
    label,
    oninput,
    oncommit = () => {},
    min = 0,
    max = 100,
    small = false,
    disabled = false,
    step = 1,
    wheelStep,
    unit = '%',
    onstart,
    onend,
  }: {
    value: number
    label: string
    oninput: (n: number) => void
    oncommit?: () => void
    min?: number
    max?: number
    step?: number
    small?: boolean
    disabled?: boolean
    wheelStep?: number
    unit?: string
    onstart?: () => void
    onend?: () => void
  } = $props()
  let amount = $derived(((value - min) / Math.max(1, max - min)) * 100)
  let distance = 0,
    lastWheel = 0
  function move(by: number) {
    if (disabled) return
    oninput(clamp(value + by, min, max))
    oncommit()
  }
  function wheel(node: HTMLInputElement) {
    function scroll(e: WheelEvent) {
      if (disabled || e.ctrlKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return
      e.preventDefault()
      const now = performance.now()
      if (now - lastWheel > 180 || Math.sign(distance) !== Math.sign(e.deltaY)) distance = 0
      lastWheel = now
      distance += e.deltaY * (e.deltaMode === 1 ? 36 : 1)
      if (Math.abs(distance) < 36) return
      const steps = Math.min(5, Math.max(1, Math.round(Math.abs(distance) / 100)))
      const direction = ui.cfg.invertScroll ? Math.sign(distance) : -Math.sign(distance)
      move(direction * steps * (e.shiftKey ? 1 : (wheelStep ?? ui.cfg.step)))
      distance = 0
    }
    node.addEventListener('wheel', scroll, { passive: false })
    return () => node.removeEventListener('wheel', scroll)
  }
</script>

<div class={['range', { small, disabled }]}>
  <input
    type="range"
    {disabled}
    {min}
    {max}
    {value}
    {step}
    {@attach wheel}
    aria-label={label}
    aria-valuetext={value + unit}
    style:--amount={amount + '%'}
    oninput={(e) => oninput(e.currentTarget.valueAsNumber)}
    onpointerdown={onstart}
    onchange={oncommit}
    onpointerup={onend ?? oncommit}
    onpointercancel={onend ?? oncommit}
    onlostpointercapture={onend}
    onkeydown={(e) => {
      if (!e.shiftKey) return
      const sign = ['ArrowUp', 'ArrowRight'].includes(e.key)
        ? 1
        : ['ArrowDown', 'ArrowLeft'].includes(e.key)
          ? -1
          : 0
      if (sign) {
        e.preventDefault()
        move(sign * ui.cfg.step)
      }
    }}
  />
</div>

<style>
  .range {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    width: 100%;
    height: 32px;
    --diam: 17px;
    --rail: 6px;
    --ring: 3px;
  }
  .small {
    --diam: 14px;
    --rail: 5px;
    --ring: 2.5px;
    height: 27px;
  }
  input {
    --pos: calc(var(--amount) * (1 - 0) + (50% - var(--amount)) * 0.025);
    --start: var(--track-from);
    --end: var(--accent);
    appearance: none;
    -webkit-appearance: none;
    outline-offset: 1px;
    display: block;
    margin: 0;
    padding: 0;
    flex: 1 1 0;
    min-width: 24px;
    width: 100%;
    height: 100%;
    cursor: pointer;
    background: none;
    border: 0;
    border-radius: 7px;
    touch-action: none;
  }
  input::-webkit-slider-runnable-track {
    background: linear-gradient(90deg, var(--start), var(--end) var(--pos), var(--track) var(--pos));
    height: var(--rail);
    border-radius: 10px;
  }
  input::-webkit-slider-thumb {
    appearance: none;
    height: var(--diam);
    width: var(--diam);
    margin-top: calc((var(--rail) - var(--diam)) / 2);
    border-radius: 50%;
    background: #fffaf3;
    border: var(--ring) solid var(--handle);
    box-shadow:
      0 1px 4px #6f35172e,
      0 0 0 1px #7d401613;
    transition:
      box-shadow 120ms,
      transform 120ms var(--ease);
  }
  input::-moz-range-track {
    height: var(--rail);
    border-radius: 10px;
    background: var(--track);
  }
  input::-moz-range-progress {
    height: var(--rail);
    border-radius: 10px;
    background: var(--accent);
  }
  input::-moz-range-thumb {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #fffaf3;
    border: 3px solid var(--handle);
  }
  @media (hover: hover) {
    input:hover:enabled::-webkit-slider-thumb {
      box-shadow: 0 0 0 5px var(--halo);
    }
  }
  input:active:enabled::-webkit-slider-thumb {
    transform: scale(1.12);
    box-shadow: 0 0 0 6px var(--halo);
  }
  input:disabled {
    cursor: default;
    filter: grayscale(1);
    opacity: 0.42;
  }
  @media (forced-colors: active) {
    input {
      appearance: auto;
    }
  }
</style>
