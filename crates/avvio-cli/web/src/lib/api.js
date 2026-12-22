const BASE = '';

export async function fetchDevices() {
  const res = await fetch(`${BASE}/api/devices`);
  return res.json();
}

export async function fetchIsoInfo(path) {
  const res = await fetch(`${BASE}/api/info?path=${encodeURIComponent(path)}`);
  if (!res.ok) return null;
  return res.json();
}

export async function scanDownloads(dir) {
  const res = await fetch(`${BASE}/api/scan?dir=${encodeURIComponent(dir || '')}`);
  if (!res.ok) return [];
  return res.json();
}
