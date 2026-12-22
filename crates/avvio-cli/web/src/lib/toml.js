export function generateToml(config) {
  const lines = [];

  lines.push('[source]');
  lines.push(`path = "${escape(config.source.path || 'path/to/image.iso')}"`);

  lines.push('');
  lines.push('[target]');
  lines.push(`path = "${escape(config.target.path || '/dev/sdX')}"`);
  if (config.advanced.format) {
    lines.push(`format = "${config.advanced.format}"`);
  }
  if (config.advanced.size_gb) {
    lines.push(`size_gb = ${config.advanced.size_gb}`);
  }

  lines.push('');
  lines.push('[options]');
  lines.push(`scheme = "${config.options.scheme}"`);
  if (config.options.win11_bypass) {
    lines.push(`win11_bypass = true`);
  }
  if (config.options.ms2023_bootloaders) {
    lines.push(`ms2023_bootloaders = true`);
  }
  if (config.options.force) {
    lines.push(`force = true`);
  }

  return lines.join('\n') + '\n';
}

export function generateCommand(config) {
  const flags = [];
  if (config.output.dryRun) flags.push('--dry-run');
  if (config.output.verbose) flags.push('--verbose');
  return `avvio apply ${config.output.filename}${flags.length ? ' ' + flags.join(' ') : ''}`;
}

export function highlightToml(toml) {
  return toml
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/^(\[.+?\])$/gm, '<span class="hl-heading">$1</span>')
    .replace(/^(\w[\w_]*)\s*=/gm, '<span class="hl-key">$1</span> =')
    .replace(/= "(.*?)"/g, '= <span class="hl-string">"$1"</span>')
    .replace(/= (true)/g, '= <span class="hl-bool-true">$1</span>')
    .replace(/= (false)/g, '= <span class="hl-bool-false">$1</span>')
    .replace(/= (\d+)/g, '= <span class="hl-number">$1</span>')
    .replace(/^(#.*)$/gm, '<span class="hl-comment">$1</span>');
}

function escape(s) {
  return s.replace(/\\/g, '\\\\').replace(/"/g, '\\"');
}
