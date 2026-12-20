<script lang="ts">
  import { active, applyPreset, sceneName, ui, t, go } from '../model.svelte'
  import SceneArt from './SceneArt.svelte'
  let { compact = false }: { compact?: boolean } = $props()
  const scenes = $derived(ui.cfg.presets.slice(0, 4))
</script>

{#if scenes.length}
  <div class={['quick', { compact }]} style:--cols={scenes.length}>
    {#each scenes as scene (scene.id)}
      {const chosen = $derived(
        active().length > 0 &&
          active().every((d) => d.brightness === (scene.values[d.id] ?? scene.level)),
      )}
      {const level = $derived(
        Object.keys(scene.values).length ? t('分屏', 'Per display') : scene.level + '%',
      )}
      <button
        class={{ selected: chosen }}
        title={sceneName(scene) + ' · ' + level}
        aria-pressed={chosen}
        disabled={!active().length}
        onclick={() => applyPreset(scene)}
      >
        <SceneArt icon={scene.icon} size={compact ? 22 : 31} />
        <div class="text">
          <span class="truncate">{sceneName(scene)}</span>{#if !compact}<small>{level}</small>{/if}
        </div>
      </button>
    {/each}
  </div>
{:else}
  <button class="action" onclick={() => go('presets')}>{t('添加场景预设', 'Create a scene')}</button>
{/if}

<style>
  .quick {
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    gap: 13px;
  }
  button {
    gap: 14px;
    padding: 14px 12px;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 14px;
    min-width: 0;
    height: 80px;
  }
  .text {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    min-width: 0;
    line-height: 1.5;
  }
  .text span {
    max-width: 100%;
    font-size: 14px;
    font-weight: 680;
  }
  .text small {
    line-height: 1.4;
    font-weight: 590;
    font-variant-numeric: tabular-nums;
  }
  button.selected {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--active) 46%, var(--canvas));
  }
  @media (hover: hover) {
    button:not(:disabled):hover {
      border-color: var(--line-strong);
      background: var(--soft);
    }
    button.selected:not(:disabled):hover {
      border-color: var(--accent);
      background: var(--active);
    }
  }
  .compact {
    gap: 6px;
  }
  .compact button {
    height: 58px;
    flex-direction: column;
    gap: 4px;
    padding: 5px;
    border: 1px solid transparent;
    background: none;
    border-radius: 10px;
  }
  .compact .text {
    max-width: 100%;
  }
  .compact .text span {
    font-size: 12px;
    font-weight: 600;
  }
  .compact button:hover {
    background: var(--hover);
  }
  .compact .selected {
    background: var(--active);
    color: var(--accent-text);
  }
  @container (max-width:650px) {
    .quick {
      gap: 8px;
    }
    button {
      gap: 9px;
      padding: 11px 9px;
      height: 74px;
    }
    .text span {
      font-size: 13px;
    }
    button :global(.art) {
      width: 26px;
      height: 26px;
    }
  }
  @container (max-width:525px) {
    .quick {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
