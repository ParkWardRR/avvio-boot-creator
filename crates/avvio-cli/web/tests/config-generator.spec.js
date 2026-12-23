// @ts-check
import { test, expect } from '@playwright/test';

// ── Page load and structure ───────────────────────────────────

test.describe('Page load', () => {
  test('loads with correct title', async ({ page }) => {
    await page.goto('/');
    await expect(page).toHaveTitle(/avvio/);
  });

  test('renders header with branding', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('h1')).toHaveText('avvio');
    await expect(page.locator('text=config generator')).toBeVisible();
  });

  test('renders all main sections', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('source-picker')).toBeVisible();
    await expect(page.getByTestId('target-picker')).toBeVisible();
    await expect(page.getByTestId('workflow-options')).toBeVisible();
  });

  test('shows auto-detect hint when no ISO selected', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('auto-hint')).toBeVisible();
    await expect(page.getByTestId('auto-hint')).toContainText('Select a source ISO');
  });

  test('header links are present', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('link', { name: 'Quick start' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'Docs' })).toBeVisible();
    await expect(page.getByRole('link', { name: 'vs Rufus / Ventoy' })).toBeVisible();
  });
});

// ── Source picker ─────────────────────────────────────────────

test.describe('Source picker', () => {
  test('has ISO path input with helpful placeholder', async ({ page }) => {
    await page.goto('/');
    const input = page.locator('#iso-path');
    await expect(input).toBeVisible();
    await expect(input).toHaveAttribute('placeholder', /Paste or type|scan/i);
  });

  test('shows format hint in header', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('source-picker').locator('.helper')).toContainText('.iso');
  });

  test('shows help hint when source empty', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('source-picker').locator('.field-hint')).toContainText('Drag an ISO');
  });

  test('scan button exists and is clickable', async ({ page }) => {
    await page.goto('/');
    const btn = page.getByTestId('scan-btn');
    await expect(btn).toBeVisible();
    await expect(btn).toContainText('Scan ~/Downloads');
  });

  test('scan button shows scanning state', async ({ page }) => {
    await page.goto('/');
    // Intercept the API to delay response
    await page.route('/api/scan*', async (route) => {
      await new Promise(r => setTimeout(r, 500));
      await route.fulfill({ json: [] });
    });
    const btn = page.getByTestId('scan-btn');
    await btn.click();
    await expect(btn).toContainText('Scanning');
    await expect(btn).toBeDisabled();
    // Wait for it to finish
    await expect(btn).toContainText('Scan ~/Downloads', { timeout: 5000 });
  });

  test('download sources toggle works', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('download-sources')).not.toBeVisible();
    await page.getByTestId('sources-btn').click();
    await expect(page.getByTestId('download-sources')).toBeVisible();
    // Should show common sources
    await expect(page.getByTestId('source-win11')).toBeVisible();
    await expect(page.getByTestId('source-ubuntu')).toBeVisible();
    await expect(page.getByTestId('source-debian')).toBeVisible();
    await expect(page.getByTestId('source-proxmox')).toBeVisible();
  });

  test('clicking a Windows source populates download command', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    await page.getByTestId('source-win11').click();
    const input = page.locator('#iso-path');
    await expect(input).toHaveValue(/avvio download --edition win11/);
  });

  test('clicking a Linux source populates download URL', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    await page.getByTestId('source-ubuntu').click();
    const input = page.locator('#iso-path');
    await expect(input).toHaveValue(/releases\.ubuntu\.com/);
  });

  test('sources panel hides after selection', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    await expect(page.getByTestId('download-sources')).toBeVisible();
    await page.getByTestId('source-win11').click();
    await expect(page.getByTestId('download-sources')).not.toBeVisible();
  });

  test('scanned files are clickable and populate source', async ({ page }) => {
    await page.goto('/');
    // Mock scan API with fake results
    await page.route('/api/scan*', async (route) => {
      await route.fulfill({
        json: [
          { path: '/Users/test/Downloads/ubuntu.iso', name: 'ubuntu.iso', size: '4.2 GB', bytes: 4500000000 },
          { path: '/Users/test/Downloads/win11.iso', name: 'win11.iso', size: '7.8 GB', bytes: 8370000000 },
        ],
      });
    });
    await page.getByTestId('scan-btn').click();
    await expect(page.getByTestId('scanned-files')).toBeVisible();
    const files = page.getByTestId('scanned-file');
    await expect(files).toHaveCount(2);
    // Click the first file
    await files.first().click();
    await expect(page.locator('#iso-path')).toHaveValue('/Users/test/Downloads/ubuntu.iso');
  });

  test('auto-download badges show on Windows sources', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    // Windows sources should have auto-download label
    await expect(page.getByTestId('source-win11').locator('.source-auto')).toContainText('auto-download');
  });
});

// ── Target picker ─────────────────────────────────────────────

test.describe('Target picker', () => {
  test('shows target presets grid', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('target-presets')).toBeVisible();
  });

  test('has all destination presets', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('preset-usb')).toBeVisible();
    await expect(page.getByTestId('preset-desktop')).toBeVisible();
    await expect(page.getByTestId('preset-downloads')).toBeVisible();
    await expect(page.getByTestId('preset-tmp')).toBeVisible();
    await expect(page.getByTestId('preset-custom')).toBeVisible();
  });

  test('clicking Desktop preset fills path', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-desktop').click();
    await expect(page.getByTestId('target-path-field')).toBeVisible();
    const input = page.locator('#target-path');
    await expect(input).toHaveValue(/~\/Desktop\//);
  });

  test('clicking Downloads preset fills path', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-downloads').click();
    const input = page.locator('#target-path');
    await expect(input).toHaveValue(/~\/Downloads\//);
  });

  test('clicking /tmp preset fills path', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-tmp').click();
    const input = page.locator('#target-path');
    await expect(input).toHaveValue(/\/tmp\//);
  });

  test('clicking USB with no devices shows manual input', async ({ page }) => {
    await page.goto('/');
    // Ensure no devices
    await page.route('/api/devices', async (route) => {
      await route.fulfill({ json: [] });
    });
    await page.reload();
    await page.getByTestId('preset-usb').click();
    await expect(page.getByTestId('no-devices')).toBeVisible();
    await expect(page.getByTestId('no-devices')).toContainText('No USB devices');
  });

  test('USB preset with devices shows device list', async ({ page }) => {
    await page.goto('/');
    await page.route('/api/devices', async (route) => {
      await route.fulfill({
        json: [
          { path: '/dev/sdb', vendor: 'SanDisk', model: 'Ultra', size: 32000000000, removable: true },
          { path: '/dev/sdc', vendor: 'Kingston', model: 'DataTraveler', size: 16000000000, removable: true },
        ],
      });
    });
    await page.reload();
    await page.getByTestId('preset-usb').click();
    await expect(page.getByTestId('device-list')).toBeVisible();
    const devices = page.getByTestId('device-btn');
    await expect(devices).toHaveCount(2);
  });

  test('clicking a device selects it and fills path', async ({ page }) => {
    await page.goto('/');
    await page.route('/api/devices', async (route) => {
      await route.fulfill({
        json: [
          { path: '/dev/sdb', vendor: 'SanDisk', model: 'Ultra', size: 32000000000, removable: true },
        ],
      });
    });
    await page.reload();
    await page.getByTestId('preset-usb').click();
    await page.getByTestId('device-btn').click();
    // Verify TOML preview shows /dev/sdb
    await expect(page.locator('.toml-preview')).toContainText('/dev/sdb');
  });

  test('single device auto-selects when clicking USB preset', async ({ page }) => {
    await page.goto('/');
    await page.route('/api/devices', async (route) => {
      await route.fulfill({
        json: [
          { path: '/dev/sdb', vendor: 'SanDisk', model: 'Ultra', size: 32000000000, removable: true },
        ],
      });
    });
    await page.reload();
    await page.getByTestId('preset-usb').click();
    // Single device should be auto-selected
    await expect(page.locator('.toml-preview')).toContainText('/dev/sdb');
  });

  test('USB preset shows device count badge', async ({ page }) => {
    await page.goto('/');
    await page.route('/api/devices', async (route) => {
      await route.fulfill({
        json: [
          { path: '/dev/sdb', vendor: 'SanDisk', model: 'Ultra', size: 32000000000, removable: true },
        ],
      });
    });
    await page.reload();
    await expect(page.getByTestId('preset-usb')).toContainText('1 found');
  });

  test('file preset shows extension hint', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-desktop').click();
    await expect(page.getByTestId('target-path-field').locator('.field-hint')).toContainText('.qcow2');
  });

  test('custom preset shows freeform input', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-custom').click();
    await expect(page.getByTestId('target-path-field')).toBeVisible();
  });
});

// ── Options / workflow ────────────────────────────────────────

test.describe('Workflow options', () => {
  test('GPT is selected by default', async ({ page }) => {
    await page.goto('/');
    const gpt = page.getByTestId('scheme-gpt');
    await expect(gpt).toBeChecked();
  });

  test('can switch to MBR', async ({ page }) => {
    await page.goto('/');
    await page.locator('label.radio:has-text("MBR")').click();
    await expect(page.locator('.toml-preview')).toContainText('scheme = "mbr"');
  });

  test('scheme hint updates when switching', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('workflow-options').locator('.option-hint')).toContainText('GPT is recommended');
    await page.locator('label.radio:has-text("MBR")').click();
    await expect(page.getByTestId('workflow-options').locator('.option-hint')).toContainText('MBR for legacy');
  });

  test('Windows toggles hidden by default (auto workflow)', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('windows-options')).not.toBeVisible();
  });

  test('auto-detect hint visible when no ISO', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('auto-hint')).toBeVisible();
  });
});

// ── Advanced options ──────────────────────────────────────────

test.describe('Advanced options', () => {
  test('collapsed by default', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('#format')).not.toBeVisible();
  });

  test('expands on click', async ({ page }) => {
    await page.goto('/');
    await page.locator('button:has-text("Advanced options")').click();
    await expect(page.locator('#format')).toBeVisible();
    await expect(page.locator('#size-gb')).toBeVisible();
  });

  test('format dropdown has all options', async ({ page }) => {
    await page.goto('/');
    await page.locator('button:has-text("Advanced options")').click();
    const select = page.locator('#format');
    const options = select.locator('option');
    await expect(options).toHaveCount(6); // none + 5 formats
  });

  test('selecting a format updates TOML', async ({ page }) => {
    await page.goto('/');
    await page.locator('button:has-text("Advanced options")').click();
    await page.locator('#format').selectOption('qcow2');
    await expect(page.locator('.toml-preview')).toContainText('format = "qcow2"');
  });

  test('setting size updates TOML', async ({ page }) => {
    await page.goto('/');
    await page.locator('button:has-text("Advanced options")').click();
    await page.locator('#size-gb').fill('32');
    await expect(page.locator('.toml-preview')).toContainText('size_gb = 32');
  });

  test('force toggle is off by default', async ({ page }) => {
    await page.goto('/');
    await page.locator('button:has-text("Advanced options")').click();
    await expect(page.locator('.toml-preview')).not.toContainText('force = true');
  });
});

// ── TOML output ───────────────────────────────────────────────

test.describe('TOML output', () => {
  test('shows TOML preview on load', async ({ page }) => {
    await page.goto('/');
    const preview = page.locator('.toml-preview');
    await expect(preview).toBeVisible();
    await expect(preview).toContainText('[source]');
    await expect(preview).toContainText('[target]');
    await expect(preview).toContainText('[options]');
  });

  test('source path updates in TOML', async ({ page }) => {
    await page.goto('/');
    await page.locator('#iso-path').fill('/home/user/win11.iso');
    await expect(page.locator('.toml-preview')).toContainText('/home/user/win11.iso');
  });

  test('target path updates in TOML', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-custom').click();
    await page.locator('#target-path').fill('/dev/sdb');
    await expect(page.locator('.toml-preview')).toContainText('/dev/sdb');
  });

  test('TOML has syntax highlighting', async ({ page }) => {
    await page.goto('/');
    const preview = page.locator('.toml-preview');
    await expect(preview.locator('.hl-heading')).toHaveCount(3); // [source], [target], [options]
    await expect(preview.locator('.hl-key').first()).toBeVisible();
    await expect(preview.locator('.hl-string').first()).toBeVisible();
  });
});

// ── Command output ────────────────────────────────────────────

test.describe('Command output', () => {
  test('shows command with dry-run and verbose by default', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('.command-text')).toContainText('avvio apply avvio.toml --dry-run --verbose');
  });

  test('unchecking dry-run removes flag', async ({ page }) => {
    await page.goto('/');
    await page.locator('label.checkbox-label:has-text("--dry-run")').click();
    await expect(page.locator('.command-text')).not.toContainText('--dry-run');
    await expect(page.locator('.command-text')).toContainText('--verbose');
  });

  test('unchecking verbose removes flag', async ({ page }) => {
    await page.goto('/');
    await page.locator('label.checkbox-label:has-text("--verbose")').click();
    await expect(page.locator('.command-text')).toContainText('--dry-run');
    await expect(page.locator('.command-text')).not.toContainText('--verbose');
  });

  test('unchecking both leaves bare command', async ({ page }) => {
    await page.goto('/');
    await page.locator('label.checkbox-label:has-text("--dry-run")').click();
    await page.locator('label.checkbox-label:has-text("--verbose")').click();
    await expect(page.locator('.command-text')).toHaveText('avvio apply avvio.toml');
  });
});

// ── Copy and download ─────────────────────────────────────────

test.describe('Copy and download', () => {
  test('copy TOML button exists', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('button[title="Copy TOML"]')).toBeVisible();
  });

  test('download TOML CTA button exists', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByTestId('download-cta')).toBeVisible();
    await expect(page.getByTestId('download-cta')).toContainText('Download');
  });

  test('copy command button exists', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('.btn-copy-cmd')).toBeVisible();
  });

  test('usage steps are shown', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('.steps')).toContainText('Download the config');
    await expect(page.locator('.steps')).toContainText('avvio apply');
  });
});

// ── API integration ───────────────────────────────────────────

test.describe('API endpoints', () => {
  test('/api/devices returns JSON array', async ({ request }) => {
    const res = await request.get('/api/devices');
    expect(res.ok()).toBeTruthy();
    const json = await res.json();
    expect(Array.isArray(json)).toBeTruthy();
  });

  test('/api/scan returns JSON array', async ({ request }) => {
    const res = await request.get('/api/scan');
    expect(res.ok()).toBeTruthy();
    const json = await res.json();
    expect(Array.isArray(json)).toBeTruthy();
  });

  test('/api/info with no path returns 400', async ({ request }) => {
    const res = await request.get('/api/info?path=');
    expect(res.status()).toBe(400);
  });

  test('/api/info with invalid path returns 500', async ({ request }) => {
    const res = await request.get('/api/info?path=/nonexistent/fake.iso');
    expect(res.status()).toBe(500);
    const json = await res.json();
    expect(json.error).toBeTruthy();
  });

  test('/ returns HTML page', async ({ request }) => {
    const res = await request.get('/');
    expect(res.ok()).toBeTruthy();
    const text = await res.text();
    expect(text).toContain('<!DOCTYPE html>');
    expect(text).toContain('avvio');
  });
});

// ── Source browser ───────────────────────────────────────────

test.describe('Source browser', () => {
  test('browse all button opens source browser overlay', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await expect(page.getByTestId('source-browser')).toBeVisible();
  });

  test('source browser has search input', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await expect(page.getByTestId('browser-search')).toBeVisible();
  });

  test('source browser has category navigation', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await expect(page.locator('.category-nav')).toBeVisible();
    await expect(page.locator('.cat-btn')).toHaveCount(12); // All + 11 categories
  });

  test('search filters sources', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browser-search').fill('rpi');
    await expect(page.locator('.source-row')).toHaveCount(11); // 11 RPi OS variants
  });

  test('clicking a source in browser selects it and closes', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-arch').click();
    await expect(page.getByTestId('source-browser')).not.toBeVisible();
    const input = page.locator('#iso-path');
    await expect(input).toHaveValue(/archlinux\.org/);
  });

  test('close button closes browser', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await expect(page.getByTestId('source-browser')).toBeVisible();
    await page.getByTestId('browser-close').click();
    await expect(page.getByTestId('source-browser')).not.toBeVisible();
  });

  test('browse more link in sources panel opens browser', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    await page.getByTestId('browse-more-link').click();
    await expect(page.getByTestId('source-browser')).toBeVisible();
  });

  test('browser shows RPi OS variants with model info', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browser-search').fill('RPi OS Lite (64');
    const row = page.getByTestId('browse-rpi-trixie-arm64-lite');
    await expect(row).toBeVisible();
    await expect(row.locator('.source-models')).toContainText('Pi 5');
  });
});

// ── RPi workflow ─────────────────────────────────────────────

test.describe('RPi workflow', () => {
  test('selecting RPi source switches to RPi workflow', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.getByTestId('rpi-options')).toBeVisible();
  });

  test('RPi workflow shows hostname field', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.getByTestId('rpi-hostname')).toBeVisible();
    await expect(page.getByTestId('rpi-hostname')).toHaveValue('raspberrypi');
  });

  test('RPi SSH toggle works', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await page.getByTestId('rpi-ssh-toggle').click();
    await expect(page.locator('label.radio:has-text("Password")')).toBeVisible();
    await expect(page.locator('label.radio:has-text("Public key")')).toBeVisible();
  });

  test('RPi SSH key input appears when key auth selected', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await page.getByTestId('rpi-ssh-toggle').click();
    await page.locator('label.radio:has-text("Public key")').click();
    await expect(page.getByTestId('rpi-ssh-key-input')).toBeVisible();
  });

  test('RPi WiFi toggle shows SSID and password fields', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await page.getByTestId('rpi-wifi-toggle').click();
    await expect(page.getByTestId('rpi-wifi-ssid')).toBeVisible();
    await expect(page.getByTestId('rpi-wifi-password')).toBeVisible();
    await expect(page.getByTestId('rpi-wifi-country')).toBeVisible();
  });

  test('RPi timezone and keyboard selectors present', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.getByTestId('rpi-timezone')).toBeVisible();
    await expect(page.getByTestId('rpi-keyboard')).toBeVisible();
  });

  test('RPi config generates [rpi] TOML section', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    const preview = page.locator('.toml-preview');
    await expect(preview).toContainText('[rpi]');
    await expect(preview).toContainText('hostname = "raspberrypi"');
    await expect(preview).toContainText('username = "pi"');
    await expect(preview).toContainText('timezone = "UTC"');
  });

  test('RPi complete config flow generates full TOML', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();

    // Set hostname
    await page.getByTestId('rpi-hostname').fill('mypi');

    // Enable SSH
    await page.getByTestId('rpi-ssh-toggle').click();

    // Set user/pass
    await page.getByTestId('rpi-username').fill('admin');
    await page.getByTestId('rpi-password').fill('secret123');

    // Enable WiFi
    await page.getByTestId('rpi-wifi-toggle').click();
    await page.getByTestId('rpi-wifi-ssid').fill('MyNetwork');
    await page.getByTestId('rpi-wifi-password').fill('wifipass');

    // Set timezone
    await page.getByTestId('rpi-timezone').selectOption('America/New_York');

    const preview = page.locator('.toml-preview');
    await expect(preview).toContainText('[rpi]');
    await expect(preview).toContainText('hostname = "mypi"');
    await expect(preview).toContainText('username = "admin"');
    await expect(preview).toContainText('password = "secret123"');
    await expect(preview).toContainText('ssh_enabled = true');
    await expect(preview).toContainText('wifi_ssid = "MyNetwork"');
    await expect(preview).toContainText('wifi_password = "wifipass"');
    await expect(preview).toContainText('timezone = "America/New_York"');
  });

  test('RPi workflow hides partition scheme (not relevant for img writes)', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.getByTestId('scheme-gpt')).not.toBeVisible();
  });

  test('RPi workflow tag shows in options header', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.locator('.workflow-tag')).toContainText('Raspberry Pi');
  });
});

// ── Full workflow integration ─────────────────────────────────

test.describe('Full workflow', () => {
  test('complete USB write config flow', async ({ page }) => {
    await page.goto('/');
    // Mock devices
    await page.route('/api/devices', async (route) => {
      await route.fulfill({
        json: [{ path: '/dev/sdb', vendor: 'SanDisk', model: 'Ultra', size: 32000000000, removable: true }],
      });
    });
    await page.reload();

    // 1. Set source
    await page.locator('#iso-path').fill('/home/user/ubuntu-24.04.iso');

    // 2. Select USB target
    await page.getByTestId('preset-usb').click();
    await page.getByTestId('device-btn').click();

    // 3. Verify TOML
    const preview = page.locator('.toml-preview');
    await expect(preview).toContainText('path = "/home/user/ubuntu-24.04.iso"');
    await expect(preview).toContainText('path = "/dev/sdb"');
    await expect(preview).toContainText('scheme = "gpt"');

    // 4. Verify command
    await expect(page.locator('.command-text')).toContainText('avvio apply avvio.toml --dry-run --verbose');
  });

  test('complete VM image config flow', async ({ page }) => {
    await page.goto('/');

    // 1. Set source
    await page.locator('#iso-path').fill('/home/user/win11.iso');

    // 2. Select Desktop target
    await page.getByTestId('preset-desktop').click();
    await page.locator('#target-path').fill('~/Desktop/win11.qcow2');

    // 3. Open advanced and set format
    await page.locator('button:has-text("Advanced options")').click();
    await page.locator('#format').selectOption('qcow2');
    await page.locator('#size-gb').fill('64');

    // 4. Verify TOML
    const preview = page.locator('.toml-preview');
    await expect(preview).toContainText('path = "~/Desktop/win11.qcow2"');
    await expect(preview).toContainText('format = "qcow2"');
    await expect(preview).toContainText('size_gb = 64');
  });
});

// ── Edge cases and transitions ──────────────────────────────

test.describe('Edge cases', () => {
  test('RPi to non-RPi resets scheme to GPT', async ({ page }) => {
    await page.goto('/');
    // Select RPi source
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    const preview = page.locator('.toml-preview');
    await expect(preview).toContainText('scheme = "mbr"');
    await expect(preview).toContainText('[rpi]');

    // Clear and type a regular ISO path
    await page.locator('#iso-path').fill('/home/user/ubuntu.iso');
    await expect(preview).toContainText('scheme = "gpt"');
    await expect(preview).not.toContainText('[rpi]');
  });

  test('RPi to empty path resets scheme to GPT', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.locator('.toml-preview')).toContainText('scheme = "mbr"');

    await page.locator('#iso-path').fill('');
    await expect(page.locator('.toml-preview')).toContainText('scheme = "gpt"');
  });

  test('switching between RPi sources preserves RPi mode', async ({ page }) => {
    await page.goto('/');
    // Select first RPi source
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();
    await expect(page.locator('.toml-preview')).toContainText('[rpi]');

    // Select another RPi source via browse
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-desktop').click();
    await expect(page.locator('.toml-preview')).toContainText('[rpi]');
    await expect(page.locator('.toml-preview')).toContainText('scheme = "mbr"');
  });

  test('MBR scheme selected manually persists in TOML', async ({ page }) => {
    await page.goto('/');
    // Switch to MBR and verify it appears in TOML
    await page.locator('label.radio:has-text("MBR")').click();
    await expect(page.locator('.toml-preview')).toContainText('scheme = "mbr"');
    // Switch back to GPT and verify
    await page.locator('label.radio:has-text("GPT")').click();
    await expect(page.locator('.toml-preview')).toContainText('scheme = "gpt"');
    // Switch back to MBR again
    await page.locator('label.radio:has-text("MBR")').click();
    await expect(page.locator('.toml-preview')).toContainText('scheme = "mbr"');
  });

  test('download sources panel toggles on and off', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    await expect(page.getByTestId('download-sources')).toBeVisible();

    await page.getByTestId('sources-btn').click();
    await expect(page.getByTestId('download-sources')).not.toBeVisible();
  });

  test('source browser search filters correctly', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();

    // Search for "fedora"
    await page.getByTestId('browser-search').fill('fedora');
    const items = page.locator('.source-row');
    const count = await items.count();
    expect(count).toBeGreaterThanOrEqual(2);
    for (let i = 0; i < count; i++) {
      await expect(items.nth(i)).toContainText(/fedora/i);
    }
  });

  test('source browser search with no results shows empty state', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browser-search').fill('zzzznonexistent');
    await expect(page.locator('.empty')).toBeVisible();
  });

  test('Windows auto-download source populates command', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('sources-btn').click();
    await page.getByTestId('source-win11').click();
    await expect(page.locator('#iso-path')).toHaveValue(/avvio download --edition win11/);
    await expect(page.locator('.toml-preview')).toContainText('avvio download');
  });

  test('target preset buttons populate path', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('preset-desktop').click();
    await expect(page.locator('#target-path')).toBeVisible();
    // Desktop should show the target path input but not auto-fill a device
  });

  test('advanced options expand and collapse', async ({ page }) => {
    await page.goto('/');
    // Should start collapsed
    await expect(page.locator('#format')).not.toBeVisible();

    // Open
    await page.locator('button:has-text("Advanced options")').click();
    await expect(page.locator('#format')).toBeVisible();
    await expect(page.locator('#size-gb')).toBeVisible();

    // Close
    await page.locator('button:has-text("Advanced options")').click();
    await expect(page.locator('#format')).not.toBeVisible();
  });

  test('force mode adds --force to command', async ({ page }) => {
    await page.goto('/');
    await page.locator('button:has-text("Advanced options")').click();
    // Enable force mode via the toggle switch in the toggle-row
    const forceToggle = page.locator('.toggle-row .toggle');
    await forceToggle.click();
    await expect(page.locator('.toml-preview')).toContainText('force = true');
  });

  test('dry-run and verbose checkboxes toggle flags', async ({ page }) => {
    await page.goto('/');
    // Both should be checked by default
    const command = page.locator('.command-text');
    await expect(command).toContainText('--dry-run');
    await expect(command).toContainText('--verbose');

    // Uncheck dry-run by clicking the visible checkbox-mark (input is display:none)
    await page.locator('.flag-toggles label:has-text("--dry-run") .checkbox-mark').click();
    await expect(command).not.toContainText('--dry-run');
    await expect(command).toContainText('--verbose');
  });

  test('TOML output has valid structure', async ({ page }) => {
    await page.goto('/');
    await page.locator('#iso-path').fill('/mnt/data/test.iso');
    await page.getByTestId('preset-usb').click();
    // Mock a device
    await page.route('/api/devices', async (route) => {
      await route.fulfill({
        json: [{ path: '/dev/sdb', vendor: 'USB', model: 'Stick', size: 8000000000, removable: true }],
      });
    });
    await page.reload();
    await page.locator('#iso-path').fill('/mnt/data/test.iso');
    await page.getByTestId('preset-usb').click();
    await page.getByTestId('device-btn').click();

    const toml = await page.locator('.toml-preview pre').textContent();
    expect(toml).toContain('[source]');
    expect(toml).toContain('[target]');
    expect(toml).toContain('[options]');
    expect(toml).toMatch(/path = ".+"/);
    expect(toml).toMatch(/scheme = "(gpt|mbr)"/);
  });

  test('RPi config hostname changes reflect in TOML', async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('browse-btn').click();
    await page.getByTestId('browse-rpi-trixie-arm64-lite').click();

    // Change hostname
    const hostnameInput = page.locator('input[placeholder="raspberrypi"]');
    await hostnameInput.fill('mypi');
    await expect(page.locator('.toml-preview')).toContainText('hostname = "mypi"');
  });

  test('copy button copies command to clipboard', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('/');
    await page.locator('.btn-copy-cmd').click();
    const clipboard = await page.evaluate(() => navigator.clipboard.readText());
    expect(clipboard).toContain('avvio apply avvio.toml');
  });
});
