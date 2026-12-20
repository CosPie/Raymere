<script lang="ts">
  import { version } from '../../package.json'
  import Language from '../ui/Language.svelte'
  import Sun from '@lucide/svelte/icons/sun'
  import MoonStar from '@lucide/svelte/icons/moon-star'
  import Laptop from '@lucide/svelte/icons/laptop'
  import Download from '@lucide/svelte/icons/download'
  import Upload from '@lucide/svelte/icons/upload'
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw'
  import LogOut from '@lucide/svelte/icons/log-out'
  import Check from '@lucide/svelte/icons/check'
  import {
    appName,
    ui,
    t,
    isLanguage,
    change,
    run,
    ask,
    notify,
    fail,
    native,
    copy,
  } from '../model.svelte'
  import { defaults, type Theme, type Settings } from '../types'
  import { invoke } from '@tauri-apps/api/core'
  import Toggle from '../ui/Toggle.svelte'
  import ImportPreview from '../ui/ImportPreview.svelte'
  import { legacy, type Migration } from '../migrate'
  let plan = $state<Migration | null>(null)
  const themes = $derived([
    { id: 'system', icon: Laptop, label: t('跟随系统', 'System') },
    { id: 'light', icon: Sun, label: t('日光', 'Day') },
    { id: 'dark', icon: MoonStar, label: t('暮色', 'Night') },
  ] as const)
  async function startAtLogin(enabled: boolean) {
    if (await run('autostart', { enabled })) ui.autostart = enabled
  }
  async function backup() {
    if (native) {
      try {
        if (await invoke<boolean>('export_config')) notify(t('配置已导出', 'Preferences exported'))
      } catch (e) {
        fail(e)
      }
    } else {
      const blob = new Blob([JSON.stringify(ui.cfg, null, 2)], { type: 'application/json' })
      const a = document.createElement('a')
      a.href = URL.createObjectURL(blob)
      a.download = appName() + '.json'
      a.click()
      setTimeout(() => URL.revokeObjectURL(a.href), 2000)
    }
  }
  function restore(doc: unknown) {
    const proposal = legacy(doc, ui.snapshot.devices)
    if (proposal) {
      plan = proposal
      return
    }
    const settings = doc as Settings
    if (
      settings?.schema !== 1 ||
      !Array.isArray(settings.presets) ||
      !settings.schedule ||
      !isLanguage(settings.language) ||
      !settings.monitors
    )
      return fail('settings.general')
    ask(
      t('载入配置？', 'Import preferences?'),
      t(
        '将替换当前显示器配置、场景、自动调节与快捷键。登录启动选项保持不变。',
        'This replaces displays, scenes, automation and shortcuts. Login startup stays unchanged.',
      ),
      t('导入', 'Import'),
      async () => {
        if (await change((s) => Object.assign(s, settings)))
          notify(t('已导入配置', 'Preferences imported'))
      },
    )
  }
  let file!: HTMLInputElement
  async function loadBackup() {
    if (!native) {
      file.click()
      return
    }
    try {
      const cfg = await invoke<unknown>('import_config')
      if (cfg) restore(cfg)
    } catch (e) {
      fail(e)
    }
  }
  async function loadFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement
    const data = input.files?.[0]
    if (!data) return
    try {
      if (data.size > 1024 * 1024) throw new Error('settings.general')
      restore(JSON.parse(await data.text()))
    } catch (e) {
      fail(e instanceof SyntaxError ? 'settings.general' : e)
    }
    input.value = ''
  }
  function reset() {
    ask(
      t('恢复默认设置？', 'Reset preferences?'),
      t(
        '将移除自定义场景、校准和自动调节规则，保留登录启动选项。',
        'Custom scenes, calibration and automation rules will be removed. Login startup stays unchanged.',
      ),
      t('恢复默认', 'Reset'),
      async () => {
        if (await change((s) => Object.assign(s, defaults())))
          notify(t('已恢复默认设置', 'Preferences reset'))
      },
    )
  }
</script>

<div class="padded">
  <header class="page-head"><h1>{t('设置', 'Settings')}</h1></header>
  <section class="group">
    <div class="setting">
      <h3>
        {t('界面语言', 'Language')}{#if ui.cfg.language !== 'en'}<span class="hint" lang="en">
            · Language
          </span>{/if}
      </h3>
      <Language />
    </div>
  </section>
  <section class="group">
    <h2>{t('外观', 'Appearance')}</h2>
    <div class="look">
      {#each themes as item}
        <button
          class={['theme', { active: ui.cfg.theme === item.id }]}
          aria-pressed={ui.cfg.theme === item.id}
          onclick={() => change((s) => (s.theme = item.id))}
        >
          <div class={'sample ' + item.id}></div>
          <div class="row">
            <item.icon />{item.label}{#if ui.cfg.theme === item.id}<Check class="chosen" />{/if}
          </div>
        </button>
      {/each}
    </div>
    <div class="setting">
      <div>
        <h3>{t('动态山水头图', 'Animated landscape')}</h3>
        <small>
          {t(
            '在亮度首页显示流光与水波。需要硬件加速，窗口失焦时暂停。',
            'Light and ripples on the brightness page. Requires GPU acceleration. Pauses when inactive.',
          )}
        </small>
      </div>
      <Toggle
        label={t('动态山水头图', 'Animated landscape')}
        disabled={!!ui.cfg.ecoMode}
        checked={!ui.cfg.ecoMode && ui.cfg.animatedHeader !== false}
        onchange={(v) => change((s) => (s.animatedHeader = v))}
      />
    </div>
  </section>
  <section class="group">
    <h2>{t('启动与性能', 'Startup & performance')}</h2>
    <div class="setting">
      <div>
        <h3>{t('节省内存模式', 'Memory saver')}</h3>
        <small>
          {t(
            '重启应用后使用软件绘制，首页显示静态山水。原生快调不受影响。',
            'Restart the app to use software rendering and a static landscape. Native quick controls stay unchanged.',
          )}
        </small>
      </div>
      <Toggle
        label={t('节省内存模式', 'Memory saver')}
        checked={!!ui.cfg.ecoMode}
        onchange={(v) => change((c) => (c.ecoMode = v))}
      />
    </div>
    <div class="setting">
      <div>
        <h3>{t('登录时启动', 'Launch at login')}</h3>
        <small>{t('静默启动到系统托盘。', 'Start quietly in the system tray.')}</small>
      </div>
      <Toggle
        label={t('登录时启动', 'Launch at login')}
        disabled={ui.demo}
        checked={ui.autostart}
        onchange={startAtLogin}
      />
    </div>
    <div class="setting">
      <div>
        <h3>{t('恢复上次亮度', 'Restore last brightness')}</h3>
        <small>
          {t('在启动、唤醒和重连时应用已记住的亮度。', 'Remember levels on launch, wake and reconnect.')}
        </small>
      </div>
      <Toggle
        label={t('恢复上次亮度', 'Restore last brightness')}
        checked={ui.cfg.restore}
        onchange={(v) => change((s) => (s.restore = v))}
      />
    </div>
    <div class="setting">
      <div>
        <h3>{t('轻量快速面板', 'Lightweight quick panel')}</h3>
        <small>
          {t(
            '用 Windows 原生绘制降低内存占用。使用屏幕阅读器时可关闭此项，切换到 WebView2。',
            'Use native Windows drawing to save memory. Turn off for the WebView2 panel with screen reader support.',
          )}
        </small>
      </div>
      <Toggle
        label={t('轻量快速面板', 'Lightweight quick panel')}
        checked={ui.cfg.nativePanel}
        onchange={(v) => change((s) => (s.nativePanel = v))}
      />
    </div>
    <div class="setting">
      <div>
        <h3>{t('快速面板保留时间', 'Keep quick panel ready')}</h3>
        <small>
          {t(
            '收起后保留片刻，再释放渲染资源。热键和自动调节一直可用。',
            'Release rendering resources after this delay. Shortcuts and automation stay active.',
          )}
        </small>
      </div>
      <select
        aria-label={t('快速面板保留时间', 'Keep quick panel ready')}
        value={ui.cfg.keepWarm}
        onchange={(e) => {
          const v = +e.currentTarget.value
          void change((c) => (c.keepWarm = v))
        }}
      >
        {#each [0, 15, 30, 60, 300, -1] as v}
          <option value={v}>
            {v === 0
              ? t('立即释放', 'Release now')
              : v < 0
                ? t('始终保留', 'Always')
                : v < 60
                  ? v + t(' 秒', ' seconds')
                  : v / 60 + (v === 60 ? t(' 分钟', ' minute') : t(' 分钟', ' minutes'))}
          </option>
        {/each}
      </select>
    </div>
  </section>
  <section class="group">
    <h2>{t('本地数据', 'Local data')}</h2>
    <div class="setting">
      <div>
        <h3>{t('备份与迁移', 'Backup & restore')}</h3>
        <small>
          {t(
            '导入映昼备份或 Twinkle Tray 的 settings.json。',
            'Import a Raymere backup or Twinkle Tray settings.json.',
          )}
        </small>
      </div>
      <input type="file" accept=".json" hidden bind:this={file} onchange={loadFile} />
      <div class="row">
        <button class="secondary" onclick={loadBackup}><Upload />{t('导入', 'Import')}</button>
        <button class="secondary" onclick={backup}><Download />{t('导出', 'Export')}</button>
      </div>
    </div>
    <div class="setting">
      <div><h3>{t('恢复默认设置', 'Reset preferences')}</h3></div>
      <button class="subtle danger" onclick={reset}><RotateCcw />{t('重置', 'Reset')}</button>
    </div>
    <details>
      <summary>{t('命令行用法', 'Command line')}</summary>
      <div class="notice stack">
        <code>.\Raymere.exe --List --json</code>
        <code>.\Raymere.exe --All --Offset=-5 --Overlay</code>
        <code>.\Raymere.exe --MonitorNum=1 --Set=65</code>
        <code>.\Raymere.exe --Preset=read --Panel</code>
      </div>
    </details>
  </section>
  <footer class="spread">
    <div class="row">
      <img src="/mark.svg" alt="" width="36" height="36" />
      <div>
        <h3>{appName()} · {version}</h3>
        <small>{t('本地运行 · Windows', 'Local processing · Windows')}</small>
      </div>
    </div>
    <button
      class="subtle danger"
      onclick={() =>
        ask(
          t('退出映昼？', 'Quit Raymere?'),
          t('退出后快捷键和自动调节将停止。', 'Shortcuts and automation will stop.'),
          t('退出', 'Quit'),
          () => void run('quit'),
        )}
    >
      <LogOut />{t('退出映昼', 'Quit Raymere')}
    </button>
  </footer>
</div>

{#if plan}
  <ImportPreview {plan} close={() => (plan = null)} />
{/if}

<style>
  .hint {
    margin-inline-start: 0.3em;
    color: var(--muted);
    font-weight: 500;
  }
  .setting > .row {
    flex-shrink: 0;
    flex-wrap: wrap;
    max-width: 100%;
  }
  .group:first-of-type .setting {
    padding-block: 0 16px;
    border-bottom: 1px solid var(--line);
  }
  .look {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px;
    margin: 16px 0 7px;
  }
  .theme {
    border-radius: 12px;
    border: 1px solid var(--line-strong);
    display: block;
    overflow: hidden;
    text-align: left;
    background: var(--paper);
  }
  .theme.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--halo);
  }
  .theme .row {
    font-size: 13px;
    font-weight: 650;
    gap: 8px;
    padding: 10px 13px;
  }
  .theme .row :global(svg) {
    width: 16px;
    height: 16px;
  }
  .theme :global(.chosen) {
    margin-left: auto;
    color: var(--accent-text);
  }
  .sample {
    height: clamp(58px, 9.8cqw, 100px);
    position: relative;
    background: url('/art/day-small.webp') center/cover;
  }
  .sample.dark,
  .sample.system::after {
    background: url('/art/night-small.webp') center/cover;
  }
  .sample.system::after {
    content: '';
    position: absolute;
    inset: 0;
    clip-path: polygon(0 0, 55% 0, 40% 100%, 0% 100%);
  }
  summary {
    padding: 13px 0;
    cursor: pointer;
    font-weight: 630;
  }
  .notice {
    gap: 6px;
  }
  footer {
    padding-top: 24px;
    border-top: 1px solid var(--line);
  }
  @container (max-width:550px) {
    .look {
      gap: 7px;
    }
    .theme .row {
      padding-inline: 7px;
      font-size: 12px;
      gap: 4px;
    }
    .theme .row :global(svg:not(.chosen)) {
      display: none;
    }
    .setting {
      flex-wrap: wrap;
    }
  }
</style>
