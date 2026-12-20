<script lang="ts">
  import MonitorOff from '@lucide/svelte/icons/monitor-off'
  import LoaderCircle from '@lucide/svelte/icons/loader-circle'
  import EyeOff from '@lucide/svelte/icons/eye-off'
  import { ui, retry, go, t } from '../model.svelte'
</script>

<div class="empty">
  {#if ui.snapshot.scanning}
    <LoaderCircle class="spinning" />
    <h3>{t('正在识别显示器…', 'Detecting displays…')}</h3>
  {:else if ui.snapshot.devices.length}
    <EyeOff />
    <h3>{t('所有显示器均已隐藏', 'All displays are hidden')}</h3>
    <button class="secondary" onclick={() => go('displays')}>
      {t('管理显示器', 'Manage displays')}
    </button>
  {:else}
    <MonitorOff />
    <h3>{t('未找到显示器', 'No displays found')}</h3>
    <p>
      {t(
        '请检查连接线和扩展坞，确认显示器已唤醒并开启 DDC/CI。',
        'Check the connection or dock, wake the display and enable DDC/CI.',
      )}
    </p>
    <button class="secondary" onclick={retry}>{t('重新检测', 'Scan again')}</button>
  {/if}
</div>
