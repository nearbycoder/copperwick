#!/usr/bin/env node
// npm run og — renders the Open Graph/Twitter images (src/og/*.png, 1200×630) and the PNG icons
// (src/static/*.png) with headless Chrome. The outputs are committed, so the normal build doesn't
// need Chrome. Re-run after changing the brand, headline or price.

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { launchChrome } from './lib/chrome.mjs';
import { SITE_DIR } from './lib/config.mjs';

const fontsDir = pathToFileURL(path.join(SITE_DIR, 'src/fonts')).href;
const favicon = fs.readFileSync(path.join(SITE_DIR, 'src/static/favicon.svg'), 'utf8');
const tmpDir = path.join(SITE_DIR, '.cache/og');
fs.mkdirSync(tmpDir, { recursive: true });

const fonts = `
@font-face{font-family:Fraunces;src:url(${fontsDir}/fraunces-soft.woff2) format("woff2");font-weight:300 800}
@font-face{font-family:Inter;src:url(${fontsDir}/inter.woff2) format("woff2");font-weight:100 900}
@font-face{font-family:Plex;src:url(${fontsDir}/plex-mono-400.woff2) format("woff2");font-weight:400}
@font-face{font-family:Plex;src:url(${fontsDir}/plex-mono-600.woff2) format("woff2");font-weight:600}`;

const base = `${fonts}
*{box-sizing:border-box;margin:0}
html,body{width:1200px;height:630px;overflow:hidden}
body{background:#f6f0e4;color:#2a2520;font-family:Inter,sans-serif;position:relative;
  background-image:linear-gradient(to right,transparent 63px,#d7a79e 63px 65px,transparent 65px 68px,#d7a79e 68px 69px,transparent 69px),
  repeating-linear-gradient(to bottom,transparent 0 41px,rgba(91,113,137,.16) 41px 42px)}
.brand{position:absolute;left:104px;top:64px;display:flex;align-items:center;gap:16px;font-family:Fraunces;font-weight:600;font-size:38px;letter-spacing:-.02em}
.brand svg{width:56px;height:56px}
h1{position:absolute;left:104px;top:170px;width:640px;font-family:Fraunces;font-weight:540;font-size:84px;line-height:.98;letter-spacing:-.03em}
h1 em{font-style:normal;color:#94502b}
.sub{position:absolute;left:104px;top:392px;width:640px;font-size:27px;line-height:1.38;color:#574c42}
.chips{position:absolute;left:104px;bottom:52px;display:flex;gap:12px}
.chip{font-family:Plex;font-weight:600;font-size:21px;letter-spacing:.02em;padding:8px 18px;border:2px solid #c9b799;border-radius:999px;background:#fdfaf4;color:#574c42}
.receipt-wrap{position:absolute;right:84px;top:84px;width:330px;transform:rotate(3deg);filter:drop-shadow(0 2px 2px rgba(52,34,18,.1)) drop-shadow(0 18px 30px rgba(52,34,18,.2))}
.receipt{--zz:9px;background:#fffdf8;padding:36px 30px 40px;font-family:Plex;font-size:19px;line-height:1.6;
  -webkit-mask:conic-gradient(from 135deg at top,#0000,#000 1deg 89deg,#0000 90deg) top/18px 51% repeat-x,conic-gradient(from -45deg at bottom,#0000,#000 1deg 89deg,#0000 90deg) bottom/18px 51% repeat-x}
.rt{font-weight:600;letter-spacing:.12em;text-align:center;font-size:18px}
.rs{text-align:center;color:#6a5e52;font-size:15px}
hr{border:0;border-top:2px dashed #c9b799;margin:16px 0}
.l{display:flex;gap:8px;align-items:baseline}.l span:first-child{white-space:nowrap}.l i{flex:1;border-bottom:2px dotted #c9b799;transform:translateY(-5px)}
.t{font-weight:600;font-size:22px;border-top:2px solid #2a2520;padding-top:10px;margin-top:6px}
s{color:#6a5e52;text-decoration-color:#93483e;text-decoration-thickness:2px}
.stamp{position:absolute;right:-34px;bottom:-58px;transform:rotate(-12deg);color:#a9432f;border:4px solid currentColor;outline:2px solid currentColor;outline-offset:4px;border-radius:12px;padding:8px 16px 6px;font-family:Fraunces;font-weight:700;font-size:34px;letter-spacing:.08em;text-transform:uppercase;line-height:1;text-align:center;background:rgba(255,253,248,.4)}
.stamp small{display:block;font-family:Plex;font-size:13px;letter-spacing:.14em;margin-top:6px}
.glow{position:absolute;right:0;top:0;width:640px;height:630px;background:radial-gradient(closest-side,rgba(214,140,79,.25),transparent)}
`;

const mark = favicon.replace('<svg ', '<svg aria-hidden="true" ');

const line = (a, b) => `<div class="l"><span>${a}</span><i></i><span>${b}</span></div>`;

const cards = {
  'og-home': `<div class="glow"></div>
<div class="brand">${mark}Copperwick</div>
<h1>Your money, <em>kept at home.</em></h1>
<p class="sub">Private, pay-once budgeting for Mac, Windows and Linux. Nothing leaves your computer.</p>
<div class="chips"><span class="chip">macOS</span><span class="chip">Windows</span><span class="chip">Linux</span></div>
<div class="receipt-wrap"><div class="receipt">
  <p class="rt">COPPERWICK</p><p class="rs">Personal license · 1.x</p><hr>
  ${line('Every feature', 'incl.')}${line('1.x updates', 'incl.')}${line('Data uploaded', '0 B')}<hr>
  <div class="l t"><span>Paid once</span><i></i><span>$39</span></div>
</div><div class="stamp">Paid once<small>No subscription</small></div></div>`,
  'og-download': `<div class="glow"></div>
<div class="brand">${mark}Copperwick</div>
<h1>Download <em>Copperwick.</em></h1>
<p class="sub">Free for 14 days, every feature included. No account, no card.</p>
<div class="chips"><span class="chip">macOS</span><span class="chip">Windows</span><span class="chip">Linux</span></div>
<div class="receipt-wrap"><div class="receipt">
  <p class="rt">DOWNLOADS</p><p class="rs">Version 1.x</p><hr>
  ${line('macOS', '.dmg')}${line('Windows', '.exe')}${line('Linux', '.AppImage')}${line('Debian, Ubuntu', '.deb')}<hr>
  <div class="l t"><span>Trial</span><i></i><span>14 days</span></div>
</div></div>`,
  'og-buy': `<div class="glow"></div>
<div class="brand">${mark}Copperwick</div>
<h1>$39 once. <em>Yours to keep.</em></h1>
<p class="sub">Every feature, every 1.x update, on Mac, Windows and Linux. 14-day refund.</p>
<div class="chips"><span class="chip">No subscription</span><span class="chip">No account</span></div>
<div class="receipt-wrap"><div class="receipt">
  <p class="rt">COPPERWICK</p><p class="rs">Launch price</p><hr>
  ${line('Regular', '<s>$59.00</s>')}${line('Launch', '$39.00')}${line('Renewals', '$0.00')}<hr>
  <div class="l t"><span>Total</span><i></i><span>$39.00</span></div>
</div><div class="stamp">Paid once<small>No subscription</small></div></div>`,
};

const icons = [
  { file: 'icon-32.png', size: 32, bg: 'transparent', pad: 0 },
  { file: 'icon-192.png', size: 192, bg: 'transparent', pad: 0 },
  { file: 'icon-512.png', size: 512, bg: 'transparent', pad: 0 },
  { file: 'apple-touch-icon.png', size: 180, bg: '#f6f0e4', pad: 18 },
  { file: 'icon-maskable-512.png', size: 512, bg: '#f6f0e4', pad: 96 },
];

const chrome = await launchChrome();
try {
  const page = await chrome.newPage();
  for (const [name, body] of Object.entries(cards)) {
    const file = path.join(tmpDir, `${name}.html`);
    fs.writeFileSync(file, `<!doctype html><meta charset="utf-8"><style>${base}</style><body>${body}</body>`);
    await page.viewport(1200, 630);
    await page.goto(pathToFileURL(file).href, { settle: 300 });
    await page.screenshot(path.join(SITE_DIR, 'src/og', `${name}.png`), { clip: { x: 0, y: 0, width: 1200, height: 630 } });
    console.log(`src/og/${name}.png`);
  }
  for (const icon of icons) {
    const file = path.join(tmpDir, `${icon.file}.html`);
    const inner = icon.size - icon.pad * 2;
    fs.writeFileSync(file, `<!doctype html><meta charset="utf-8"><style>html,body{margin:0;width:${icon.size}px;height:${icon.size}px;background:${icon.bg};overflow:hidden}svg{display:block;width:${inner}px;height:${inner}px;margin:${icon.pad}px}</style><body>${favicon}</body>`);
    await page.viewport(icon.size, icon.size);
    await page.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
    await page.goto(pathToFileURL(file).href, { settle: 100 });
    await page.screenshot(path.join(SITE_DIR, 'src/static', icon.file), { clip: { x: 0, y: 0, width: icon.size, height: icon.size } });
    console.log(`src/static/${icon.file}`);
  }
} finally {
  await chrome.close();
}
