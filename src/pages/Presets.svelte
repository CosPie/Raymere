<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import ChevronUp from '@lucide/svelte/icons/chevron-up'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import Layers3 from '@lucide/svelte/icons/layers'
  import {
    ui,
    t,
    sceneName,
    active,
    applyPreset,
    change,
    ask,
    sceneEditor,
    notify,
    displayName,
  } from '../model.svelte'
  import type { Preset } from '../types'
  import SceneArt from '../ui/SceneArt.svelte'
  function move(index: number, by: number) {
    void change((c) => {
      const [scene] = c.presets.splice(index, 1)
      c.presets.splice(index + by, 0, scene)
    })
  }
  function remove(p: Preset) {
    const refs =
      ui.cfg.shortcuts.filter((k) => k.preset === p.id && k.action === 'preset').length +
      ui.cfg.profiles.filter((r) => r.preset === p.id).length
    ask(
      t('删除「{value}」？', 'Delete {value}?', sceneName(p)),
      refs
        ? t(
            '还会删除 {value} 条关联的快捷键或应用规则。',
            'This will remove {value} linked shortcuts or app rules.',
            refs,
          )
        : t('当前屏幕亮度不会变化。', 'Your current brightness will stay the same.'),
      t('删除', 'Delete'),
      () => {
        void change((c) => {
          c.presets = c.presets.filter((s) => s.id !== p.id)
          c.shortcuts = c.shortcuts.filter((k) => !(k.action === 'preset' && k.preset === p.id))
          c.profiles = c.profiles.filter((r) => r.preset !== p.id)
        })
      },
    )
  }
</script>

<div class="padded">
  <header class="page-head">
    <div>
      <h1>{t('场景预设', 'Scenes')}</h1>
      <p>
        {t(
          '前四个场景会出现在首页和快速面板。',
          'Your first four scenes appear in both brightness panels.',
        )}
      </p>
    </div>
    <button class="primary" disabled={ui.cfg.presets.length >= 32} onclick={() => sceneEditor()}>
      <Plus />{t('新建场景', 'New scene')}
    </button>
  </header>
  {#each ui.cfg.presets as scene, i (scene.id)}
    {const chosen = $derived(
      active().length > 0 && active().every((d) => d.brightness === (scene.values[d.id] ?? scene.level)),
    )}
    <section class="scene">
      <SceneArt icon={scene.icon} size={36} />
      <div class="grow">
        <div class="row">
          <h3 class="truncate" title={sceneName(scene)}>{sceneName(scene)}</h3>
          {#if chosen}<span class="tag on">{t('当前', 'Active')}</span>{/if}
        </div>
        <p class="truncate">
          {#if Object.keys(scene.values).length && active().length}
            {active()
              .map((d) => displayName(d) + ' ' + (scene.values[d.id] ?? scene.level) + '%')
              .join(' · ')}
          {:else}{t('亮度 ', 'Brightness ')}{scene.level}%{/if}
        </p>
      </div>
      <div class="actions">
        <button
          class="icon"
          title={t('上移', 'Move up')}
          aria-label={t('上移', 'Move up')}
          disabled={i === 0}
          onclick={() => move(i, -1)}
        >
          <ChevronUp />
        </button>
        <button
          class="icon"
          title={t('下移', 'Move down')}
          aria-label={t('下移', 'Move down')}
          disabled={i === ui.cfg.presets.length - 1}
          onclick={() => move(i, 1)}
        >
          <ChevronDown />
        </button>
        <button
          class="icon"
          title={t('编辑', 'Edit')}
          aria-label={t('编辑', 'Edit')}
          onclick={() => sceneEditor(scene)}
        >
          <Pencil />
        </button>
        <button
          class="icon danger"
          title={t('删除', 'Delete')}
          aria-label={t('删除', 'Delete')}
          onclick={() => remove(scene)}
        >
          <Trash2 />
        </button>
        <button class="secondary" disabled={!active().length} onclick={() => applyPreset(scene)}>
          {t('应用', 'Apply')}
        </button>
      </div>
    </section>
  {:else}
    <div class="empty">
      <Layers3 />
      <h3>{t('还没有场景', 'No scenes yet')}</h3>
      <p>
        {t(
          '把常用亮度组合保存为场景，即可一键切换。',
          'Save your favorite brightness combinations to switch with one click.',
        )}
      </p>
    </div>
  {/each}
</div>

<style>
  .scene {
    display: flex;
    align-items: center;
    gap: 21px;
    border-bottom: 1px solid var(--line);
    padding: 21px 3px;
  }
  .scene h3 {
    font-size: 16px;
  }
  .scene p {
    margin-top: 4px;
  }
  .actions {
    gap: 3px;
  }
  .secondary {
    height: 32px;
    margin-left: 10px;
  }
  .actions :global(svg) {
    width: 16px;
    height: 16px;
  }
  @container (max-width:520px) {
    .scene {
      flex-wrap: wrap;
      gap: 11px;
    }
    .actions {
      width: 100%;
      justify-content: flex-end;
    }
    .scene .grow {
      flex-basis: 65%;
    }
  }
</style>
