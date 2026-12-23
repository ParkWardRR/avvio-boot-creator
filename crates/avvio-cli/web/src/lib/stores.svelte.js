export const SOURCE_CATEGORIES = [
  { id: 'windows', label: 'Windows', color: '#4589ff' },
  { id: 'ubuntu', label: 'Ubuntu', color: '#e95420' },
  { id: 'debian', label: 'Debian', color: '#a80030' },
  { id: 'fedora', label: 'Fedora', color: '#51a2da' },
  { id: 'rpi', label: 'Raspberry Pi OS', color: '#c51a4a' },
  { id: 'arch', label: 'Arch-based', color: '#1793d1' },
  { id: 'rhel', label: 'RHEL-compatible', color: '#ee0000' },
  { id: 'beginner', label: 'Beginner-friendly', color: '#87cf3e' },
  { id: 'server', label: 'Server / Hypervisor', color: '#e57000' },
  { id: 'security', label: 'Security / Privacy', color: '#557c94' },
  { id: 'other', label: 'Other', color: '#6f6f6f' },
];

export const DOWNLOAD_SOURCES = [
  // ── Windows ──
  { id: 'win11', label: 'Windows 11', edition: 'win11', lang: 'English', arch: 'x64', os: 'windows', category: 'windows', common: true, hint: 'Most common — avvio can download this directly' },
  { id: 'win11arm', label: 'Windows 11 ARM', edition: 'win11', lang: 'English', arch: 'arm64', os: 'windows', category: 'windows', common: false, hint: 'For Apple Silicon VMs or ARM devices' },
  { id: 'winserver2025', label: 'Windows Server 2025', edition: 'server2025', lang: 'English', arch: 'x64', os: 'windows', category: 'windows', common: false, hint: 'Server edition — avvio can download this' },

  // ── Ubuntu ──
  { id: 'ubuntu', label: 'Ubuntu 24.04 LTS', url: 'https://releases.ubuntu.com/24.04/', os: 'linux', category: 'ubuntu', common: true, hint: 'Most popular Linux desktop' },
  { id: 'ubuntu-2410', label: 'Ubuntu 24.10', url: 'https://releases.ubuntu.com/24.10/', os: 'linux', category: 'ubuntu', common: false, hint: 'Latest non-LTS release' },
  { id: 'ubuntu-server', label: 'Ubuntu Server 24.04 LTS', url: 'https://ubuntu.com/download/server', os: 'linux', category: 'ubuntu', common: true, hint: 'Server edition — no GUI' },
  { id: 'kubuntu', label: 'Kubuntu 24.04 LTS', url: 'https://kubuntu.org/getkubuntu/', os: 'linux', category: 'ubuntu', common: false, hint: 'Ubuntu with KDE Plasma desktop' },
  { id: 'xubuntu', label: 'Xubuntu 24.04 LTS', url: 'https://xubuntu.org/download/', os: 'linux', category: 'ubuntu', common: false, hint: 'Ubuntu with Xfce — lightweight' },
  { id: 'lubuntu', label: 'Lubuntu 24.04 LTS', url: 'https://lubuntu.me/downloads/', os: 'linux', category: 'ubuntu', common: false, hint: 'Ubuntu with LXQt — very lightweight' },

  // ── Debian ──
  { id: 'debian', label: 'Debian 12 Bookworm', url: 'https://www.debian.org/distinfo', os: 'linux', category: 'debian', common: true, hint: 'Stable server and desktop' },
  { id: 'debian-testing', label: 'Debian Trixie (testing)', url: 'https://www.debian.org/devel/debian-installer/', os: 'linux', category: 'debian', common: false, hint: 'Next stable — newer packages, less tested' },

  // ── Fedora ──
  { id: 'fedora', label: 'Fedora Workstation 41', url: 'https://fedoraproject.org/workstation/download', os: 'linux', category: 'fedora', common: true, hint: 'Cutting-edge GNOME desktop' },
  { id: 'fedora-kde', label: 'Fedora KDE 41', url: 'https://fedoraproject.org/spins/kde/download', os: 'linux', category: 'fedora', common: false, hint: 'Fedora with KDE Plasma' },
  { id: 'fedora-server', label: 'Fedora Server 41', url: 'https://fedoraproject.org/server/download', os: 'linux', category: 'fedora', common: false, hint: 'Modular server platform' },

  // ── Raspberry Pi OS ──
  { id: 'rpi-trixie-arm64-lite', label: 'RPi OS Lite (64-bit)', url: 'https://downloads.raspberrypi.com/raspios_lite_arm64/images/', os: 'rpi', category: 'rpi', common: true, hint: 'Minimal — no desktop, CLI only', rpiArch: 'arm64', rpiVariant: 'lite', rpiRelease: 'trixie', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w'] },
  { id: 'rpi-trixie-arm64-desktop', label: 'RPi OS Desktop (64-bit)', url: 'https://downloads.raspberrypi.com/raspios_arm64/images/', os: 'rpi', category: 'rpi', common: true, hint: 'Standard desktop with recommended software', rpiArch: 'arm64', rpiVariant: 'desktop', rpiRelease: 'trixie', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w'] },
  { id: 'rpi-trixie-arm64-full', label: 'RPi OS Full (64-bit)', url: 'https://downloads.raspberrypi.com/raspios_full_arm64/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Desktop with all recommended software preinstalled', rpiArch: 'arm64', rpiVariant: 'full', rpiRelease: 'trixie', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w'] },
  { id: 'rpi-trixie-armhf-lite', label: 'RPi OS Lite (32-bit)', url: 'https://downloads.raspberrypi.com/raspios_lite_armhf/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Minimal 32-bit — for all Pi models including Zero', rpiArch: 'armhf', rpiVariant: 'lite', rpiRelease: 'trixie', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w', 'zero', 'zerow', 'pi2', 'pi1'] },
  { id: 'rpi-trixie-armhf-desktop', label: 'RPi OS Desktop (32-bit)', url: 'https://downloads.raspberrypi.com/raspios_armhf/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Standard desktop — 32-bit for all Pi models', rpiArch: 'armhf', rpiVariant: 'desktop', rpiRelease: 'trixie', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w', 'zero', 'zerow', 'pi2', 'pi1'] },
  { id: 'rpi-trixie-armhf-full', label: 'RPi OS Full (32-bit)', url: 'https://downloads.raspberrypi.com/raspios_full_armhf/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Full desktop — 32-bit for all Pi models', rpiArch: 'armhf', rpiVariant: 'full', rpiRelease: 'trixie', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w', 'zero', 'zerow', 'pi2', 'pi1'] },
  { id: 'rpi-bookworm-arm64-lite', label: 'RPi OS Lite Legacy (64-bit)', url: 'https://downloads.raspberrypi.com/raspios_oldstable_lite_arm64/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Bookworm — previous stable, 64-bit minimal', rpiArch: 'arm64', rpiVariant: 'lite', rpiRelease: 'bookworm', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w'] },
  { id: 'rpi-bookworm-arm64-desktop', label: 'RPi OS Desktop Legacy (64-bit)', url: 'https://downloads.raspberrypi.com/raspios_oldstable_arm64/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Bookworm — previous stable, 64-bit desktop', rpiArch: 'arm64', rpiVariant: 'desktop', rpiRelease: 'bookworm', rpiModels: ['pi5', 'pi500', 'cm5', 'pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w'] },
  { id: 'rpi-bookworm-armhf-lite', label: 'RPi OS Lite Legacy (32-bit)', url: 'https://downloads.raspberrypi.com/raspios_oldstable_lite_armhf/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Bookworm — previous stable, 32-bit minimal', rpiArch: 'armhf', rpiVariant: 'lite', rpiRelease: 'bookworm', rpiModels: ['pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w', 'zero', 'zerow', 'pi2', 'pi1'] },
  { id: 'rpi-bookworm-armhf-desktop', label: 'RPi OS Desktop Legacy (32-bit)', url: 'https://downloads.raspberrypi.com/raspios_oldstable_armhf/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Bookworm — previous stable, 32-bit desktop', rpiArch: 'armhf', rpiVariant: 'desktop', rpiRelease: 'bookworm', rpiModels: ['pi4', 'pi400', 'cm4', 'pi3', 'pi3+', 'zero2w', 'zero', 'zerow', 'pi2', 'pi1'] },
  { id: 'rpi-desktop-x86', label: 'RPi Desktop (x86)', url: 'https://downloads.raspberrypi.com/rpd_x86/images/', os: 'rpi', category: 'rpi', common: false, hint: 'Raspberry Pi Desktop for PC/Mac — x86 live/install', rpiArch: 'x86', rpiVariant: 'desktop', rpiRelease: 'trixie', rpiModels: ['x86'] },

  // ── Arch-based ──
  { id: 'arch', label: 'Arch Linux', url: 'https://archlinux.org/download/', os: 'linux', category: 'arch', common: true, hint: 'Rolling release — build your own system' },
  { id: 'manjaro', label: 'Manjaro', url: 'https://manjaro.org/download/', os: 'linux', category: 'arch', common: false, hint: 'User-friendly Arch-based with GUI installer' },
  { id: 'endeavouros', label: 'EndeavourOS', url: 'https://endeavouros.com/download/', os: 'linux', category: 'arch', common: false, hint: 'Arch with an installer and community defaults' },

  // ── RHEL-compatible ──
  { id: 'almalinux', label: 'AlmaLinux 10', url: 'https://almalinux.org/get-almalinux/', os: 'linux', category: 'rhel', common: true, hint: 'RHEL-compatible enterprise Linux' },
  { id: 'rocky', label: 'Rocky Linux 9', url: 'https://rockylinux.org/download', os: 'linux', category: 'rhel', common: false, hint: 'RHEL-compatible — CentOS successor' },
  { id: 'centos-stream', label: 'CentOS Stream 9', url: 'https://www.centos.org/centos-stream/', os: 'linux', category: 'rhel', common: false, hint: 'Upstream for RHEL — rolling preview' },
  { id: 'oracle', label: 'Oracle Linux 9', url: 'https://yum.oracle.com/oracle-linux-isos.html', os: 'linux', category: 'rhel', common: false, hint: 'RHEL-compatible with Unbreakable Enterprise Kernel' },

  // ── Beginner-friendly ──
  { id: 'mint', label: 'Linux Mint 22', url: 'https://www.linuxmint.com/download.php', os: 'linux', category: 'beginner', common: true, hint: 'Beginner-friendly Cinnamon/MATE/Xfce desktop' },
  { id: 'popos', label: 'Pop!_OS 24.04', url: 'https://pop.system76.com/', os: 'linux', category: 'beginner', common: false, hint: 'System76\'s Ubuntu-based desktop — great NVIDIA support' },
  { id: 'zorin', label: 'Zorin OS 17', url: 'https://zorin.com/os/download/', os: 'linux', category: 'beginner', common: false, hint: 'Windows-like layout — easy transition' },
  { id: 'elementary', label: 'elementary OS 8', url: 'https://elementary.io/', os: 'linux', category: 'beginner', common: false, hint: 'macOS-like design with curated app store' },
  { id: 'mxlinux', label: 'MX Linux 23', url: 'https://mxlinux.org/download-links/', os: 'linux', category: 'beginner', common: false, hint: 'Debian-based with Xfce — fast and stable' },

  // ── Server / Hypervisor ──
  { id: 'proxmox', label: 'Proxmox VE', url: 'https://www.proxmox.com/en/downloads', os: 'linux', category: 'server', common: true, hint: 'Open-source hypervisor — KVM + LXC' },
  { id: 'truenas', label: 'TrueNAS SCALE', url: 'https://www.truenas.com/download-truenas-scale/', os: 'linux', category: 'server', common: false, hint: 'Linux-based NAS with ZFS — apps and VMs' },
  { id: 'opnsense', label: 'OPNsense', url: 'https://opnsense.org/download/', os: 'linux', category: 'server', common: false, hint: 'Open-source firewall and router' },
  { id: 'opensuse-leap', label: 'openSUSE Leap 15.6', url: 'https://get.opensuse.org/leap/', os: 'linux', category: 'server', common: false, hint: 'Stable enterprise-grade desktop and server' },
  { id: 'opensuse-tw', label: 'openSUSE Tumbleweed', url: 'https://get.opensuse.org/tumbleweed/', os: 'linux', category: 'server', common: false, hint: 'Rolling release — always current' },

  // ── Security / Privacy ──
  { id: 'kali', label: 'Kali Linux', url: 'https://www.kali.org/get-kali/#kali-installer-images', os: 'linux', category: 'security', common: false, hint: 'Penetration testing and security auditing' },
  { id: 'tails', label: 'Tails', url: 'https://tails.net/install/', os: 'linux', category: 'security', common: false, hint: 'Privacy-focused — routes all traffic through Tor' },
  { id: 'parrot', label: 'Parrot OS', url: 'https://parrotsec.org/download/', os: 'linux', category: 'security', common: false, hint: 'Security and development — Debian-based' },

  // ── Other ──
  { id: 'nixos', label: 'NixOS', url: 'https://nixos.org/download/', os: 'linux', category: 'other', common: false, hint: 'Declarative configuration — reproducible builds' },
  { id: 'void', label: 'Void Linux', url: 'https://voidlinux.org/download/', os: 'linux', category: 'other', common: false, hint: 'Independent rolling release with runit' },
  { id: 'gentoo', label: 'Gentoo', url: 'https://www.gentoo.org/downloads/', os: 'linux', category: 'other', common: false, hint: 'Source-based — compile everything for your hardware' },
  { id: 'slackware', label: 'Slackware 15', url: 'https://www.slackware.com/getslack/', os: 'linux', category: 'other', common: false, hint: 'Oldest active distro — simple and stable' },
];

export const RPI_MODELS = [
  { id: 'pi5', label: 'Raspberry Pi 5', arch: ['arm64'], generation: 5 },
  { id: 'pi500', label: 'Raspberry Pi 500', arch: ['arm64'], generation: 5 },
  { id: 'cm5', label: 'Compute Module 5', arch: ['arm64'], generation: 5 },
  { id: 'pi4', label: 'Raspberry Pi 4', arch: ['arm64', 'armhf'], generation: 4 },
  { id: 'pi400', label: 'Raspberry Pi 400', arch: ['arm64', 'armhf'], generation: 4 },
  { id: 'cm4', label: 'Compute Module 4', arch: ['arm64', 'armhf'], generation: 4 },
  { id: 'pi3', label: 'Raspberry Pi 3', arch: ['arm64', 'armhf'], generation: 3 },
  { id: 'pi3+', label: 'Raspberry Pi 3+', arch: ['arm64', 'armhf'], generation: 3 },
  { id: 'zero2w', label: 'Pi Zero 2 W', arch: ['arm64', 'armhf'], generation: 3 },
  { id: 'zero', label: 'Pi Zero', arch: ['armhf'], generation: 1 },
  { id: 'zerow', label: 'Pi Zero W', arch: ['armhf'], generation: 1 },
  { id: 'pi2', label: 'Raspberry Pi 2', arch: ['armhf'], generation: 2 },
  { id: 'pi1', label: 'Raspberry Pi 1', arch: ['armhf'], generation: 1 },
];

export const RPI_WIFI_COUNTRIES = [
  'US', 'GB', 'DE', 'FR', 'IT', 'ES', 'NL', 'BE', 'AT', 'CH', 'SE', 'NO', 'DK', 'FI',
  'PT', 'IE', 'PL', 'CZ', 'HU', 'RO', 'GR', 'HR', 'SK', 'SI', 'BG', 'LT', 'LV', 'EE',
  'AU', 'NZ', 'CA', 'BR', 'MX', 'AR', 'CL', 'CO', 'JP', 'KR', 'CN', 'TW', 'HK', 'SG',
  'IN', 'IL', 'ZA', 'TR', 'RU', 'UA',
];

export const RPI_TIMEZONES = [
  'America/New_York', 'America/Chicago', 'America/Denver', 'America/Los_Angeles',
  'America/Toronto', 'America/Vancouver', 'America/Sao_Paulo', 'America/Argentina/Buenos_Aires',
  'Europe/London', 'Europe/Paris', 'Europe/Berlin', 'Europe/Rome', 'Europe/Madrid',
  'Europe/Amsterdam', 'Europe/Zurich', 'Europe/Stockholm', 'Europe/Oslo', 'Europe/Helsinki',
  'Europe/Warsaw', 'Europe/Prague', 'Europe/Budapest', 'Europe/Bucharest', 'Europe/Athens',
  'Europe/Moscow', 'Europe/Istanbul',
  'Asia/Tokyo', 'Asia/Seoul', 'Asia/Shanghai', 'Asia/Hong_Kong', 'Asia/Singapore',
  'Asia/Kolkata', 'Asia/Jerusalem', 'Asia/Dubai',
  'Australia/Sydney', 'Australia/Melbourne', 'Australia/Perth',
  'Pacific/Auckland',
  'Africa/Johannesburg', 'Africa/Cairo',
  'UTC',
];

export const RPI_KEYBOARD_LAYOUTS = [
  { id: 'us', label: 'US English' },
  { id: 'gb', label: 'UK English' },
  { id: 'de', label: 'German' },
  { id: 'fr', label: 'French' },
  { id: 'es', label: 'Spanish' },
  { id: 'it', label: 'Italian' },
  { id: 'pt', label: 'Portuguese' },
  { id: 'nl', label: 'Dutch' },
  { id: 'se', label: 'Swedish' },
  { id: 'no', label: 'Norwegian' },
  { id: 'dk', label: 'Danish' },
  { id: 'fi', label: 'Finnish' },
  { id: 'ch', label: 'Swiss' },
  { id: 'jp', label: 'Japanese' },
  { id: 'kr', label: 'Korean' },
  { id: 'br', label: 'Brazilian Portuguese' },
  { id: 'ru', label: 'Russian' },
  { id: 'pl', label: 'Polish' },
  { id: 'cz', label: 'Czech' },
  { id: 'hu', label: 'Hungarian' },
];

export const WINDOWS_LOCALES = [
  { id: 'en-US', label: 'English (US)' },
  { id: 'en-GB', label: 'English (UK)' },
  { id: 'de-DE', label: 'German' },
  { id: 'fr-FR', label: 'French' },
  { id: 'es-ES', label: 'Spanish' },
  { id: 'it-IT', label: 'Italian' },
  { id: 'pt-BR', label: 'Portuguese (Brazil)' },
  { id: 'ja-JP', label: 'Japanese' },
  { id: 'ko-KR', label: 'Korean' },
  { id: 'zh-CN', label: 'Chinese (Simplified)' },
  { id: 'zh-TW', label: 'Chinese (Traditional)' },
  { id: 'nl-NL', label: 'Dutch' },
  { id: 'pl-PL', label: 'Polish' },
  { id: 'ru-RU', label: 'Russian' },
  { id: 'sv-SE', label: 'Swedish' },
];

export const TARGET_PRESETS = [
  { id: 'usb', label: 'USB device', icon: 'usb', hint: 'Write directly to a USB drive', mode: 'device' },
  { id: 'sd', label: 'SD card', icon: 'sd', hint: 'Write directly to an SD card (RPi)', mode: 'device' },
  { id: 'desktop', label: '~/Desktop', icon: 'folder', hint: 'Save image file to Desktop', path: '~/Desktop/', mode: 'file' },
  { id: 'downloads', label: '~/Downloads', icon: 'folder', hint: 'Save image file to Downloads', path: '~/Downloads/', mode: 'file' },
  { id: 'tmp', label: '/tmp', icon: 'folder', hint: 'Temporary — lost on reboot', path: '/tmp/', mode: 'file' },
  { id: 'custom', label: 'Custom path', icon: 'edit', hint: 'Type any device or file path', mode: 'custom' },
];

export const IMAGE_FORMATS = [
  { id: '', label: 'None (direct write)', hint: 'Write ISO directly to device' },
  { id: 'raw', label: 'raw / .img', hint: 'Bit-for-bit disk image' },
  { id: 'vhd', label: 'VHD', hint: 'Hyper-V Gen 1, VirtualBox' },
  { id: 'vmdk', label: 'VMDK', hint: 'VMware Workstation / Fusion' },
  { id: 'qcow2', label: 'QCOW2', hint: 'QEMU, Proxmox, UTM' },
  { id: 'vhdx', label: 'VHDX', hint: 'Hyper-V Gen 2 (requires qemu-img)' },
];

export function createConfigState() {
  let source = $state({ path: '', scanning: false, scannedFiles: [] });
  let isoInfo = $state(null);
  let workflow = $state('auto');
  let target = $state({ path: '', mode: 'device', preset: null });
  let options = $state({
    scheme: 'gpt',
    win11_bypass: false,
    ms2023_bootloaders: false,
    force: false,
  });
  let rpiConfig = $state({
    enabled: false,
    hostname: 'raspberrypi',
    ssh_enabled: false,
    ssh_auth: 'password',
    ssh_key: '',
    username: 'pi',
    password: '',
    wifi_enabled: false,
    wifi_ssid: '',
    wifi_password: '',
    wifi_country: 'US',
    timezone: 'UTC',
    keyboard_layout: 'us',
    locale: 'en_US.UTF-8',
    i2c: false,
    spi: false,
    serial: false,
    camera: false,
    one_wire: false,
    passwordless_sudo: false,
    init_format: 'auto',
  });
  let windowsConfig = $state({
    unattended: false,
    username: '',
    password: '',
    computer_name: '',
    timezone: 'UTC',
    locale: 'en-US',
    skip_oobe: false,
  });
  let advanced = $state({
    format: null,
    size_gb: null,
    showAdvanced: false,
  });
  let output = $state({
    dryRun: true,
    verbose: true,
    filename: 'avvio.toml',
  });
  let devices = $state([]);

  return {
    get source() { return source; },
    set source(v) { source = v; },
    get isoInfo() { return isoInfo; },
    set isoInfo(v) { isoInfo = v; },
    get workflow() { return workflow; },
    set workflow(v) { workflow = v; },
    get target() { return target; },
    set target(v) { target = v; },
    get options() { return options; },
    set options(v) { options = v; },
    get rpiConfig() { return rpiConfig; },
    set rpiConfig(v) { rpiConfig = v; },
    get windowsConfig() { return windowsConfig; },
    set windowsConfig(v) { windowsConfig = v; },
    get advanced() { return advanced; },
    set advanced(v) { advanced = v; },
    get output() { return output; },
    set output(v) { output = v; },
    get devices() { return devices; },
    set devices(v) { devices = v; },
  };
}
