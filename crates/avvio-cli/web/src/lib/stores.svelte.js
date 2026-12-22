export const DOWNLOAD_SOURCES = [
  { id: 'win11', label: 'Windows 11', edition: 'win11', lang: 'English', arch: 'x64', os: 'windows', hint: 'Most common — avvio can download this directly' },
  { id: 'win11arm', label: 'Windows 11 ARM', edition: 'win11', lang: 'English', arch: 'arm64', os: 'windows', hint: 'For Apple Silicon VMs or ARM devices' },
  { id: 'winserver2025', label: 'Windows Server 2025', edition: 'server2025', lang: 'English', arch: 'x64', os: 'windows', hint: 'Server edition — avvio can download this' },
  { id: 'ubuntu', label: 'Ubuntu 24.04 LTS', url: 'https://releases.ubuntu.com/24.04/', os: 'linux', hint: 'Most popular Linux desktop' },
  { id: 'debian', label: 'Debian 12', url: 'https://www.debian.org/distinfo', os: 'linux', hint: 'Stable server and desktop' },
  { id: 'fedora', label: 'Fedora 41', url: 'https://fedoraproject.org/workstation/download', os: 'linux', hint: 'Cutting-edge Linux desktop' },
  { id: 'proxmox', label: 'Proxmox VE', url: 'https://www.proxmox.com/en/downloads', os: 'linux', hint: 'Open-source hypervisor' },
  { id: 'almalinux', label: 'AlmaLinux 10', url: 'https://almalinux.org/get-almalinux/', os: 'linux', hint: 'RHEL-compatible enterprise' },
  { id: 'mint', label: 'Linux Mint 22', url: 'https://www.linuxmint.com/download.php', os: 'linux', hint: 'Beginner-friendly desktop' },
];

export const TARGET_PRESETS = [
  { id: 'usb', label: 'USB device', icon: 'usb', hint: 'Write directly to a USB drive', mode: 'device' },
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
    get advanced() { return advanced; },
    set advanced(v) { advanced = v; },
    get output() { return output; },
    set output(v) { output = v; },
    get devices() { return devices; },
    set devices(v) { devices = v; },
  };
}
