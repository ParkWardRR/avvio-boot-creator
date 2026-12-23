<script>
  import { DOWNLOAD_SOURCES, SOURCE_CATEGORIES, RPI_MODELS } from '../lib/stores.svelte.js';

  let { onSelect, onClose } = $props();
  let search = $state('');
  let activeCategory = $state(null);

  let filtered = $derived(() => {
    let sources = DOWNLOAD_SOURCES;
    if (activeCategory) {
      sources = sources.filter(s => s.category === activeCategory);
    }
    if (search.trim()) {
      const q = search.toLowerCase();
      sources = sources.filter(s =>
        s.label.toLowerCase().includes(q) ||
        s.hint.toLowerCase().includes(q) ||
        s.category.toLowerCase().includes(q) ||
        (s.id.includes(q))
      );
    }
    return sources;
  });

  let grouped = $derived(() => {
    const sources = filtered();
    const groups = [];
    const seen = new Set();
    for (const src of sources) {
      if (!seen.has(src.category)) {
        seen.add(src.category);
        const cat = SOURCE_CATEGORIES.find(c => c.id === src.category);
        groups.push({
          category: cat || { id: src.category, label: src.category, color: '#6f6f6f' },
          sources: sources.filter(s => s.category === src.category),
        });
      }
    }
    return groups;
  });

  function categoryCount(catId) {
    return DOWNLOAD_SOURCES.filter(s => s.category === catId).length;
  }

  function rpiModelLabel(src) {
    if (!src.rpiModels) return '';
    if (src.rpiModels.includes('x86')) return 'x86 PC/Mac';
    const gens = new Set(src.rpiModels.map(id => {
      const m = RPI_MODELS.find(r => r.id === id);
      return m ? m.generation : 0;
    }));
    const labels = [];
    if (gens.has(5)) labels.push('Pi 5');
    if (gens.has(4)) labels.push('Pi 4');
    if (gens.has(3)) labels.push('Pi 3');
    if (gens.has(2)) labels.push('Pi 2');
    if (gens.has(1)) labels.push('Pi 1/Zero');
    return labels.join(', ');
  }
</script>

<div class="browser-overlay" data-testid="source-browser">
  <div class="browser">
    <div class="browser-header">
      <h2>Browse Download Sources</h2>
      <button class="close-btn" onclick={onClose} aria-label="Close" data-testid="browser-close">&times;</button>
    </div>

    <div class="browser-search">
      <input
        type="text"
        placeholder="Search distros, categories, keywords…"
        bind:value={search}
        data-testid="browser-search"
      />
    </div>

    <div class="browser-body">
      <nav class="category-nav">
        <button
          class="cat-btn"
          class:active={!activeCategory}
          onclick={() => activeCategory = null}
        >
          All <span class="cat-count">{DOWNLOAD_SOURCES.length}</span>
        </button>
        {#each SOURCE_CATEGORIES as cat}
          <button
            class="cat-btn"
            class:active={activeCategory === cat.id}
            onclick={() => activeCategory = activeCategory === cat.id ? null : cat.id}
            style="--cat-color: {cat.color}"
          >
            <span class="cat-dot"></span>
            {cat.label}
            <span class="cat-count">{categoryCount(cat.id)}</span>
          </button>
        {/each}
      </nav>

      <div class="source-list">
        {#each grouped() as group}
          <div class="group">
            <div class="group-header" style="--cat-color: {group.category.color}">
              <span class="group-dot"></span>
              <span class="group-label">{group.category.label}</span>
              <span class="group-count">{group.sources.length}</span>
            </div>
            {#each group.sources as src}
              <button
                class="source-row"
                onclick={() => onSelect(src)}
                data-testid={`browse-${src.id}`}
              >
                <div class="source-info">
                  <span class="source-name">{src.label}</span>
                  <span class="source-hint">{src.hint}</span>
                  {#if src.rpiModels}
                    <span class="source-models">{rpiModelLabel(src)}</span>
                  {/if}
                </div>
                <div class="source-meta">
                  {#if src.edition}
                    <span class="badge auto">auto-download</span>
                  {:else if src.os === 'rpi'}
                    <span class="badge rpi">.img.xz</span>
                  {:else}
                    <span class="badge manual">manual</span>
                  {/if}
                  {#if src.rpiArch}
                    <span class="badge arch">{src.rpiArch}</span>
                  {/if}
                </div>
              </button>
            {/each}
          </div>
        {/each}
        {#if filtered().length === 0}
          <div class="empty">No sources match your search.</div>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .browser-overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--spacing-06);
  }
  .browser {
    background: var(--cds-background);
    border: 1px solid var(--cds-border-subtle);
    border-radius: var(--radius-md);
    width: 100%;
    max-width: 56rem;
    max-height: 85vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .browser-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: var(--spacing-05);
    border-bottom: 1px solid var(--cds-border-subtle);
  }
  .browser-header h2 {
    font-size: 1rem;
    font-weight: 600;
    color: var(--cds-text-primary);
  }
  .close-btn {
    background: none;
    color: var(--cds-text-secondary);
    font-size: 1.5rem;
    padding: 0.25rem 0.5rem;
    line-height: 1;
  }
  .close-btn:hover { color: var(--cds-text-primary); }
  .browser-search {
    padding: var(--spacing-04) var(--spacing-05);
    border-bottom: 1px solid var(--cds-border-subtle);
  }
  .browser-body {
    display: flex;
    overflow: hidden;
    flex: 1;
  }
  .category-nav {
    width: 12rem;
    flex-shrink: 0;
    padding: var(--spacing-04);
    overflow-y: auto;
    border-right: 1px solid var(--cds-border-subtle);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cat-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    padding: 0.4rem 0.6rem;
    border-radius: var(--radius-sm);
    font-size: 0.8125rem;
    text-align: left;
    color: var(--cds-text-secondary);
    background: transparent;
  }
  .cat-btn:hover { background: var(--cds-layer-01); color: var(--cds-text-primary); }
  .cat-btn.active { background: var(--cds-layer-01); color: var(--cds-text-primary); font-weight: 600; }
  .cat-dot {
    width: 8px; height: 8px;
    border-radius: 50%;
    background: var(--cat-color, var(--cds-text-placeholder));
    flex-shrink: 0;
  }
  .cat-count {
    margin-left: auto;
    font-size: 0.6875rem;
    color: var(--cds-text-placeholder);
  }
  .source-list {
    flex: 1;
    overflow-y: auto;
    padding: var(--spacing-04);
  }
  .group { margin-bottom: var(--spacing-05); }
  .group-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-02);
    margin-bottom: var(--spacing-02);
    padding-bottom: var(--spacing-02);
    border-bottom: 1px solid var(--cds-border-subtle);
  }
  .group-dot {
    width: 8px; height: 8px;
    border-radius: 50%;
    background: var(--cat-color, var(--cds-text-placeholder));
  }
  .group-label {
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--cds-text-secondary);
  }
  .group-count {
    font-size: 0.6875rem;
    color: var(--cds-text-placeholder);
  }
  .source-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    padding: 0.5rem 0.75rem;
    border-radius: var(--radius-sm);
    background: var(--cds-layer-01);
    margin-bottom: 2px;
    text-align: left;
    color: var(--cds-text-primary);
    font-size: 0.8125rem;
  }
  .source-row:hover { background: var(--cds-layer-hover); }
  .source-info {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .source-name { font-weight: 500; }
  .source-hint {
    font-size: 0.6875rem;
    color: var(--cds-text-helper);
  }
  .source-models {
    font-size: 0.625rem;
    color: var(--cds-support-info);
  }
  .source-meta {
    display: flex;
    gap: var(--spacing-02);
    flex-shrink: 0;
    margin-left: var(--spacing-04);
  }
  .badge {
    font-size: 0.5625rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 0.15rem 0.4rem;
    border-radius: 3px;
    white-space: nowrap;
  }
  .badge.auto { background: rgba(66, 190, 101, 0.15); color: #42be65; }
  .badge.manual { background: var(--cds-layer-02); color: var(--cds-text-secondary); }
  .badge.rpi { background: rgba(197, 26, 74, 0.15); color: #ff6b8a; }
  .badge.arch { background: var(--cds-layer-02); color: var(--cds-text-helper); }
  .empty {
    text-align: center;
    color: var(--cds-text-placeholder);
    padding: var(--spacing-07);
    font-size: 0.875rem;
  }

  @media (max-width: 40rem) {
    .browser-body { flex-direction: column; }
    .category-nav {
      width: 100%;
      flex-direction: row;
      flex-wrap: wrap;
      border-right: none;
      border-bottom: 1px solid var(--cds-border-subtle);
      max-height: 6rem;
    }
  }
</style>
