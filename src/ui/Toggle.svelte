<script lang="ts">
  let {
    checked,
    label,
    onchange,
    disabled = false,
    small = false,
  }: {
    checked: boolean
    label: string
    onchange: (v: boolean) => void
    disabled?: boolean
    small?: boolean
  } = $props()
</script>

<button
  class={['toggle', { small }]}
  role="switch"
  aria-checked={checked}
  aria-label={label}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span></span>
</button>

<style>
  .toggle {
    width: 40px;
    height: 32px;
    flex: none;
    position: relative;
    padding: 0;
    --h: 22px;
    --w: 40px;
    --r: 16px;
  }
  .toggle.small {
    --h: 19px;
    --w: 34px;
    --r: 13px;
    width: 34px;
    height: 26px;
  }
  span {
    display: block;
    position: relative;
    width: var(--w);
    height: var(--h);
    border-radius: 20px;
    background: var(--switch);
    transition: background-color 130ms;
  }
  span::after {
    content: '';
    width: var(--r);
    height: var(--r);
    background: var(--knob);
    position: absolute;
    top: 3px;
    left: 3px;
    border-radius: 50%;
    box-shadow: 0 1px 2px #13101222;
    transition: transform 150ms var(--ease);
  }
  [aria-checked='true'] span {
    background: var(--handle);
  }
  [aria-checked='true'] span::after {
    transform: translateX(calc(var(--w) - var(--r) - 6px));
  }
  @media (hover: hover) {
    .toggle:hover span {
      box-shadow: 0 0 0 4px var(--hover);
    }
  }
  @media (forced-colors: active) {
    span {
      border: 1px solid ButtonText;
    }
    span::after {
      background: ButtonText;
    }
  }
</style>
