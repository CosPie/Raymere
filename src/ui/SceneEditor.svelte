<script lang="ts">
  import Check from '@lucide/svelte/icons/check'
  import { ui, t, label, copy, change, active, displayName, notify, sceneName } from '../model.svelte'
  import { iconNames } from '../types'
  import SceneArt from './SceneArt.svelte'
  import Modal from './Modal.svelte'
  import Toggle from './Toggle.svelte'
  import Value from './Value.svelte'
  import Slider from './Slider.svelte'
  let scene = $state(copy(ui.editing!))
  let separate = $state(Object.keys(scene.values).length > 0)
  let busy = $state(false)
  let error = $state('')
  function close() {
    ui.editing = null
  }
  async function save() {
    if (busy) return
    const saved = copy(scene)
    saved.name = saved.name.trim()
    if (!saved.name && !scene.id) {
      error = t('请给场景起个名字', 'Enter a scene name')
      return
    }
    if (!separate) saved.values = {}
    else for (const d of active()) saved.values[d.id] ??= d.brightness ?? saved.level
    busy = true
    const ok = await change((cfg) => {
      const index = cfg.presets.findIndex((p) => p.id === saved.id)
      if (index >= 0) cfg.presets[index] = saved
      else {
        saved.id = 'scene-' + Date.now().toString(36)
        cfg.presets.unshift(saved)
      }
    })
    busy = false
    if (!ok) {
      error = ui.toast
      return
    }
    close()
    notify(t('已保存「{value}」', '{value} saved', sceneName(saved)))
  }
</script>

<Modal
  title={scene.id ? t('编辑场景', 'Edit scene') : t('保存当前场景', 'Save current scene')}
  {close}
  width={448}
>
  <form
    class="stack"
    onsubmit={(e) => {
      e.preventDefault()
      void save()
    }}
  >
    <label class="field">
      {t('场景名称', 'Name')}
      <input
        placeholder={scene.id ? label(scene.icon) : t('例如，深夜写作', 'e.g. Late writing')}
        bind:value={scene.name}
        maxlength="32"
      />
    </label>
    <div class="icons">
      {#each iconNames as icon}
        <button
          type="button"
          title={label(icon)}
          aria-label={label(icon)}
          aria-pressed={scene.icon === icon}
          onclick={() => (scene.icon = icon)}
        >
          <SceneArt {icon} size={25} />
        </button>
      {/each}
    </div>
  </form>
  <div class="stack controls">
    {#if active().length > 1 || separate}
      <div class="spread">
        <h3>{t('分别设置每块屏幕', 'Per-display levels')}</h3>
        <Toggle
          small
          label={t('分屏设置', 'Per display')}
          checked={separate}
          onchange={(v) => (separate = v)}
        />
      </div>
    {/if}
    {#if separate}
      {#each active() as d}
        <div>
          <div class="spread">
            <span class="truncate">{displayName(d)}</span>
            <Value
              small
              label={displayName(d)}
              value={scene.values[d.id] ?? d.brightness ?? scene.level}
              oninput={(v) => (scene.values[d.id] = v)}
            />
          </div>
          <Slider
            small
            value={scene.values[d.id] ?? d.brightness ?? scene.level}
            label={displayName(d)}
            oninput={(v) => (scene.values[d.id] = v)}
          />
        </div>
      {/each}
    {/if}
    <div>
      {const text = $derived(
        separate ? t('其他屏幕默认亮度', 'Other displays') : t('亮度', 'Brightness'),
      )}
      <div class="spread">
        <span>{text}</span><Value
          small
          value={scene.level}
          label={text}
          oninput={(v) => (scene.level = v)}
        />
      </div>
      <Slider value={scene.level} label={text} oninput={(v) => (scene.level = v)} />
    </div>
    {#if error}<p class="danger" role="alert">{error}</p>{/if}
    <div class="row end">
      <button class="secondary" onclick={close}>{t('取消', 'Cancel')}</button>
      <button class="primary" disabled={busy} onclick={save}><Check />{t('保存', 'Save')}</button>
    </div>
  </div>
</Modal>

<style>
  .icons {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 8px;
  }
  .icons button {
    padding: 10px 0;
    background: var(--soft);
    border: 1px solid var(--line);
  }
  .icons button[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--halo);
  }
  .controls {
    margin-top: 22px;
    font-size: 13px;
  }
</style>
