<script>
  let { config } = $props();

  function setScheme(scheme) {
    config.options = { ...config.options, scheme };
  }

  function toggle(key) {
    config.options = { ...config.options, [key]: !config.options[key] };
  }

  let schemeHint = $derived(() => {
    if (config.options.scheme === 'gpt') {
      return 'GPT is recommended for all modern systems. Required for UEFI boot and drives > 2 TB.';
    }
    return 'MBR for legacy BIOS-only systems. Limited to 2 TB drives and 4 primary partitions.';
  });
</script>

<section class="card" data-testid="workflow-options">
  <div class="card-header">
    <h2>Options</h2>
    {#if config.workflow !== 'auto'}
      <span class="workflow-tag">
        {config.workflow === 'win11' ? 'Windows 11 mode' : config.workflow === 'windows' ? 'Windows mode' : config.workflow === 'linux' ? 'Linux mode' : 'Custom'}
      </span>
    {/if}
  </div>

  <div class="option-group">
    <span class="group-label">Partition scheme</span>
    <div class="radio-row">
      <label class="radio" class:active={config.options.scheme === 'gpt'}>
        <input type="radio" name="scheme" value="gpt"
          checked={config.options.scheme === 'gpt'}
          onchange={() => setScheme('gpt')}
          data-testid="scheme-gpt" />
        <span class="radio-mark"></span>
        GPT
        <span class="radio-hint">UEFI / modern</span>
      </label>
      <label class="radio" class:active={config.options.scheme === 'mbr'}>
        <input type="radio" name="scheme" value="mbr"
          checked={config.options.scheme === 'mbr'}
          onchange={() => setScheme('mbr')}
          data-testid="scheme-mbr" />
        <span class="radio-mark"></span>
        MBR
        <span class="radio-hint">Legacy BIOS</span>
      </label>
    </div>
    <span class="option-hint">{schemeHint()}</span>
  </div>

  {#if config.workflow === 'win11' || config.workflow === 'windows'}
    <div class="toggle-group" data-testid="windows-options">
      {#if config.workflow === 'win11'}
        <label class="toggle-row">
          <span class="toggle-label">
            Win11 bypass
            <span class="toggle-hint">Skip TPM 2.0, Secure Boot, 4 GB RAM, and Microsoft account requirements</span>
          </span>
          <button
            class="toggle"
            class:on={config.options.win11_bypass}
            onclick={() => toggle('win11_bypass')}
            role="switch"
            aria-checked={config.options.win11_bypass}
            aria-label="Toggle Windows 11 bypass"
            data-testid="toggle-bypass"
          >
            <span class="toggle-knob"></span>
          </button>
        </label>
      {/if}

      <label class="toggle-row">
        <span class="toggle-label">
          2023 CA bootloaders
          <span class="toggle-hint">Replace bootloaders with Microsoft 2023 certificate for Secure Boot on newer systems</span>
        </span>
        <button
          class="toggle"
          class:on={config.options.ms2023_bootloaders}
          onclick={() => toggle('ms2023_bootloaders')}
          role="switch"
          aria-checked={config.options.ms2023_bootloaders}
          aria-label="Toggle 2023 CA bootloaders"
          data-testid="toggle-ms2023"
        >
          <span class="toggle-knob"></span>
        </button>
      </label>
    </div>
  {:else if config.workflow === 'linux'}
    <div class="linux-hint" data-testid="linux-hint">
      <span class="hint-icon">&#8505;</span>
      Linux ISOs typically work out of the box with GPT. No special options needed.
    </div>
  {:else if config.workflow === 'auto'}
    <div class="auto-hint" data-testid="auto-hint">
      <span class="hint-icon">&#8505;</span>
      Select a source ISO to auto-detect the OS and show relevant options.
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
  .workflow-tag {
    font-size: 0.6875rem;
    color: var(--cds-text-secondary);
    background: var(--cds-layer-02);
    padding: 0.15rem 0.5rem;
    border-radius: 9999px;
  }
  .option-group { margin-bottom: var(--spacing-04); }
  .group-label {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-02);
  }
  .option-hint {
    display: block;
    font-size: 0.6875rem;
    color: var(--cds-text-helper);
    margin-top: var(--spacing-02);
  }
  .radio-row { display: flex; gap: var(--spacing-03); }
  .radio {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    background: var(--cds-field-01);
    padding: 0.5rem 1rem;
    border-radius: var(--radius-sm);
    font-size: 0.875rem;
    cursor: pointer;
    border: 1px solid transparent;
    transition: border-color 0.1s;
    flex: 1;
  }
  .radio:hover { background: var(--cds-background-hover); }
  .radio.active { border-color: var(--cds-interactive); }
  .radio input { display: none; }
  .radio-mark {
    width: 16px; height: 16px;
    border-radius: 50%;
    border: 2px solid var(--cds-border-strong);
    flex-shrink: 0;
    position: relative;
  }
  .radio.active .radio-mark { border-color: var(--cds-interactive); }
  .radio.active .radio-mark::after {
    content: '';
    position: absolute; top: 3px; left: 3px;
    width: 6px; height: 6px;
    border-radius: 50%;
    background: var(--cds-interactive);
  }
  .radio-hint {
    font-size: 0.6875rem;
    color: var(--cds-text-placeholder);
    margin-left: auto;
  }
  .toggle-group {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-03);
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
    color: var(--cds-text-helper);
    max-width: 20rem;
  }
  .toggle {
    position: relative;
    width: 48px; height: 24px;
    border-radius: 12px;
    background: var(--cds-layer-02);
    padding: 0; flex-shrink: 0;
    transition: background-color 0.15s;
  }
  .toggle.on { background: var(--cds-button-primary); }
  .toggle-knob {
    position: absolute; top: 3px; left: 3px;
    width: 18px; height: 18px;
    border-radius: 50%;
    background: var(--cds-text-primary);
    transition: transform 0.15s;
  }
  .toggle.on .toggle-knob { transform: translateX(24px); }
  .linux-hint, .auto-hint {
    font-size: 0.8125rem;
    color: var(--cds-text-secondary);
    display: flex;
    align-items: flex-start;
    gap: var(--spacing-03);
    padding: var(--spacing-03) 0;
  }
  .hint-icon {
    color: var(--cds-support-info);
    font-size: 1rem;
    flex-shrink: 0;
  }
</style>
