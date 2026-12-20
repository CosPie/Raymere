<script lang="ts">
  import Globe from '@lucide/svelte/icons/globe'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import languages from '../i18n/languages.json'
  import { t, ui, selectLanguage, isLanguage } from '../model.svelte'

  let { compact = false }: { compact?: boolean } = $props()
  const label = $derived(t('界面语言', 'Language'))
  const current = $derived(languages[ui.cfg.language])
</script>

<div class={['picker', { compact }]} title={label + ' · ' + current}>
  {#if compact}
    <Globe /><span>{current}</span><ChevronDown class="arrow" />
  {/if}
  <select
    aria-label={compact ? 'Language · ' + current : label}
    value={ui.cfg.language}
    onchange={(e) => {
      const lang = e.currentTarget.value
      if (isLanguage(lang)) void selectLanguage(lang)
    }}
  >
    {#each Object.entries(languages) as [code, name]}
      <option value={code} lang={code === 'zh' ? 'zh-CN' : code}>{name}</option>
    {/each}
  </select>
</div>

<style>
  .compact {
    flex: none;
    display: flex;
    align-items: center;
    position: relative;
    color: var(--body);
    height: 43px;
    font-weight: 580;
    font-size: 14px;
    padding: 0 15px;
    gap: 13px;
    border-radius: 10px;
  }
  .compact :global(svg) {
    width: 18px;
    height: 18px;
    stroke-width: 1.8;
  }
  .compact :global(.arrow) {
    margin-left: auto;
    width: 14px;
    color: var(--muted);
  }
  .compact:hover,
  .compact:focus-within {
    background: var(--hover);
    color: var(--ink);
  }
  .compact:focus-within {
    outline: 2px solid var(--accent-text);
    outline-offset: -2px;
  }
  .compact select {
    position: absolute;
    inset: 0;
    opacity: 0;
    width: 100%;
    height: 100%;
    cursor: pointer;
    min-width: 0;
  }
  @media (max-width: 900px) {
    .compact {
      padding: 0 12px;
      gap: 10px;
      font-size: 13px;
    }
  }
  @media (max-width: 780px) {
    .compact {
      padding: 0;
      justify-content: center;
    }
    .compact span,
    .compact :global(.arrow) {
      display: none;
    }
  }
  @media (max-height: 600px) {
    .compact {
      height: 38px;
    }
  }
  @media (max-width: 550px) {
    .compact {
      flex: auto;
      height: 42px;
    }
  }
</style>
