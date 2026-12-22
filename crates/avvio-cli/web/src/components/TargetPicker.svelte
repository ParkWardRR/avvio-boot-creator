<script>
  import { TARGET_PRESETS } from '../lib/stores.svelte.js';

  let { config } = $props();

  function setPath(path) {
    config.target = { ...config.target, path };
  }

  function selectPreset(preset) {
    if (preset.id === 'usb') {
      if (config.devices.length === 1) {
        config.target = { ...config.target, path: config.devices[0].path, preset: 'usb', mode: 'device' };
      } else {
        config.target = { ...config.target, path: '', preset: 'usb', mode: 'device' };
      }
    } else if (preset.id === 'custom') {
      config.target = { ...config.target, preset: 'custom', mode: 'custom' };
    } else {
      let filename = suggestFilename();
      config.target = { ...config.target, path: preset.path + filename, preset: preset.id, mode: 'file' };
    }
  }

  function selectDevice(dev) {
    config.target = { ...config.target, path: dev.path, preset: 'usb', mode: 'device' };
  }

  function suggestFilename() {
    const src = config.source.path;
    if (!src) return 'output.img';
    const name = src.split('/').pop()?.replace(/\.(iso|img|raw)$/i, '') || 'output';
    const fmt = config.advanced.format;
    if (fmt) return name + '.' + fmt;
    return name + '.img';
  }

  let isDeviceMode = $derived(config.target.preset === 'usb');
  let hasDevices = $derived(config.devices.length > 0);
</script>

<section class="card" data-testid="target-picker">
  <div class="card-header">
    <h2>Target</h2>
    <span class="helper">Where to write the bootable image</span>
  </div>

  <div class="preset-grid" data-testid="target-presets">
    {#each TARGET_PRESETS as preset}
      <button
        class="preset-btn"
        class:active={config.target.preset === preset.id}
        class:has-devices={preset.id === 'usb' && hasDevices}
        onclick={() => selectPreset(preset)}
        title={preset.hint}
        data-testid={`preset-${preset.id}`}
      >
        <span class="preset-icon">
          {#if preset.icon === 'usb'}
            <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M8 1v6.5L5.5 6 5 6.5 8 9.5l3-3L10.5 6 8 8.5V1zM3 10v3a1 1 0 001 1h8a1 1 0 001-1v-3h-1v3H4v-3z"/></svg>
          {:else if preset.icon === 'folder'}
            <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M6.4 3L7.7 5H14v8H2V3h4.4M7 2H2a1 1 0 00-1 1v10a1 1 0 001 1h12a1 1 0 001-1V5a1 1 0 00-1-1H8.2L6.9 2z"/></svg>
          {:else}
            <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M14.7 4.3l-3-3a1 1 0 00-.7-.3H5a1 1 0 00-1 1v12a1 1 0 001 1h8a1 1 0 001-1V5a1 1 0 00-.3-.7zM12 13H5V2h5v3h3v8z"/></svg>
          {/if}
        </span>
        <span class="preset-label">
          {preset.label}
          {#if preset.id === 'usb' && hasDevices}
            <span class="device-count">{config.devices.length} found</span>
          {/if}
        </span>
      </button>
    {/each}
  </div>

  {#if isDeviceMode && hasDevices}
    <div class="devices" data-testid="device-list">
      <span class="label-sm">Select a USB device:</span>
      <div class="device-grid">
        {#each config.devices as dev}
          <button
            class="device-btn"
            class:selected={config.target.path === dev.path}
            onclick={() => selectDevice(dev)}
            data-testid="device-btn"
          >
            <div class="device-main">
              <span class="device-name">{dev.vendor?.trim()} {dev.model?.trim()}</span>
              <span class="device-path">{dev.path}</span>
            </div>
            <div class="device-meta">
              <span class="device-size">{(dev.size / (1024 * 1024 * 1024)).toFixed(1)} GB</span>
              {#if dev.removable}
                <span class="device-tag safe">removable</span>
              {/if}
            </div>
          </button>
        {/each}
      </div>
      <span class="field-hint">
        Only removable devices are shown. Need root/sudo to detect all devices.
      </span>
    </div>
  {:else if isDeviceMode && !hasDevices}
    <div class="no-devices" data-testid="no-devices">
      <span class="label-sm">No USB devices detected</span>
      <span class="field-hint">
        Insert a USB drive and refresh, or run <code>avvio devices</code> in your terminal.
        Root/sudo may be needed to detect devices.
      </span>
      <div class="field" style="margin-top: var(--spacing-03);">
        <label for="target-path-manual">Or type the device path manually:</label>
        <input
          id="target-path-manual"
          type="text"
          placeholder="/dev/sdX or /dev/disk2"
          value={config.target.path}
          oninput={(e) => setPath(e.target.value)}
        />
      </div>
    </div>
  {/if}

  {#if config.target.preset && config.target.preset !== 'usb'}
    <div class="field" style="margin-top: var(--spacing-04);" data-testid="target-path-field">
      <label for="target-path">Output path</label>
      <input
        id="target-path"
        type="text"
        placeholder={config.target.mode === 'file' ? '/path/to/output.img' : '/dev/sdX'}
        value={config.target.path}
        oninput={(e) => setPath(e.target.value)}
      />
      {#if config.target.mode === 'file'}
        <span class="field-hint">
          Tip: change the extension to .qcow2, .vhd, or .vmdk to create a VM image, or use Advanced Options below.
        </span>
      {/if}
    </div>
  {/if}

  {#if !config.target.preset}
    <div class="field" style="margin-top: var(--spacing-04);">
      <label for="target-path-init">Device or output file</label>
      <input
        id="target-path-init"
        type="text"
        placeholder="Choose a destination above, or type a path"
        value={config.target.path}
        oninput={(e) => setPath(e.target.value)}
      />
      <span class="field-hint">
        Pick a quick destination above, or type a device path like <code>/dev/sdb</code> or a file path like <code>~/Desktop/win11.qcow2</code>
      </span>
    </div>
  {/if}
</section>

<style>
  .card {
    background: var(--cds-layer-01);
    border-radius: var(--radius-md);
    padding: var(--spacing-05);
  }
  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: var(--spacing-04);
  }
  h2 {
    font-size: 0.875rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--cds-text-secondary);
  }
  .helper {
    font-size: 0.6875rem;
    color: var(--cds-text-placeholder);
  }
  .preset-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(8rem, 1fr));
    gap: var(--spacing-02);
    margin-bottom: var(--spacing-03);
  }
  .preset-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    background: var(--cds-field-01);
    color: var(--cds-text-primary);
    padding: 0.5rem 0.75rem;
    border-radius: var(--radius-sm);
    font-size: 0.8125rem;
    text-align: left;
    border: 1px solid transparent;
    transition: all 0.1s;
  }
  .preset-btn:hover { background: var(--cds-background-hover); }
  .preset-btn.active {
    border-color: var(--cds-interactive);
    background: var(--cds-background-hover);
  }
  .preset-btn.has-devices {
    border-color: var(--cds-support-success);
  }
  .preset-icon {
    color: var(--cds-icon-secondary);
    flex-shrink: 0;
    display: flex;
  }
  .preset-label {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .device-count {
    font-size: 0.625rem;
    color: var(--cds-support-success);
  }
  .devices, .no-devices {
    margin-top: var(--spacing-03);
  }
  .label-sm {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-02);
  }
  .device-grid {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .device-btn {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: var(--cds-field-01);
    color: var(--cds-text-primary);
    padding: 0.6rem 0.75rem;
    text-align: left;
    font-size: 0.8125rem;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    transition: all 0.1s;
  }
  .device-btn:hover { background: var(--cds-background-hover); }
  .device-btn.selected {
    border-color: var(--cds-interactive);
    background: var(--cds-background-hover);
  }
  .device-main {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }
  .device-name { font-weight: 500; }
  .device-path {
    font-family: var(--font-mono);
    font-size: 0.75rem;
    color: var(--cds-text-secondary);
  }
  .device-meta {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    flex-shrink: 0;
  }
  .device-size {
    color: var(--cds-text-secondary);
    font-size: 0.75rem;
  }
  .device-tag {
    font-size: 0.5625rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 0.1rem 0.4rem;
    border-radius: 3px;
  }
  .device-tag.safe {
    background: var(--cds-tag-green);
    color: #defbe6;
  }
  .field label {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-02);
  }
  .field-hint {
    display: block;
    font-size: 0.6875rem;
    color: var(--cds-text-helper);
    margin-top: var(--spacing-02);
  }
  .field-hint code {
    font-family: var(--font-mono);
    font-size: 0.65rem;
    background: var(--cds-field-01);
    padding: 0.1rem 0.3rem;
    border-radius: 2px;
  }
</style>
