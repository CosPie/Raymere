<script lang="ts">
  import { change, notify, t } from '../model.svelte'
  import { defaultMonitor } from '../types'
  import type { Migration } from '../migrate'
  import Modal from './Modal.svelte'
  import Toggle from './Toggle.svelte'

  let { plan, close }: { plan: Migration; close: () => void } = $props()
  let includeGeneral = $state(true)
  let omit = $state<string[]>([])
  let busy = $state(false)
  let candidates = $derived(plan.devices.filter((d) => d.selected && !omit.includes(d.id)))
  let g = $derived(plan.general)
  const onOff = (v: boolean) => (v ? t('开', 'On') : t('关', 'Off'))
  let details = $derived(
    [
      g.theme !== undefined &&
        (g.theme === 'light'
          ? t('日光', 'Day')
          : g.theme === 'dark'
            ? t('暮色', 'Night')
            : t('跟随系统', 'System theme')),
      g.wheel !== undefined && t('滚轮 ', 'Wheel ') + onOff(g.wheel),
      g.step !== undefined && t('步长 ', 'Step ') + g.step + '%',
      g.invertScroll !== undefined && t('反转 ', 'Reverse ') + onOff(g.invertScroll),
      g.linked !== undefined && t('同步 ', 'Link ') + onOff(g.linked),
    ]
      .filter(Boolean)
      .join(' · '),
  )
  async function apply() {
    if (busy) return
    busy = true
    const ok = await change((cfg) => {
      if (includeGeneral) Object.assign(cfg, plan.general)
      for (const { id, patch } of candidates)
        cfg.monitors[id] = { ...(cfg.monitors[id] ?? defaultMonitor()), ...patch }
    })
    busy = false
    if (ok) {
      close()
      notify(t('已迁移选中的设置', 'Selected settings imported'))
    }
  }
</script>

<Modal title={t('从 Twinkle Tray 迁移', 'Import from Twinkle Tray')} {close} width={466}>
  <p>
    {t(
      '点击「迁移所选」后生效。保留原文件、快捷键、启动项和自动调节规则。',
      'Changes take effect when you select “Import selected”. Your file, shortcuts, startup and automation stay unchanged.',
    )}
  </p>
  {#if plan.useGeneral}
    <div class="setting">
      <div>
        <h3>{t('外观与调节', 'Appearance & controls')}</h3>
        <small>{details}</small>
      </div>
      <Toggle
        label={t('导入外观与调节', 'Import appearance & controls')}
        checked={includeGeneral}
        onchange={(v) => (includeGeneral = v)}
      />
    </div>
  {/if}
  {#each plan.devices as d}
    {const m = $derived(d.patch)}
    <div class="setting">
      <div>
        <h3>{d.title}</h3>
        <small>
          {[
            m.name && '→ ' + m.name,
            m.order !== undefined && t('顺序 ', 'Order ') + m.order,
            m.hidden !== undefined && (m.hidden ? t('隐藏', 'Hidden') : t('显示', 'Visible')),
          ]
            .filter(Boolean)
            .join(' · ')}
        </small>
        {#if m.curve}<small>
            {t('校准点 ', 'Curve ')}{m.curve.map((v) => v + '%').join(' / ')}
          </small>{/if}
        {#if d.invalid}<small class="warning">
            {t('曲线无法安全转换，已跳过校准。', 'Skipped an incompatible calibration curve.')}
          </small>{/if}
      </div>
      <Toggle
        label={t('导入 ', 'Import ') + d.title}
        disabled={!d.selected}
        checked={d.selected && !omit.includes(d.id)}
        onchange={(v) => (omit = v ? omit.filter((id) => id !== d.id) : [...omit, d.id])}
      />
    </div>
  {:else}
    <p class="notice">
      {t(
        '没有匹配到当前显示器。请连接原来的屏幕后再导入。',
        'No current displays matched. Reconnect your previous displays to import their settings.',
      )}
    </p>
  {/each}
  <div class="row end buttons">
    <button class="secondary" onclick={close}>{t('取消', 'Cancel')}</button>
    <button
      class="primary"
      disabled={busy || (!candidates.length && !(plan.useGeneral && includeGeneral))}
      onclick={apply}
    >
      {t('迁移所选', 'Import selected')}
    </button>
  </div>
</Modal>

<style>
  p {
    text-wrap: balance;
  }
  .buttons {
    margin-top: 20px;
  }
  .setting div {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .setting small {
    display: block;
  }
  .notice {
    margin-top: 14px;
  }
  .warning {
    color: var(--accent-text);
  }
</style>
