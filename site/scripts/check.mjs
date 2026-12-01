#!/usr/bin/env node
// npm run check — static checks on the built site in dist/ (run `npm run build` first):
//   • every internal link, image, script, font and media URL resolves to a file
//   • every page has one <h1>, a <title>, a meta description, a canonical URL and lang
//   • no duplicate ids; JSON-LD parses; no third-party URLs in markup
//   • WCAG AA contrast for the text/background token pairs in both themes

import fs from 'node:fs';
import path from 'node:path';

import { loadConfig, SITE_DIR } from './lib/config.mjs';

const config = loadConfig();
const dist = config.outDir;
const problems = [];
const warn = (msg) => problems.push(msg);

const htmlFiles = [];
(function walk(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full);
    else if (entry.name.endsWith('.html')) htmlFiles.push(full);
  }
})(dist);
if (!htmlFiles.length) {
  console.error('dist/ has no HTML. Run `npm run build` first.');
  process.exit(1);
}

const base = /data-base="([^"]*)"/.exec(fs.readFileSync(path.join(dist, 'index.html'), 'utf8'))[1];

function resolveInternal(url) {
  const clean = url.split('#')[0].split('?')[0];
  if (!clean) return true;
  if (!clean.startsWith(base)) return false;
  let rel = decodeURIComponent(clean.slice(base.length));
  let file = path.join(dist, rel);
  if (rel === '' || rel.endsWith('/')) file = path.join(file, 'index.html');
  return fs.existsSync(file);
}

const ALLOWED_EXTERNAL = /^(https:\/\/(github\.com|docs\.github\.com|huggingface\.co|stripe\.com|nearbycoder\.github\.io)\/|mailto:|copperwick:)/;

for (const file of htmlFiles) {
  const rel = path.relative(dist, file);
  const html = fs.readFileSync(file, 'utf8');
  const urls = new Set();
  for (const m of html.matchAll(/\s(?:href|src)="([^"]+)"/g)) urls.add(m[1]);
  for (const m of html.matchAll(/\s(?:srcset|imagesrcset)="([^"]+)"/g)) {
    for (const part of m[1].split(',')) urls.add(part.trim().split(/\s+/)[0]);
  }
  for (const url of urls) {
    const decoded = url.replace(/&amp;/g, '&');
    if (decoded.startsWith('#')) {
      const id = decoded.slice(1);
      if (id && !html.includes(`id="${id}"`)) warn(`${rel}: in-page link to missing #${id}`);
      continue;
    }
    if (/^[a-z]+:/i.test(decoded)) {
      if (!ALLOWED_EXTERNAL.test(decoded)) warn(`${rel}: unexpected external URL ${decoded}`);
      continue;
    }
    if (!resolveInternal(decoded)) warn(`${rel}: broken internal URL ${decoded}`);
  }
  // Third-party resources would show up as src/href on script, link, img, iframe, video, source.
  for (const m of html.matchAll(/<(script|link|img|iframe|video|source)\b[^>]*\s(?:src|href)="(https?:[^"]+)"/g)) {
    if (!(m[1] === 'link' && /rel="canonical"/.test(m[0]))) warn(`${rel}: <${m[1]}> loads ${m[2]}`);
  }
  const h1 = (html.match(/<h1[\s>]/g) ?? []).length;
  if (h1 !== 1) warn(`${rel}: ${h1} <h1> elements`);
  if (!/<title>[^<]{10,}<\/title>/.test(html)) warn(`${rel}: missing or short <title>`);
  if (!/<meta name="description" content="[^"]{50,}"/.test(html)) warn(`${rel}: missing or short meta description`);
  if (!/<link rel="canonical" href="https?:\/\/[^"]+"/.test(html)) warn(`${rel}: missing canonical`);
  if (!/<html lang="en"/.test(html)) warn(`${rel}: missing lang`);
  const ids = [...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);
  const dupes = ids.filter((id, i) => ids.indexOf(id) !== i);
  if (dupes.length) warn(`${rel}: duplicate ids ${[...new Set(dupes)].join(', ')}`);
  for (const m of html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)) {
    try {
      JSON.parse(m[1]);
    } catch (error) {
      warn(`${rel}: JSON-LD does not parse (${error.message})`);
    }
  }
  if (/\{\{asset:/.test(html)) warn(`${rel}: unreplaced asset placeholder`);
}

for (const file of ['sitemap.xml', 'robots.txt', 'site.webmanifest', 'favicon.svg', '404.html']) {
  if (!fs.existsSync(path.join(dist, file))) warn(`missing ${file}`);
}

// ---------- Contrast ----------
const lin = (c) => {
  const v = c / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
};
const lum = (hex) => {
  const n = parseInt(hex.slice(1), 16);
  return 0.2126 * lin(n >> 16) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255);
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};
const tokensCss = fs.readFileSync(path.join(SITE_DIR, 'src/styles/tokens.css'), 'utf8');
const readTokens = (css) => Object.fromEntries([...css.matchAll(/--([a-z0-9-]+):\s*(#[0-9a-f]{6})\s*;/gi)].map((m) => [m[1], m[2].toLowerCase()]));
const darkStart = tokensCss.indexOf('@dark');
const light = readTokens(tokensCss.slice(0, darkStart));
const dark = { ...light, ...readTokens(tokensCss.slice(darkStart)) };
const TEXT = ['text', 'text-2', 'text-3', 'accent-text', 'sage-text', 'rose-text', 'blue-text', 'danger', 'success'];
const SURFACES = ['bg', 'bg-raised', 'bg-sunken', 'receipt'];
let checked = 0;
for (const [name, t] of [['light', light], ['dark', dark]]) {
  for (const fg of TEXT) {
    for (const bg of SURFACES) {
      checked += 1;
      const r = ratio(t[fg], t[bg]);
      if (r < 4.5) warn(`contrast (${name}): --${fg} on --${bg} is ${r.toFixed(2)}:1 (needs 4.5)`);
    }
  }
  for (const [fg, bg] of [['btn-text', 'btn-bg'], ['btn-text', 'btn-bg-hover'], ['band-text', 'band-bg'], ['band-text-2', 'band-bg'], ['band-accent', 'band-bg'], ['text', 'copper-pale'], ['text', 'rose-pale']]) {
    checked += 1;
    const r = ratio(t[fg], t[bg]);
    if (r < 4.5) warn(`contrast (${name}): --${fg} on --${bg} is ${r.toFixed(2)}:1 (needs 4.5)`);
  }
  for (const bg of SURFACES) {
    checked += 1;
    const r = ratio(t.focus, t[bg]);
    if (r < 3) warn(`contrast (${name}): focus ring on --${bg} is ${r.toFixed(2)}:1 (needs 3)`);
  }
}

console.log(`Checked ${htmlFiles.length} pages and ${checked} colour pairs.`);
if (problems.length) {
  for (const p of problems) console.log(`  ✗ ${p}`);
  process.exit(1);
}
console.log('  ✓ no problems found');
