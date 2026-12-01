// Build-time configuration, read from environment variables.
//
//   BASE_PATH    URL path the site is served under. Default "/copperwick-site/" (GitHub Pages
//                project site); "/" for `npm run dev` or a custom domain.
//   SITE_ORIGIN  Scheme + host used for canonical URLs, the sitemap and Open Graph tags.
//                Default "https://nearbycoder.github.io".
//   SERVICE_URL  Base URL of the license service (checkout, license lookup, recovery).
//                Empty by default: the checkout pages then show "Checkout isn't open yet".
//   OUT_DIR      Where to write the build (default dist/). Used by the e2e test.

import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const SITE_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

export const PORTS = {
  dev: 4620,
  preview: 4621,
  mockService: 4622,
  chrome: 4625,
  lighthouseChrome: 4626,
};

export function normalizeBase(value) {
  let base = String(value ?? '').trim();
  if (!base) return '/';
  if (/^[a-z]+:\/\//i.test(base)) base = new URL(base).pathname;
  if (!base.startsWith('/')) base = `/${base}`;
  if (!base.endsWith('/')) base = `${base}/`;
  return base.replace(/\/{2,}/g, '/');
}

function normalizeServiceUrl(value) {
  const raw = String(value ?? '').trim();
  if (!raw) return '';
  let url;
  try {
    url = new URL(raw);
  } catch {
    throw new Error(`SERVICE_URL must be an absolute http(s) URL, got "${raw}"`);
  }
  if (!/^https?:$/.test(url.protocol)) {
    throw new Error(`SERVICE_URL must use http or https, got "${raw}"`);
  }
  return url.href.replace(/\/+$/, '');
}

export function loadConfig(overrides = {}) {
  const env = process.env;
  const dev = Boolean(overrides.dev);
  const basePath = normalizeBase(overrides.basePath ?? env.BASE_PATH ?? (dev ? '/' : '/copperwick-site/'));
  const siteOrigin = String(overrides.siteOrigin ?? env.SITE_ORIGIN ?? 'https://nearbycoder.github.io').replace(/\/+$/, '');
  const serviceUrl = normalizeServiceUrl(overrides.serviceUrl ?? env.SERVICE_URL ?? '');
  return {
    dev,
    basePath,
    siteOrigin,
    siteUrl: `${siteOrigin}${basePath}`,
    serviceUrl,
    serviceOrigin: serviceUrl ? new URL(serviceUrl).origin : '',
    siteDir: SITE_DIR,
    srcDir: path.join(SITE_DIR, 'src'),
    dataDir: path.join(SITE_DIR, 'data'),
    outDir: overrides.outDir ?? (env.OUT_DIR ? path.resolve(env.OUT_DIR) : path.join(SITE_DIR, 'dist')),
    cacheDir: path.join(SITE_DIR, '.cache'),
  };
}
