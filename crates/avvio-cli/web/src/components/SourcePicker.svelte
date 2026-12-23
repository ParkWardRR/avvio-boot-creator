<script>
  import { DOWNLOAD_SOURCES } from '../lib/stores.svelte.js';
  import SourceBrowser from './SourceBrowser.svelte';

  let { config, onSourceChange, onScanDownloads } = $props();
  let showSources = $state(false);
  let showBrowser = $state(false);

  let commonSources = $derived(DOWNLOAD_SOURCES.filter(s => s.common));

  function selectSource(src) {
    showSources = false;
    showBrowser = false;
    if (src.edition) {
      onSourceChange(`# Download with: avvio download --edition ${src.edition} --lang ${src.lang} --arch ${src.arch}`);
    } else if (src.os === 'rpi') {
      onSourceChange(`# RPi OS: ${src.label} — download from: ${src.url}`, src);
    } else {
      onSourceChange(`# Download from: ${src.url}`);
    }
  }

  function selectScanned(path) {
    onSourceChange(path);
  }

  let pathHint = $derived(() => {
    const p = config.source.path;
    if (!p) return '';
    if (p.startsWith('#')) return 'info';
    if (p.endsWith('.iso')) return 'iso';
    if (p.endsWith('.img') || p.endsWith('.raw') || p.endsWith('.img.xz')) return 'img';
    return '';
  });

  let sourceStatus = $derived(() => {
    if (!config.source.path) return 'empty';
    if (config.source.path.startsWith('#')) return 'hint';
    if (config.isoInfo) return 'detected';
    return 'pending';
  });
</script>

<section class="card" data-testid="source-picker">
  <div class="card-header">
    <h2>Source</h2>
    <span class="helper">Supports .iso, .img, .raw, .img.xz files</span>
  </div>

  <div class="field">
    <label for="iso-path">ISO / image path</label>
    <div class="input-wrap" class:has-status={sourceStatus() !== 'empty'}>
      <input
        id="iso-path"
        type="text"
        placeholder="Paste or type a path — or scan your Downloads folder"
        value={config.source.path}
        oninput={(e) => onSourceChange(e.target.value)}
      />
      {#if sourceStatus() === 'detected'}
        <span class="input-badge ok" title="ISO detected">&#10003;</span>
      {:else if sourceStatus() === 'pending'}
        <span class="input-badge pending" title="Checking…">…</span>
      {/if}
    </div>
    {#if config.source.path && !config.source.path.startsWith('#') && !config.isoInfo}
      <span class="field-hint warn">Could not parse this ISO — check the path is correct</span>
    {:else if !config.source.path}
      <span class="field-hint">Drag an ISO into your terminal to get its path, or use the buttons below</span>
    {/if}
  </div>

  <div class="actions">
    <button class="btn-secondary" data-testid="scan-btn" onclick={onScanDownloads} disabled={config.source.scanning}>
      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M8 1a7 7 0 100 14A7 7 0 008 1zm0 1a6 6 0 110 12A6 6 0 018 2zm-.5 3v3.5H4v1h4.5V5z"/></svg>
      {#if config.source.scanning}
        Scanning…
      {:else}
        Scan ~/Downloads
      {/if}
    </button>
    <button class="btn-secondary" data-testid="sources-btn" onclick={() => showSources = !showSources}>
      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M8 1L2 4v5c0 3.3 2.6 5.5 6 7 3.4-1.5 6-3.7 6-7V4L8 1zm0 1.2l5 2.5v4.8c0 2.6-2.1 4.4-5 5.8-2.9-1.4-5-3.2-5-5.8V4.7l5-2.5z"/></svg>
      {showSources ? 'Hide sources' : 'Download sources'}
    </button>
    <button class="btn-browse" data-testid="browse-btn" onclick={() => showBrowser = true}>
      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M6.5 1A5.5 5.5 0 0112 6.5c0 1.3-.5 2.5-1.2 3.4l4.4 4.3-.7.7-4.4-4.3A5.5 5.5 0 116.5 1zm0 1a4.5 4.5 0 100 9 4.5 4.5 0 000-9z"/></svg>
      Browse all ({DOWNLOAD_SOURCES.length})
    </button>
  </div>

  {#if config.source.scannedFiles.length > 0}
    <div class="scanned" data-testid="scanned-files">
      <span class="label-sm">Found {config.source.scannedFiles.length} image{config.source.scannedFiles.length !== 1 ? 's' : ''} in ~/Downloads:</span>
      <ul>
        {#each config.source.scannedFiles as f}
          <li>
            <button class="file-btn" onclick={() => selectScanned(f.path)} data-testid="scanned-file">
              <span class="file-name">{f.name}</span>
              <span class="file-size">{f.size}</span>
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {:else if config.source.scannedFiles.length === 0 && !config.source.scanning && config.source.path === '' }
    <!-- Show nothing until they scan -->
  {/if}

  {#if showSources}
    <div class="sources" data-testid="download-sources">
      <span class="label-sm">Popular sources — click to populate the download command:</span>
      <div class="source-grid">
        {#each commonSources as src}
          <button class="source-chip" onclick={() => selectSource(src)}
            class:windows={src.os === 'windows'} class:linux={src.os === 'linux'} class:rpi={src.os === 'rpi'}
            title={src.hint}
            data-testid={`source-${src.id}`}
          >
            <span class="source-os-badge">
              {src.os === 'windows' ? 'Win' : src.os === 'rpi' ? 'RPi' : 'Linux'}
            </span>
            <span class="source-label">
              {src.label}
              {#if src.edition}
                <span class="source-auto">auto-download</span>
              {/if}
            </span>
          </button>
        {/each}
      </div>
      <button class="browse-link" onclick={() => { showSources = false; showBrowser = true; }} data-testid="browse-more-link">
        Browse all {DOWNLOAD_SOURCES.length} sources including {DOWNLOAD_SOURCES.filter(s => s.os === 'rpi').length} RPi OS variants →
      </button>
    </div>
  {/if}
</section>

{#if showBrowser}
  <SourceBrowser onSelect={selectSource} onClose={() => showBrowser = false} />
{/if}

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
  .field {
    margin-bottom: var(--spacing-04);
  }
  .field label {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-02);
  }
  .input-wrap {
    position: relative;
  }
  .input-wrap input {
    padding-right: 2.5rem;
  }
  .input-badge {
    position: absolute;
    right: 0.75rem;
    top: 50%;
    transform: translateY(-50%);
    font-size: 0.875rem;
    font-weight: 600;
  }
  .input-badge.ok { color: var(--cds-support-success); }
  .input-badge.pending { color: var(--cds-text-placeholder); }
  .field-hint {
    display: block;
    font-size: 0.6875rem;
    color: var(--cds-text-helper);
    margin-top: var(--spacing-02);
  }
  .field-hint.warn {
    color: var(--cds-support-warning);
  }
  .actions {
    display: flex;
    gap: var(--spacing-03);
    flex-wrap: wrap;
  }
  .btn-secondary, .btn-browse {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    background: var(--cds-layer-02);
    color: var(--cds-text-primary);
    padding: 0.5rem 1rem;
    border-radius: var(--radius-sm);
    font-size: 0.8125rem;
  }
  .btn-secondary:hover, .btn-browse:hover { background: var(--cds-layer-hover); }
  .btn-secondary:disabled { opacity: 0.5; cursor: not-allowed; }
  .btn-browse {
    background: var(--cds-button-primary);
    color: var(--cds-text-on-color);
  }
  .btn-browse:hover { background: var(--cds-button-primary-hover); }
  .scanned, .sources { margin-top: var(--spacing-04); }
  .label-sm {
    display: block;
    font-size: 0.75rem;
    color: var(--cds-text-helper);
    margin-bottom: var(--spacing-02);
  }
  .scanned ul {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .file-btn {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: var(--cds-field-01);
    color: var(--cds-text-primary);
    padding: 0.5rem 0.75rem;
    text-align: left;
    font-size: 0.8125rem;
    border-radius: var(--radius-sm);
  }
  .file-btn:hover { background: var(--cds-background-hover); }
  .file-name { font-family: var(--font-mono); font-size: 0.8125rem; }
  .file-size {
    color: var(--cds-text-secondary);
    font-size: 0.75rem;
    flex-shrink: 0;
    margin-left: var(--spacing-04);
  }
  .source-grid {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .source-chip {
    display: flex;
    align-items: center;
    gap: var(--spacing-03);
    background: var(--cds-field-01);
    color: var(--cds-text-primary);
    padding: 0.5rem 0.75rem;
    border-radius: var(--radius-sm);
    font-size: 0.8125rem;
    text-align: left;
    border-left: 3px solid transparent;
  }
  .source-chip:hover { background: var(--cds-background-hover); }
  .source-chip.windows { border-left-color: #4589ff; }
  .source-chip.linux { border-left-color: #42be65; }
  .source-chip.rpi { border-left-color: #c51a4a; }
  .source-os-badge {
    font-size: 0.625rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 0.15rem 0.4rem;
    border-radius: 3px;
    background: var(--cds-layer-02);
    flex-shrink: 0;
    width: 2.5rem;
    text-align: center;
  }
  .source-label { display: flex; flex-direction: column; }
  .source-auto {
    font-size: 0.625rem;
    color: var(--cds-support-success);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .browse-link {
    display: block;
    margin-top: var(--spacing-03);
    font-size: 0.75rem;
    color: var(--cds-link-primary);
    background: none;
    padding: 0;
    text-align: left;
  }
  .browse-link:hover { text-decoration: underline; }
</style>
