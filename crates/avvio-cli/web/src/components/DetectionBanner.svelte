<script>
  let { info, workflow } = $props();

  let osLabel = $derived(() => {
    if (!info) return '';
    const os = info.os_detect;
    if (os?.Windows) {
      let s = 'Windows';
      if (os.Windows.version) s += ' ' + os.Windows.version;
      if (os.Windows.is_win11) s += ' (Win11)';
      return s;
    }
    if (os?.Linux) {
      let s = 'Linux';
      if (os.Linux.distro) s += ' — ' + os.Linux.distro;
      return s;
    }
    return 'Unknown OS';
  });

  let bootLabel = $derived(() => {
    if (!info) return '';
    const map = { None: 'No boot', BiosOnly: 'BIOS', UefiOnly: 'UEFI', BiosAndUefi: 'BIOS + UEFI' };
    return map[info.boot_type] || info.boot_type;
  });

  let sizeLabel = $derived(() => {
    if (!info) return '';
    const mb = info.volume_size / (1024 * 1024);
    if (mb > 1024) return (mb / 1024).toFixed(1) + ' GB';
    return mb.toFixed(0) + ' MB';
  });

  let workflowLabel = $derived(() => {
    return { win11: 'Windows 11', windows: 'Windows', linux: 'Linux', rpi: 'Raspberry Pi', other: 'Custom', auto: 'Auto-detect' }[workflow] || workflow;
  });

  let recommendations = $derived(() => {
    const recs = [];
    if (!info) return recs;
    const uefi = info.boot_type === 'UefiOnly' || info.boot_type === 'BiosAndUefi';
    if (uefi) recs.push({ text: 'GPT recommended for UEFI boot', type: 'info' });
    else recs.push({ text: 'MBR may be needed for legacy BIOS-only ISOs', type: 'warn' });

    if (workflow === 'win11') {
      recs.push({ text: 'Win11 bypass and 2023 CA bootloaders auto-enabled', type: 'success' });
    } else if (workflow === 'windows') {
      recs.push({ text: '2023 CA bootloaders auto-enabled for Secure Boot', type: 'success' });
    }

    const gb = info.volume_size / (1024 * 1024 * 1024);
    if (gb > 4) {
      recs.push({ text: 'Large ISO — WIM split will be used for FAT32 compatibility', type: 'info' });
    }

    const minUsb = Math.ceil(gb * 1.1);
    if (minUsb > 1) {
      recs.push({ text: `Minimum USB size: ~${minUsb} GB`, type: 'info' });
    }

    return recs;
  });
</script>

<div class="banner" class:win={workflow === 'win11' || workflow === 'windows'} class:linux={workflow === 'linux'} data-testid="detection-banner">
  <div class="banner-top">
    <div class="badge">{workflowLabel()}</div>
    <div class="details">
      <span class="detail">
        <span class="detail-label">OS</span>
        {osLabel()}
      </span>
      <span class="sep"></span>
      <span class="detail">
        <span class="detail-label">Boot</span>
        {bootLabel()}
      </span>
      <span class="sep"></span>
      <span class="detail">
        <span class="detail-label">Size</span>
        {sizeLabel()}
      </span>
      <span class="sep"></span>
      <span class="detail">
        <span class="detail-label">Volume</span>
        {info?.volume_id || '—'}
      </span>
    </div>
  </div>

  {#if recommendations().length > 0}
    <div class="recs">
      {#each recommendations() as rec}
        <span class="rec" class:info={rec.type === 'info'} class:success={rec.type === 'success'} class:warn={rec.type === 'warn'}>
          {#if rec.type === 'success'}&#10003;{:else if rec.type === 'warn'}&#9888;{:else}&#8505;{/if}
          {rec.text}
        </span>
      {/each}
    </div>
  {/if}
</div>

<style>
  .banner {
    background: var(--cds-layer-01);
    border-left: 3px solid var(--cds-support-info);
    border-radius: var(--radius-sm);
    padding: var(--spacing-04) var(--spacing-05);
  }
  .banner.win { border-left-color: #4589ff; }
  .banner.linux { border-left-color: #42be65; }
  .banner-top {
    display: flex;
    align-items: center;
    gap: var(--spacing-04);
  }
  .badge {
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    background: var(--cds-layer-02);
    padding: 0.25rem 0.65rem;
    border-radius: 9999px;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .details {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--spacing-03);
    font-size: 0.8125rem;
  }
  .detail-label {
    color: var(--cds-text-helper);
    font-size: 0.6875rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin-right: 0.25rem;
  }
  .sep {
    width: 1px;
    height: 1rem;
    background: var(--cds-border-subtle);
  }
  .recs {
    margin-top: var(--spacing-03);
    display: flex;
    flex-wrap: wrap;
    gap: var(--spacing-02);
  }
  .rec {
    font-size: 0.6875rem;
    padding: 0.2rem 0.5rem;
    border-radius: 9999px;
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
  }
  .rec.info {
    background: rgba(69, 137, 255, 0.15);
    color: #78a9ff;
  }
  .rec.success {
    background: rgba(66, 190, 101, 0.15);
    color: #42be65;
  }
  .rec.warn {
    background: rgba(241, 194, 27, 0.15);
    color: #f1c21b;
  }
</style>
