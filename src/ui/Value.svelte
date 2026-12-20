<script lang="ts">
  import { clamp, t } from '../model.svelte'
  let {
    value,
    label,
    oninput,
    small = false,
    min = 0,
    max = 100,
  }: {
    value: number
    label: string
    oninput: (v: number) => void
    small?: boolean
    min?: number
    max?: number
  } = $props()
  let editing = $state(false)
  let draft = $state('')
  function commit() {
    if (!editing) return
    editing = false
    if (draft.trim() && Number.isFinite(Number(draft))) oninput(clamp(Number(draft), min, max))
  }
  function focus(node: HTMLInputElement) {
    node.focus()
    node.select()
  }
</script>

{#if editing}
  <input
    class={['value input', { small }]}
    aria-label={label}
    inputmode="numeric"
    maxlength="3"
    bind:value={draft}
    {@attach focus}
    onblur={commit}
    onkeydown={(e) => {
      if (e.key === 'Enter') {
        e.preventDefault()
        commit()
      }
      if (e.key === 'Escape') {
        e.stopPropagation()
        editing = false
      }
    }}
  />
{:else}
  <button
    class={['value', { small }]}
    aria-label={label + ' ' + value + '%'}
    title={t('点击输入精确数值', 'Click to enter a value')}
    onclick={() => {
      draft = String(value)
      editing = true
    }}
  >
    {value}<span>%</span>
  </button>
{/if}

<style>
  .value {
    display: flex;
    justify-content: flex-end;
    align-items: baseline;
    text-align: right;
    line-height: 1.15;
    padding: 1px 3px;
    gap: 2px;
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.035em;
    color: var(--ink);
    min-width: 63px;
    font-variant-numeric: tabular-nums;
    border-radius: 6px;
  }
  .value span {
    font-size: 0.58em;
    font-weight: 650;
    color: var(--muted);
  }
  .value.small {
    font-size: 18px;
    min-width: 48px;
    gap: 1.5px;
  }
  .input.value {
    min-width: 0;
    width: 65px;
    padding-right: 6px;
    font-size: 21px;
    height: 32px;
  }
  .input.value.small {
    width: 48px;
    height: 24px;
    font-size: 16px;
  }
  .value:hover {
    color: var(--accent-text);
  }
</style>
