<script>
  import { RPI_WIFI_COUNTRIES, RPI_TIMEZONES, RPI_KEYBOARD_LAYOUTS } from '../lib/stores.svelte.js';

  let { config } = $props();

  function setScheme(scheme) {
    config.options = { ...config.options, scheme };
  }

  function toggle(key) {
    config.options = { ...config.options, [key]: !config.options[key] };
  }

  function updateRpi(key, value) {
    config.rpiConfig = { ...config.rpiConfig, [key]: value };
  }

  function toggleRpi(key) {
    config.rpiConfig = { ...config.rpiConfig, [key]: !config.rpiConfig[key] };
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
        {config.workflow === 'win11' ? 'Windows 11 mode' : config.workflow === 'windows' ? 'Windows mode' : config.workflow === 'linux' ? 'Linux mode' : config.workflow === 'rpi' ? 'Raspberry Pi mode' : 'Custom'}
      </span>
    {/if}
  </div>

  {#if config.workflow !== 'rpi'}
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
  {/if}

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
  {:else if config.workflow === 'rpi'}
    <div class="rpi-config" data-testid="rpi-options">
      <div class="rpi-hint">
        <span class="hint-icon rpi-icon">&#127867;</span>
        Configure first-boot settings — these are written to the SD card and applied on first boot, just like Raspberry Pi Imager.
      </div>

      <!-- Hostname -->
      <div class="rpi-field">
        <label for="rpi-hostname">Hostname</label>
        <input
          id="rpi-hostname"
          type="text"
          value={config.rpiConfig.hostname}
          oninput={(e) => updateRpi('hostname', e.target.value)}
          placeholder="raspberrypi"
          data-testid="rpi-hostname"
        />
      </div>

      <!-- SSH -->
      <label class="toggle-row">
        <span class="toggle-label">
          Enable SSH
          <span class="toggle-hint">Allow remote access via SSH on first boot</span>
        </span>
        <button
          class="toggle"
          class:on={config.rpiConfig.ssh_enabled}
          onclick={() => toggleRpi('ssh_enabled')}
          role="switch"
          aria-checked={config.rpiConfig.ssh_enabled}
          aria-label="Toggle SSH"
          data-testid="rpi-ssh-toggle"
        >
          <span class="toggle-knob"></span>
        </button>
      </label>

      {#if config.rpiConfig.ssh_enabled}
        <div class="rpi-indent">
          <div class="radio-row compact">
            <label class="radio sm" class:active={config.rpiConfig.ssh_auth === 'password'}>
              <input type="radio" name="ssh-auth" value="password"
                checked={config.rpiConfig.ssh_auth === 'password'}
                onchange={() => updateRpi('ssh_auth', 'password')}
                data-testid="rpi-ssh-password" />
              <span class="radio-mark"></span>
              Password
            </label>
            <label class="radio sm" class:active={config.rpiConfig.ssh_auth === 'key'}>
              <input type="radio" name="ssh-auth" value="key"
                checked={config.rpiConfig.ssh_auth === 'key'}
                onchange={() => updateRpi('ssh_auth', 'key')}
                data-testid="rpi-ssh-key" />
              <span class="radio-mark"></span>
              Public key
            </label>
          </div>
          {#if config.rpiConfig.ssh_auth === 'key'}
            <div class="rpi-field">
              <label for="rpi-ssh-key">SSH public key</label>
              <input
                id="rpi-ssh-key"
                type="text"
                value={config.rpiConfig.ssh_key}
                oninput={(e) => updateRpi('ssh_key', e.target.value)}
                placeholder="ssh-ed25519 AAAA… user@host"
                data-testid="rpi-ssh-key-input"
              />
            </div>
          {/if}
        </div>
      {/if}

      <!-- User account -->
      <div class="rpi-field-row">
        <div class="rpi-field">
          <label for="rpi-username">Username</label>
          <input
            id="rpi-username"
            type="text"
            value={config.rpiConfig.username}
            oninput={(e) => updateRpi('username', e.target.value)}
            placeholder="pi"
            data-testid="rpi-username"
          />
        </div>
        <div class="rpi-field">
          <label for="rpi-password">Password</label>
          <input
            id="rpi-password"
            type="password"
            value={config.rpiConfig.password}
            oninput={(e) => updateRpi('password', e.target.value)}
            placeholder="Set a password"
            data-testid="rpi-password"
          />
        </div>
      </div>

      <!-- WiFi -->
      <label class="toggle-row">
        <span class="toggle-label">
          Configure WiFi
          <span class="toggle-hint">Connect to a wireless network on first boot</span>
        </span>
        <button
          class="toggle"
          class:on={config.rpiConfig.wifi_enabled}
          onclick={() => toggleRpi('wifi_enabled')}
          role="switch"
          aria-checked={config.rpiConfig.wifi_enabled}
          aria-label="Toggle WiFi"
          data-testid="rpi-wifi-toggle"
        >
          <span class="toggle-knob"></span>
        </button>
      </label>

      {#if config.rpiConfig.wifi_enabled}
        <div class="rpi-indent">
          <div class="rpi-field">
            <label for="rpi-wifi-ssid">WiFi SSID</label>
            <input
              id="rpi-wifi-ssid"
              type="text"
              value={config.rpiConfig.wifi_ssid}
              oninput={(e) => updateRpi('wifi_ssid', e.target.value)}
              placeholder="Network name"
              data-testid="rpi-wifi-ssid"
            />
          </div>
          <div class="rpi-field">
            <label for="rpi-wifi-password">WiFi password</label>
            <input
              id="rpi-wifi-password"
              type="password"
              value={config.rpiConfig.wifi_password}
              oninput={(e) => updateRpi('wifi_password', e.target.value)}
              placeholder="Network password"
              data-testid="rpi-wifi-password"
            />
          </div>
          <div class="rpi-field">
            <label for="rpi-wifi-country">WiFi country</label>
            <select
              id="rpi-wifi-country"
              value={config.rpiConfig.wifi_country}
              onchange={(e) => updateRpi('wifi_country', e.target.value)}
              data-testid="rpi-wifi-country"
            >
              {#each RPI_WIFI_COUNTRIES as cc}
                <option value={cc}>{cc}</option>
              {/each}
            </select>
          </div>
        </div>
      {/if}

      <!-- Locale settings -->
      <div class="rpi-field-row">
        <div class="rpi-field">
          <label for="rpi-timezone">Timezone</label>
          <select
            id="rpi-timezone"
            value={config.rpiConfig.timezone}
            onchange={(e) => updateRpi('timezone', e.target.value)}
            data-testid="rpi-timezone"
          >
            {#each RPI_TIMEZONES as tz}
              <option value={tz}>{tz}</option>
            {/each}
          </select>
        </div>
        <div class="rpi-field">
          <label for="rpi-keyboard">Keyboard layout</label>
          <select
            id="rpi-keyboard"
            value={config.rpiConfig.keyboard_layout}
            onchange={(e) => updateRpi('keyboard_layout', e.target.value)}
            data-testid="rpi-keyboard"
          >
            {#each RPI_KEYBOARD_LAYOUTS as kb}
              <option value={kb.id}>{kb.label} ({kb.id})</option>
            {/each}
          </select>
        </div>
      </div>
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
  .radio-row.compact { margin-bottom: var(--spacing-03); }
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
  .radio.sm { padding: 0.4rem 0.75rem; font-size: 0.8125rem; }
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
  .rpi-config {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-03);
  }
  .rpi-hint {
    font-size: 0.8125rem;
    color: var(--cds-text-secondary);
    display: flex;
    align-items: flex-start;
    gap: var(--spacing-03);
    padding: var(--spacing-03) 0;
    border-bottom: 1px solid var(--cds-border-subtle);
    margin-bottom: var(--spacing-02);
  }
  .rpi-icon { color: #c51a4a; }
  .rpi-field {
    flex: 1;
  }
  .rpi-field label {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-01);
  }
  .rpi-field input, .rpi-field select {
    height: 2rem;
    font-size: 0.8125rem;
  }
  .rpi-field-row {
    display: flex;
    gap: var(--spacing-03);
  }
  .rpi-indent {
    padding-left: var(--spacing-05);
    display: flex;
    flex-direction: column;
    gap: var(--spacing-03);
  }
</style>
