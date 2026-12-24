<script>
  import { createConfigState, DOWNLOAD_SOURCES } from './lib/stores.svelte.js';
  import { fetchDevices, fetchIsoInfo, scanDownloads } from './lib/api.js';
  import { generateToml, generateCommand, highlightToml } from './lib/toml.js';
  import Header from './components/Header.svelte';
  import SourcePicker from './components/SourcePicker.svelte';
  import DetectionBanner from './components/DetectionBanner.svelte';
  import TargetPicker from './components/TargetPicker.svelte';
  import WorkflowOptions from './components/WorkflowOptions.svelte';
  import AdvancedOptions from './components/AdvancedOptions.svelte';
  import OutputPanel from './components/OutputPanel.svelte';

  const config = createConfigState();

  $effect(() => {
    fetchDevices().then(d => { config.devices = d; }).catch(() => {});
  });

  async function onSourceChange(path, selectedSource) {
    config.source = { ...config.source, path };
    if (!path) {
      config.isoInfo = null;
      config.workflow = 'auto';
      config.rpiConfig = { ...config.rpiConfig, enabled: false };
      config.options = { ...config.options, scheme: 'gpt' };
      return;
    }

    if (selectedSource && selectedSource.os === 'rpi') {
      config.isoInfo = null;
      config.workflow = 'rpi';
      config.rpiConfig = { ...config.rpiConfig, enabled: true };
      config.options = { ...config.options, scheme: 'mbr' };
      return;
    }

    if (selectedSource && selectedSource.os === 'windows') {
      config.isoInfo = null;
      config.workflow = selectedSource.edition === 'win11' ? 'win11' : 'windows';
      config.options = { ...config.options, scheme: 'gpt', win11_bypass: selectedSource.edition === 'win11', ms2023_bootloaders: true };
      return;
    }

    if (path.startsWith('#') && path.includes('--edition win')) {
      config.isoInfo = null;
      config.workflow = path.includes('win11') ? 'win11' : 'windows';
      config.options = { ...config.options, scheme: 'gpt', win11_bypass: path.includes('win11'), ms2023_bootloaders: true };
      return;
    }

    if (path.startsWith('#') && path.includes('raspberrypi.com')) {
      const src = DOWNLOAD_SOURCES.find(s => s.os === 'rpi' && path.includes(s.url));
      if (src) {
        config.isoInfo = null;
        config.workflow = 'rpi';
        config.rpiConfig = { ...config.rpiConfig, enabled: true };
        config.options = { ...config.options, scheme: 'mbr' };
        return;
      }
    }

    if (config.workflow === 'rpi') {
      config.workflow = 'auto';
      config.rpiConfig = { ...config.rpiConfig, enabled: false };
      config.options = { ...config.options, scheme: 'gpt' };
    }

    const info = await fetchIsoInfo(path);
    config.isoInfo = info;
    if (info) {
      if (info.os_detect?.Windows?.is_win11) {
        config.workflow = 'win11';
        config.options = { ...config.options, win11_bypass: true, ms2023_bootloaders: true };
      } else if (info.os_detect?.Windows) {
        config.workflow = 'windows';
        config.options = { ...config.options, ms2023_bootloaders: true };
      } else if (info.os_detect?.Linux) {
        config.workflow = 'linux';
      } else {
        config.workflow = 'other';
      }
      if (info.boot_type === 'UefiOnly' || info.boot_type === 'BiosAndUefi') {
        config.options = { ...config.options, scheme: 'gpt' };
      }
    }
  }

  async function onScanDownloads() {
    config.source = { ...config.source, scanning: true };
    const files = await scanDownloads('').catch(() => []);
    config.source = { ...config.source, scanning: false, scannedFiles: files };
  }

  let toml = $derived(generateToml(config));
  let command = $derived(generateCommand(config));
  let highlighted = $derived(highlightToml(toml));
</script>

<Header />

<div class="layout">
  <div class="form-col">
    <SourcePicker
      {config}
      {onSourceChange}
      {onScanDownloads}
    />

    {#if config.isoInfo}
      <DetectionBanner info={config.isoInfo} workflow={config.workflow} />
    {/if}

    <TargetPicker {config} />

    <WorkflowOptions {config} />

    <AdvancedOptions {config} />
  </div>

  <div class="output-col">
    <OutputPanel {config} {toml} {command} {highlighted} />
  </div>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--spacing-06);
    margin-top: var(--spacing-06);
  }
  .form-col, .output-col {
    min-width: 0;
  }

  @media (max-width: 56rem) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
