<script lang="ts">
  import type { SceneIcon } from '../types'
  let { icon, size = 32 }: { icon: SceneIcon; size?: number } = $props()
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 36 36"
  fill="none"
  stroke-linecap="round"
  stroke-linejoin="round"
  stroke-width="1.8"
  aria-hidden="true"
  class={'art ' + icon}
>
  {#if icon === 'focus'}
    <path fill="currentColor" opacity=".21" d="M7 18a11 11 0 1 0 22 0 11 11 0 1 0-22 0" />
    <circle cx="18" cy="18" r="7.6" stroke="currentColor" fill="currentColor" fill-opacity=".34" />
    <path
      stroke="currentColor"
      d="M18 2.5V6m0 24v3.5M2.5 18H6m24 0h3.5M7 7l2.6 2.6m16.8 16.8L29 29M7 29l2.6-2.6M26.4 9.6 29 7"
    />
  {:else if icon === 'read'}
    <path fill="currentColor" opacity=".21" d="M3 8q8-3 15 2 7-5 15-2v21q-8-3-15 1-7-4-15-1z" />
    <path
      stroke="currentColor"
      d="M3.5 7.5q8-3.5 14.5 2 6.5-5.5 14.5-2v20q-7.5-3.5-14.5 2-7-5.5-14.5-2zM18 10v19M8 12q3-.7 6 1m-6 4q3-.7 6 1m8-5q3-1.7 6-1m-6 6q3-1.7 6-1"
    />
  {:else if icon === 'cinema'}
    <rect
      x="3"
      y="6.5"
      width="30"
      height="23"
      rx="4.5"
      stroke="currentColor"
      fill="currentColor"
      fill-opacity=".14"
    />
    <path stroke="currentColor" d="M8 7v22M28 7v22M4 13h4m-4 5h4m-4 5h4m20-10h4m-4 5h4m-4 5h4" />
    <path
      fill="currentColor"
      d="M15 13.5c0-.7.8-1.1 1.4-.7l7 4.4a1 1 0 0 1 0 1.6l-7 4.4c-.6.4-1.4 0-1.4-.7z"
    />
  {:else if icon === 'night'}
    <path
      stroke="currentColor"
      fill="currentColor"
      fill-opacity=".2"
      d="M30 22A13.5 13.5 0 0 1 13 5a13.5 13.5 0 1 0 17 17z"
    />
    <path
      fill="currentColor"
      d="M24 2c.8 5.7 1.5 6.5 7 7-5.5.7-6.2 1.3-7 7-.6-5.7-1.6-6.3-7-7 5.4-.5 6.4-1.3 7-7z"
    />
    <circle cx="31" cy="16.5" r="1.4" fill="currentColor" />
  {:else if icon === 'dawn'}
    <path stroke="currentColor" fill="currentColor" fill-opacity=".2" d="M8 22a10 10 0 0 1 20 0z" />
    <path stroke="currentColor" d="M2 22h32M6 27h24m-19 5h14M18 4v3M6 9l2 2m22-2-2 2" />
  {:else}
    <path
      stroke="currentColor"
      fill="currentColor"
      fill-opacity=".16"
      d="M18 3l4.5 9.4 10.5 1.5-7.6 7.3 1.8 10.4L18 26.8 8.8 31.6l1.8-10.4L3 13.9l10.5-1.5z"
    />
  {/if}
</svg>

<style>
  .art {
    display: block;
    flex: none;
  }
  .focus {
    color: var(--gold);
  }
  .read {
    color: var(--sage);
  }
  .cinema {
    color: var(--blue);
  }
  .night {
    color: var(--iris);
  }
  .dawn {
    color: var(--accent);
  }
  .custom {
    color: var(--rose);
  }
</style>
