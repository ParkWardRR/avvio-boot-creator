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

  if (config.workflow === 'rpi' && config.rpiConfig.enabled) {
    lines.push('');
    lines.push('[rpi]');
    lines.push(`hostname = "${escape(config.rpiConfig.hostname || 'raspberrypi')}"`);
    lines.push(`username = "${escape(config.rpiConfig.username || 'pi')}"`);
    if (config.rpiConfig.password) {
      lines.push(`password = "${escape(config.rpiConfig.password)}"`);
    }

    if (config.rpiConfig.ssh_enabled) {
      lines.push(`ssh_enabled = true`);
      lines.push(`ssh_auth = "${config.rpiConfig.ssh_auth}"`);
      if (config.rpiConfig.ssh_auth === 'key' && config.rpiConfig.ssh_key) {
        lines.push(`ssh_key = "${escape(config.rpiConfig.ssh_key)}"`);
      }
    }

    if (config.rpiConfig.wifi_enabled) {
      lines.push(`wifi_ssid = "${escape(config.rpiConfig.wifi_ssid)}"`);
      lines.push(`wifi_password = "${escape(config.rpiConfig.wifi_password)}"`);
      lines.push(`wifi_country = "${config.rpiConfig.wifi_country}"`);
    }

    lines.push(`timezone = "${config.rpiConfig.timezone}"`);
    lines.push(`keyboard_layout = "${config.rpiConfig.keyboard_layout}"`);
    lines.push(`locale = "${config.rpiConfig.locale}"`);
    if (config.rpiConfig.passwordless_sudo) {
      lines.push(`passwordless_sudo = true`);
    }
    if (config.rpiConfig.i2c) lines.push(`i2c = true`);
    if (config.rpiConfig.spi) lines.push(`spi = true`);
    if (config.rpiConfig.serial) lines.push(`serial = true`);
    if (config.rpiConfig.camera) lines.push(`camera = true`);
    if (config.rpiConfig.one_wire) lines.push(`one_wire = true`);
    if (config.rpiConfig.init_format && config.rpiConfig.init_format !== 'auto') {
      lines.push(`init_format = "${config.rpiConfig.init_format}"`);
    }
  }

  if ((config.workflow === 'win11' || config.workflow === 'windows') && config.windowsConfig?.unattended) {
    lines.push('');
    lines.push('[unattended]');
    if (config.windowsConfig.username) {
      lines.push(`username = "${escape(config.windowsConfig.username)}"`);
    }
    if (config.windowsConfig.password) {
      lines.push(`password = "${escape(config.windowsConfig.password)}"`);
    }
    if (config.windowsConfig.computer_name) {
      lines.push(`computer_name = "${escape(config.windowsConfig.computer_name)}"`);
    }
    lines.push(`timezone = "${config.windowsConfig.timezone}"`);
    lines.push(`locale = "${config.windowsConfig.locale}"`);
    if (config.windowsConfig.skip_oobe) {
      lines.push(`skip_oobe = true`);
    }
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
