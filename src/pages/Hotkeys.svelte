<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Trash2 from '@lucide/svelte/icons/trash-2'
  import Keyboard from '@lucide/svelte/icons/keyboard'
  import Check from '@lucide/svelte/icons/check'
  import Mouse from '@lucide/svelte/icons/mouse'
  import {
    ui,
    t,
    copy,
    active,
    change,
    displayName,
    sceneName,
    ask,
    notify,
    native,
  } from '../model.svelte'
  import type { Shortcut, ShortcutAction } from '../types'
  import Toggle from '../ui/Toggle.svelte'
  import Modal from '../ui/Modal.svelte'
  let editor = $state<Shortcut | null>(null)
  let index = $state(-1)
  let error = $state('')
  let saving = $state(false)
  let actions: Record<ShortcutAction, string> = $derived({
    up: t('提高亮度', 'Increase brightness'),
    down: t('降低亮度', 'Decrease brightness'),
    cycle: t('切换到下一个场景', 'Next scene'),
    set: t('设置亮度', 'Set brightness'),
    preset: t('应用场景', 'Apply scene'),
    panel: t('打开或收起快速面板', 'Toggle quick panel'),
    pause: t('暂停或恢复自动调节', 'Pause or resume automation'),
    link: t('切换亮度绑定', 'Toggle linked levels'),
    sleep: t('所有屏幕休眠', 'Sleep all displays'),
  })
  function usesLevel(k: Shortcut) {
    return ['up', 'down', 'set'].includes(k.action)
  }
  function name(id: string) {
    const d = ui.snapshot.devices.find((d) => d.id === id)
    return id === 'all'
      ? t('所有显示器', 'All displays')
      : id === 'primary'
        ? t('主显示器', 'Primary display')
        : id === 'cursor'
          ? t('光标所在屏幕', 'Display at cursor')
          : d
            ? displayName(d)
            : t('未连接', 'Disconnected')
  }
  function title(k: Shortcut) {
    const preset = ui.cfg.presets.find((s) => s.id === k.preset)
    return (
      actions[k.action] +
      (usesLevel(k)
        ? ' ' + k.value + '%'
        : k.action === 'preset' && preset
          ? ' · ' + sceneName(preset)
          : '')
    )
  }
  function pretty(keys: string) {
    return keys
      .split('+')
      .filter(Boolean)
      .map((k) =>
        k
          .replace(/^Key(?=[A-Z]$)/, '')
          .replace(/^Digit/, '')
          .replace('Super', 'Win')
          .replace('ArrowUp', '↑')
          .replace('ArrowDown', '↓')
          .replace('ArrowLeft', '←')
          .replace('ArrowRight', '→'),
      )
  }
  function edit(i: number) {
    index = i
    error = ''
    editor =
      i < 0
        ? {
            action: 'up',
            target: 'all',
            keys: '',
            preset: ui.cfg.presets[0]?.id ?? '',
            value: ui.cfg.step,
            enabled: true,
          }
        : copy(ui.cfg.shortcuts[i])
  }
  function record(e: KeyboardEvent) {
    if (!editor || ['Escape', 'Tab'].includes(e.code)) return
    e.preventDefault()
    if (/^(Control|Shift|Alt|Meta)(Left|Right)$/.test(e.code)) return
    if (!e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) {
      error = t('请同时按住 Ctrl、Alt、Shift 或 Win。', 'Include Ctrl, Alt, Shift or Win.')
      return
    }
    const keys = [
      e.ctrlKey ? 'Ctrl' : '',
      e.altKey ? 'Alt' : '',
      e.shiftKey ? 'Shift' : '',
      e.metaKey ? 'Super' : '',
      e.code,
    ]
      .filter(Boolean)
      .join('+')
    error = ''
    editor.keys = keys
  }
  async function save() {
    if (!editor || saving) return
    if (!editor.keys) {
      error = t('先按下需要的组合键。', 'Press the desired key combination first.')
      return
    }
    if (ui.cfg.shortcuts.some((k, i) => i !== index && k.keys === editor?.keys)) {
      error = t('这个组合键已绑定其他操作。', 'This shortcut already has an action.')
      return
    }
    if (
      usesLevel(editor) &&
      (!Number.isInteger(editor.value) ||
        editor.value < 0 ||
        editor.value > 100 ||
        (editor.action !== 'set' && editor.value === 0))
    ) {
      error = t('请检查亮度数值。', 'Check the brightness value.')
      return
    }
    const value = copy(editor)
    if (value.action === 'preset' && !value.preset) value.preset = ui.cfg.presets[0]?.id ?? ''
    if (!usesLevel(value)) value.target = 'all'
    saving = true
    const ok = await change((s) => {
      if (index < 0) s.shortcuts.push(value)
      else s.shortcuts[index] = value
    })
    saving = false
    if (ok) {
      editor = null
      notify(t('快捷键已保存', 'Shortcut saved'))
    } else error = ui.toast
  }
</script>

<div class="padded">
  <header class="page-head">
    <div>
      <h1>{t('快捷键', 'Shortcuts')}</h1>
      <p>
        {t(
          '全局生效，可指定单块屏幕或光标所在屏幕。',
          'Control all displays, one screen, or the display under your cursor.',
        )}
      </p>
    </div>
    <button class="primary" disabled={ui.cfg.shortcuts.length >= 64} onclick={() => edit(-1)}>
      <Plus />{t('添加快捷键', 'Add shortcut')}
    </button>
  </header>
  {#each ui.cfg.shortcuts as k, i}
    <div class="binding">
      <Toggle
        small
        checked={k.enabled}
        label={t('启用', 'Enable ') + title(k)}
        onchange={(v) => change((s) => (s.shortcuts[i].enabled = v))}
      />
      <div class="grow">
        <h3 class="truncate" title={title(k)}>{title(k)}</h3>
        <small class="truncate">
          {usesLevel(k)
            ? name(k.target)
            : k.action === 'pause'
              ? t('暂停 1 小时', 'Pause for 1 hour')
              : t('全局', 'Global')}
        </small>
      </div>
      <div class="keys">
        {#each pretty(k.keys) as part}<kbd>{part}</kbd>{/each}
      </div>
      <div class="actions">
        <button
          class="icon small"
          aria-label={t('编辑', 'Edit')}
          title={t('编辑', 'Edit')}
          onclick={() => edit(i)}
        >
          <Pencil />
        </button>
        <button
          class="icon small danger"
          aria-label={t('删除', 'Delete')}
          title={t('删除', 'Delete')}
          onclick={() =>
            ask(
              t('删除快捷键？', 'Delete shortcut?'),
              pretty(k.keys).join(' + ') + ' · ' + title(k),
              t('删除', 'Delete'),
              () => void change((s) => s.shortcuts.splice(i, 1)),
            )}
        >
          <Trash2 />
        </button>
      </div>
    </div>
  {:else}
    <div class="empty">
      <Keyboard />
      <h3>{t('还没有快捷键', 'No shortcuts yet')}</h3>
    </div>
  {/each}
  {#if ui.demo}<p class="notice">
      {t('演示模式不会注册系统快捷键。', 'Demo mode does not register global shortcuts.')}
    </p>{/if}
  <section class="group">
    <h2 class="row"><Mouse />{t('调节与反馈', 'Controls & feedback')}</h2>
    <div class="setting">
      <div>
        <h3>{t('多屏绑定方式', 'Linked brightness')}</h3>
        <small>
          {t(
            '开启亮度绑定后，按比例调节或让各屏增减相同的百分点。点击「同步亮度」可一次性对齐到主屏。',
            'Linked displays can scale proportionally or move by equal points. Match brightness copies the primary level once.',
          )}
        </small>
      </div>
      <select
        aria-label={t('多屏绑定方式', 'Linked brightness')}
        value={ui.cfg.relative ? 'relative' : 'ratio'}
        onchange={(e) => {
          const v = e.currentTarget.value
          void change((s) => (s.relative = v === 'relative'))
        }}
      >
        <option value="ratio">{t('按比例联动', 'Keep ratios')}</option>
        <option value="relative">{t('保留亮度差', 'Keep differences')}</option>
      </select>
    </div>
    <div class="setting">
      <div>
        <h3>{t('托盘滚轮调节', 'Scroll over the tray icon')}</h3>
        <small>
          {t('将鼠标停在映昼图标上滚动即可调整亮度。', 'Scroll on the tray icon to adjust brightness.')}
        </small>
      </div>
      <Toggle
        label={t('托盘滚轮调节', 'Tray wheel')}
        checked={ui.cfg.wheel}
        onchange={(v) => change((s) => (s.wheel = v))}
      />
    </div>
    {#if ui.cfg.wheel}
      <div class="setting">
        <h3>{t('滚轮控制的屏幕', 'Tray wheel target')}</h3>
        <select
          style="max-width:52%"
          aria-label={t('滚轮控制的屏幕', 'Tray wheel target')}
          value={ui.cfg.wheelTarget}
          onchange={(e) => {
            const id = e.currentTarget.value
            void change((s) => (s.wheelTarget = id))
          }}
        >
          {#each ['all', 'primary', 'cursor'] as id}<option value={id}>{name(id)}</option>{/each}
          {#each active() as d}<option value={d.id}>{displayName(d)}</option>{/each}
          {#if !['all', 'primary', 'cursor'].includes(ui.cfg.wheelTarget) && !active().some((d) => d.id === ui.cfg.wheelTarget)}<option
              value={ui.cfg.wheelTarget}
            >
              {name(ui.cfg.wheelTarget)}
            </option>{/if}
        </select>
      </div>
    {/if}
    <div class="setting">
      <div>
        <h3>{t('调节步长', 'Step size')}</h3>
        <small>
          {t(
            '用于滚轮和滑杆两端的按钮。按住 Shift 滚动可微调 1%。',
            'Used by the wheel and slider buttons. Hold Shift on a slider to scroll by 1%.',
          )}
        </small>
      </div>
      <select
        aria-label={t('调节步长', 'Step size')}
        value={ui.cfg.step}
        onchange={(e) => {
          const n = +e.currentTarget.value
          void change((s) => (s.step = n))
        }}
      >
        {#each Array.from({ length: 25 }, (_, i) => i + 1) as n}<option value={n}>{n}%</option>{/each}
      </select>
    </div>
    <div class="setting">
      <div>
        <h3>{t('反转滚轮方向', 'Reverse scroll direction')}</h3>
        <small>{t('同时应用于托盘图标和滑杆。', 'Applies to the tray icon and sliders.')}</small>
      </div>
      <Toggle
        label={t('反转滚轮方向', 'Reverse scroll direction')}
        checked={ui.cfg.invertScroll}
        onchange={(v) => change((s) => (s.invertScroll = v))}
      />
    </div>
    <div class="setting">
      <div>
        <h3>{t('显示亮度浮层', 'Brightness overlay')}</h3>
        <small>
          {t(
            '使用快捷键或托盘滚轮时，短暂显示当前亮度。',
            'Show the new level briefly after a shortcut or tray scroll.',
          )}
        </small>
      </div>
      <Toggle
        label={t('显示亮度浮层', 'Brightness overlay')}
        checked={ui.cfg.osd}
        onchange={(v) => change((s) => (s.osd = v))}
      />
    </div>
  </section>
</div>
{#if editor}
  <Modal
    title={index < 0 ? t('添加快捷键', 'Add shortcut') : t('编辑快捷键', 'Edit shortcut')}
    close={() => (editor = null)}
  >
    <form
      class="stack"
      onsubmit={(e) => {
        e.preventDefault()
        void save()
      }}
    >
      <label class="field">
        {t('组合键', 'Key combination')}
        <input
          readonly
          value={pretty(editor.keys).join(' + ')}
          onkeydown={record}
          placeholder={t('点击这里并按下组合键', 'Click here and press a shortcut')}
        />
      </label>
      <label class="field">
        {t('操作', 'Action')}
        <select bind:value={editor.action}>
          {#each Object.entries(actions) as [action, text]}<option
              value={action}
              disabled={['preset', 'cycle'].includes(action) && !ui.cfg.presets.length}
            >
              {text}
            </option>{/each}
        </select>
      </label>
      {#if usesLevel(editor)}
        <div class="row">
          <label class="field grow">
            {t('目标显示器', 'Target display')}
            <select bind:value={editor.target}>
              <option value="all">{name('all')}</option><option value="primary">
                {name('primary')}
              </option><option value="cursor">{name('cursor')}</option>
              {#each active() as d}<option value={d.id}>{displayName(d)}</option>{/each}
              {#if !['all', 'primary', 'cursor'].includes(editor.target) && !active().some((d) => d.id === editor?.target)}<option
                  value={editor.target}
                >
                  {name(editor.target)}
                </option>{/if}
            </select>
          </label>
          <label class="field">
            {t('数值 (%)', 'Value (%)')}<input
              type="number"
              required
              min={editor.action === 'set' ? 0 : 1}
              max="100"
              bind:value={editor.value}
            />
          </label>
        </div>
      {:else if editor.action === 'preset'}
        <label class="field">
          {t('场景', 'Scene')}<select bind:value={editor.preset}>
            {#each ui.cfg.presets as scene}<option value={scene.id}>{sceneName(scene)}</option>{/each}
          </select>
        </label>
      {/if}
      <div class="spread">
        {t('启用快捷键', 'Enable shortcut')}<Toggle
          label={t('启用快捷键', 'Enable shortcut')}
          checked={editor.enabled}
          onchange={(v) => {
            if (editor) editor.enabled = v
          }}
        />
      </div>
      {#if error}<p class="danger" role="alert">{error}</p>{/if}
      <div class="row end">
        <button type="button" class="secondary" onclick={() => (editor = null)}>
          {t('取消', 'Cancel')}
        </button>
        <button class="primary" disabled={saving}><Check />{t('保存', 'Save')}</button>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .binding {
    display: flex;
    align-items: center;
    gap: 17px;
    padding: 18px 0;
    border-bottom: 1px solid var(--line);
  }
  .binding small {
    display: block;
    margin-top: 4px;
  }
  .keys {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }
  .keys kbd {
    min-width: 27px;
    text-align: center;
    font-size: 12px;
  }
  .group {
    margin-top: 34px;
  }
  .notice {
    margin-top: 15px;
    font-size: 12px;
  }
  input[readonly] {
    cursor: pointer;
    height: 46px;
    font-size: 15px;
    font-weight: 650;
  }
  @container (max-width:600px) {
    .binding {
      gap: 10px;
      flex-wrap: wrap;
    }
    .binding .grow {
      flex-basis: 68%;
    }
    .keys {
      margin-left: 44px;
      flex: 1;
    }
  }
</style>
