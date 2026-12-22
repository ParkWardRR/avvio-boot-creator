<script>
  let { config } = $props();

  function toggleAdvanced() {
    config.advanced = { ...config.advanced, showAdvanced: !config.advanced.showAdvanced };
  }

  function setFormat(format) {
    config.advanced = { ...config.advanced, format: format || null };
  }

  function setSize(size) {
    config.advanced = { ...config.advanced, size_gb: size ? parseInt(size) : null };
  }

  function toggleForce() {
    config.options = { ...config.options, force: !config.options.force };
  }
</script>

<button class="adv-toggle" onclick={toggleAdvanced}>
  <span class="chevron" class:open={config.advanced.showAdvanced}>
    <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
      <path d="M6 4l4 4-4 4" />
    </svg>
  </span>
  Advanced options
</button>

{#if config.advanced.showAdvanced}
  <section class="card">
    <div class="field-row">
      <div class="field">
        <label for="format">Image format</label>
        <select id="format" value={config.advanced.format || ''}
          onchange={(e) => setFormat(e.target.value)}>
          <option value="">None (direct write)</option>
          <option value="raw">raw / .img</option>
          <option value="vhd">VHD (Hyper-V Gen1)</option>
          <option value="vmdk">VMDK (VMware)</option>
          <option value="qcow2">QCOW2 (QEMU/Proxmox)</option>
          <option value="vhdx">VHDX (Hyper-V Gen2)</option>
        </select>
      </div>

      <div class="field">
        <label for="size-gb">Image size (GB)</label>
        <input
          id="size-gb"
          type="number"
          min="1"
          max="2048"
          placeholder="16"
          value={config.advanced.size_gb || ''}
          oninput={(e) => setSize(e.target.value)}
        />
      </div>
    </div>

    <label class="toggle-row">
      <span class="toggle-label">
        Force mode
        <span class="toggle-hint">Bypass safety checks (dangerous)</span>
      </span>
      <button
        class="toggle"
        class:on={config.options.force}
        onclick={toggleForce}
        role="switch"
        aria-checked={config.options.force}
      >
        <span class="toggle-knob"></span>
      </button>
    </label>
  </section>
{/if}

<style>
  .adv-toggle {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    background: none;
    color: var(--cds-text-secondary);
    padding: var(--spacing-02) 0;
    font-size: 0.8125rem;
  }
  .adv-toggle:hover {
    color: var(--cds-text-primary);
  }
  .chevron {
    display: flex;
    transition: transform 0.15s;
  }
  .chevron.open {
    transform: rotate(90deg);
  }
  .card {
    background: var(--cds-layer-01);
    border-radius: var(--radius-md);
    padding: var(--spacing-05);
  }
  .field-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--spacing-04);
    margin-bottom: var(--spacing-04);
  }
  .field label {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-02);
  }
  .toggle-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.5rem 0;
    cursor: pointer;
  }
  .toggle-label {
    display: flex;
    flex-direction: column;
    font-size: 0.875rem;
  }
  .toggle-hint {
    font-size: 0.6875rem;
    color: var(--cds-support-error);
  }
  .toggle {
    position: relative;
    width: 48px;
    height: 24px;
    border-radius: 12px;
    background: var(--cds-layer-02);
    padding: 0;
    flex-shrink: 0;
    transition: background-color 0.15s;
  }
  .toggle.on {
    background: var(--cds-button-danger);
  }
  .toggle-knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--cds-text-primary);
    transition: transform 0.15s;
  }
  .toggle.on .toggle-knob {
    transform: translateX(24px);
  }
</style>
