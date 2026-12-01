// Small helpers shared by templates.

const ESC = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };

/** Escape text for HTML element content and attribute values. */
export function esc(value) {
  return String(value ?? '').replace(/[&<>"']/g, (c) => ESC[c]);
}

/** Join class names, skipping falsy values. */
export function cx(...names) {
  return names.filter(Boolean).join(' ');
}

/** Human-readable size: 41 943 040 -> "40 MB". */
export function formatBytes(bytes) {
  if (!bytes) return '';
  const units = ['B', 'KB', 'MB', 'GB'];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = value >= 100 || unit === 0 ? 0 : value >= 10 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

/** "2026-12-01" -> "December 1, 2026" (UTC, no locale surprises at build time). */
export function formatDate(iso) {
  const [y, m, d] = String(iso).split('-').map(Number);
  if (!y || !m || !d) return String(iso ?? '');
  const months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October',
    'November', 'December'];
  return `${months[m - 1]} ${d}, ${y}`;
}

export const PLATFORM_NAMES = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

/** Build stable download URLs and per-platform groupings from data/release.json. */
export function releaseInfo(release) {
  const repo = release.repo || 'nearbycoder/copperwick';
  const tag = `v${release.version}`;
  const latestBase = `https://github.com/${repo}/releases/latest/download/`;
  const assets = (release.assets ?? []).map((asset) => ({
    ...asset,
    url: latestBase + encodeURIComponent(asset.name),
    sizeLabel: formatBytes(asset.size),
    platformName: PLATFORM_NAMES[asset.platform] ?? asset.platform,
  }));
  const byPlatform = { macos: [], windows: [], linux: [] };
  for (const asset of assets) (byPlatform[asset.platform] ??= []).push(asset);
  const primary = {};
  for (const [platform, list] of Object.entries(byPlatform)) primary[platform] = list[0] ?? null;
  return {
    version: release.version,
    date: release.date,
    dateLabel: formatDate(release.date),
    prerelease: Boolean(release.prerelease),
    repo,
    tag,
    assets,
    byPlatform,
    primary,
    sourceUrl: `https://github.com/${repo}`,
    issuesUrl: `https://github.com/${repo}/issues`,
    licenseUrl: `https://github.com/${repo}/blob/main/LICENSE`,
    buildingUrl: `https://github.com/${repo}/blob/main/docs/BUILDING.md`,
    checksumsUrl: `${latestBase}SHA256SUMS.txt`,
    releasesUrl: `https://github.com/${repo}/releases`,
    tagUrl: `https://github.com/${repo}/releases/tag/${tag}`,
  };
}
