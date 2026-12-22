<script>
</script>

<header>
  <div class="brand">
    <h1>avvio</h1>
    <span class="tag">config generator</span>
  </div>
  <p class="subtitle">
    Create a TOML config file for
    <a href="https://github.com/ParkWardRR/avvio-boot-creator" target="_blank" rel="noopener">avvio</a>,
    the cross-platform bootable USB creator.
    Choose your ISO, pick a target, and copy the generated config.
  </p>
  <div class="links">
    <a href="https://github.com/ParkWardRR/avvio-boot-creator#quick-start" target="_blank" rel="noopener">Quick start</a>
    <span class="dot"></span>
    <a href="https://github.com/ParkWardRR/avvio-boot-creator/blob/main/docs/ARCHITECTURE.md" target="_blank" rel="noopener">Docs</a>
    <span class="dot"></span>
    <a href="https://github.com/ParkWardRR/avvio-boot-creator/blob/main/docs/COMPARISON.md" target="_blank" rel="noopener">vs Rufus / Ventoy</a>
  </div>
</header>

<style>
  header {
    border-bottom: 1px solid var(--cds-border-subtle);
    padding-bottom: var(--spacing-06);
  }
  .brand {
    display: flex;
    align-items: baseline;
    gap: var(--spacing-03);
  }
  h1 {
    font-size: 1.75rem;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .tag {
    font-size: 0.75rem;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--cds-text-secondary);
    background: var(--cds-layer-01);
    padding: 0.15rem 0.5rem;
    border-radius: 9999px;
  }
  .subtitle {
    margin-top: var(--spacing-03);
    color: var(--cds-text-secondary);
    font-size: 0.875rem;
    max-width: 40rem;
  }
  .links {
    margin-top: var(--spacing-03);
    display: flex;
    align-items: center;
    gap: var(--spacing-03);
    font-size: 0.8125rem;
  }
  .dot {
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: var(--cds-text-placeholder);
  }
</style>
