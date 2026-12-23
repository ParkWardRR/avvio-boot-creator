<script>
  let { config, toml, command, highlighted } = $props();
  let copiedToml = $state(false);
  let copiedCmd = $state(false);
  let downloaded = $state(false);

  async function copyToml() {
    await navigator.clipboard.writeText(toml);
    copiedToml = true;
    setTimeout(() => copiedToml = false, 2000);
  }

  async function copyCommand() {
    await navigator.clipboard.writeText(command);
    copiedCmd = true;
    setTimeout(() => copiedCmd = false, 2000);
  }

  function downloadToml() {
    const blob = new Blob([toml], { type: 'application/toml' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = config.output.filename;
    a.click();
    URL.revokeObjectURL(url);
    downloaded = true;
    setTimeout(() => downloaded = false, 3000);
  }

  function toggleDryRun() {
    config.output = { ...config.output, dryRun: !config.output.dryRun };
  }

  function toggleVerbose() {
    config.output = { ...config.output, verbose: !config.output.verbose };
  }
</script>

<div class="output-panel">
  <div class="panel-header">
    <h2>Output</h2>
    <button class="btn-icon" onclick={copyToml} title="Copy TOML">
      {#if copiedToml}
        <svg width="16" height="16" viewBox="0 0 16 16" fill="var(--cds-support-success)"><path d="M6.5 12.5l-4-4 1.4-1.4 2.6 2.6 6.6-6.6 1.4 1.4z"/></svg>
      {:else}
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor"><path d="M14 5v9H5V5h9m0-1H5a1 1 0 00-1 1v9a1 1 0 001 1h9a1 1 0 001-1V5a1 1 0 00-1-1z"/><path d="M2 9H1V2a1 1 0 011-1h7v1H2z"/></svg>
      {/if}
    </button>
  </div>

  <div class="toml-preview">
    <pre><code>{@html highlighted}</code></pre>
  </div>

  <!-- Big prominent download CTA -->
  <button class="download-cta" class:success={downloaded} onclick={downloadToml} data-testid="download-cta">
    {#if downloaded}
      <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor"><path d="M6.5 12.5l-4-4 1.4-1.4 2.6 2.6 6.6-6.6 1.4 1.4z"/></svg>
      Saved {config.output.filename}
    {:else}
      <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor"><path d="M13 11v2H3v-2H2v2a1 1 0 001 1h10a1 1 0 001-1v-2zM7.5 10.8L4.4 7.4l.7-.7 2.4 2.5V2h1v7.2l2.4-2.5.7.7z"/></svg>
      Download {config.output.filename}
    {/if}
  </button>

  <div class="command-section">
    <div class="command-header">
      <span class="label-sm">Then run:</span>
      <div class="flag-toggles">
        <label class="checkbox-label">
          <input type="checkbox" checked={config.output.dryRun} onchange={toggleDryRun} />
          <span class="checkbox-mark"></span>
          --dry-run
        </label>
        <label class="checkbox-label">
          <input type="checkbox" checked={config.output.verbose} onchange={toggleVerbose} />
          <span class="checkbox-mark"></span>
          --verbose
        </label>
      </div>
    </div>
    <div class="command-row">
      <code class="command-text">{command}</code>
      <button class="btn-copy-cmd" onclick={copyCommand} title="Copy command">
        {#if copiedCmd}
          <svg width="14" height="14" viewBox="0 0 16 16" fill="var(--cds-support-success)"><path d="M6.5 12.5l-4-4 1.4-1.4 2.6 2.6 6.6-6.6 1.4 1.4z"/></svg>
          Copied
        {:else}
          <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M14 5v9H5V5h9m0-1H5a1 1 0 00-1 1v9a1 1 0 001 1h9a1 1 0 001-1V5a1 1 0 00-1-1z"/><path d="M2 9H1V2a1 1 0 011-1h7v1H2z"/></svg>
          Copy
        {/if}
      </button>
    </div>
  </div>

  <div class="steps">
    <div class="step">
      <span class="step-num">1</span>
      <span>Download the config above</span>
    </div>
    <div class="step">
      <span class="step-num">2</span>
      <span>Validate: <code>{command}</code></span>
    </div>
    <div class="step">
      <span class="step-num">3</span>
      <span>Write: <code>sudo avvio apply {config.output.filename}</code></span>
    </div>
  </div>
</div>

<style>
  .output-panel {
    position: sticky;
    top: var(--spacing-06);
  }
  .panel-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: var(--spacing-04);
  }
  h2 {
    font-size: 0.875rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--cds-text-secondary);
  }
  .btn-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    background: var(--cds-layer-01);
    color: var(--cds-icon-secondary);
    border-radius: var(--radius-sm);
    padding: 0;
  }
  .btn-icon:hover {
    background: var(--cds-layer-hover);
    color: var(--cds-icon-primary);
  }
  .toml-preview {
    background: var(--cds-layer-01);
    border-radius: var(--radius-md) var(--radius-md) 0 0;
    padding: var(--spacing-05);
    overflow-x: auto;
    max-height: 20rem;
    overflow-y: auto;
  }
  .toml-preview pre {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 0.8125rem;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-all;
  }
  .toml-preview :global(.hl-heading) { color: #be95ff; }
  .toml-preview :global(.hl-key) { color: #78a9ff; }
  .toml-preview :global(.hl-string) { color: #42be65; }
  .toml-preview :global(.hl-bool-true) { color: #42be65; }
  .toml-preview :global(.hl-bool-false) { color: #fa4d56; }
  .toml-preview :global(.hl-number) { color: #82cfff; }
  .toml-preview :global(.hl-comment) { color: #6f6f6f; }

  .download-cta {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
    width: 100%;
    padding: 0.875rem 1.5rem;
    font-size: 1rem;
    font-weight: 600;
    color: #fff;
    background: var(--cds-button-primary);
    border-radius: 0 0 var(--radius-md) var(--radius-md);
    transition: background-color 0.15s;
  }
  .download-cta:hover {
    background: var(--cds-button-primary-hover);
  }
  .download-cta.success {
    background: var(--cds-support-success);
  }

  .command-section {
    margin-top: var(--spacing-05);
    background: var(--cds-layer-01);
    border-radius: var(--radius-md);
    padding: var(--spacing-04) var(--spacing-05);
  }
  .command-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: var(--spacing-03);
  }
  .label-sm {
    font-size: 0.75rem;
    color: var(--cds-text-helper);
  }
  .flag-toggles {
    display: flex;
    gap: var(--spacing-04);
    flex-shrink: 0;
  }
  .checkbox-label {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    font-size: 0.75rem;
    font-family: var(--font-mono);
    color: var(--cds-text-secondary);
    cursor: pointer;
  }
  .checkbox-label input { display: none; }
  .checkbox-mark {
    width: 14px;
    height: 14px;
    border: 1px solid var(--cds-border-strong);
    border-radius: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    background: var(--cds-field-01);
  }
  .checkbox-label input:checked + .checkbox-mark {
    background: var(--cds-button-primary);
    border-color: var(--cds-button-primary);
  }
  .checkbox-label input:checked + .checkbox-mark::after {
    content: '';
    width: 4px;
    height: 8px;
    border: solid white;
    border-width: 0 2px 2px 0;
    transform: rotate(45deg) translate(-1px, -1px);
  }
  .command-row {
    display: flex;
    align-items: center;
    gap: var(--spacing-03);
  }
  .command-text {
    font-family: var(--font-mono);
    font-size: 0.8125rem;
    color: var(--cds-support-success);
    background: var(--cds-field-01);
    padding: 0.5rem 0.75rem;
    border-radius: var(--radius-sm);
    flex: 1;
    overflow-x: auto;
    white-space: nowrap;
  }
  .btn-copy-cmd {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.4rem 0.75rem;
    font-size: 0.75rem;
    color: var(--cds-text-secondary);
    background: var(--cds-layer-02);
    border-radius: var(--radius-sm);
    flex-shrink: 0;
    white-space: nowrap;
  }
  .btn-copy-cmd:hover {
    background: var(--cds-layer-hover);
    color: var(--cds-text-primary);
  }

  .steps {
    margin-top: var(--spacing-05);
    display: flex;
    flex-direction: column;
    gap: var(--spacing-03);
  }
  .step {
    display: flex;
    align-items: center;
    gap: var(--spacing-03);
    font-size: 0.8125rem;
    color: var(--cds-text-secondary);
  }
  .step-num {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 1.5rem;
    height: 1.5rem;
    border-radius: 50%;
    background: var(--cds-layer-01);
    color: var(--cds-text-secondary);
    font-size: 0.6875rem;
    font-weight: 600;
    flex-shrink: 0;
  }
  .step code {
    font-family: var(--font-mono);
    font-size: 0.75rem;
    color: var(--cds-text-primary);
    background: var(--cds-field-01);
    padding: 0.1rem 0.4rem;
    border-radius: 3px;
  }
</style>
