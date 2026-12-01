#!/usr/bin/env node
// npm run placeholders — creates clearly labelled stand-ins for the product media in src/media/
// (same names and 1600×1000 size as the real captures), so the layout is final before the real
// files exist. It never overwrites a real capture: a file is only (re)written when it is missing or
// still matches a hash in src/media/placeholders.json. Requires Chrome; the video also needs ffmpeg.

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { launchChrome } from './lib/chrome.mjs';
import { SITE_DIR } from './lib/config.mjs';
import { sha256 } from './lib/media.mjs';

const mediaDir = path.join(SITE_DIR, 'src/media');
const listFile = path.join(mediaDir, 'placeholders.json');
const tmpDir = path.join(SITE_DIR, '.cache/placeholders');
fs.mkdirSync(tmpDir, { recursive: true });
const fontsDir = pathToFileURL(path.join(SITE_DIR, 'src/fonts')).href;

const known = fs.existsSync(listFile) ? JSON.parse(fs.readFileSync(listFile, 'utf8')).files ?? {} : {};
const force = process.argv.includes('--force');

function writable(name) {
  const file = path.join(mediaDir, name);
  if (!fs.existsSync(file)) return true;
  if (known[name] && known[name] === sha256(fs.readFileSync(file))) return true;
  if (force) return true;
  console.log(`skip ${name}: looks like a real capture (not in placeholders.json)`);
  return false;
}

const palettes = {
  light: { bg: '#f6f0e4', panel: '#fdfaf4', side: '#eee5d3', line: '#e0d3bc', ink: '#2a2520', ink2: '#6a5e52', accent: '#b4643a', soft: '#ecd2bb', blue: '#2f6cb0', sage: '#7f9c82' },
  dark: { bg: '#1b1714', panel: '#25201b', side: '#14110e', line: '#3a312a', ink: '#f2e9da', ink2: '#b5a693', accent: '#d08a57', soft: '#4a3426', blue: '#4a8ad6', sage: '#8fae92' },
};

function bars(n, p, seed = 1) {
  let out = '';
  for (let i = 0; i < n; i++) {
    const w = 30 + ((i * 37 + seed * 13) % 60);
    out += `<div class="row"><span class="chip"></span><span class="bar" style="width:${w}%;background:${i % 3 === 0 ? p.accent : p.soft}"></span><span class="num"></span></div>`;
  }
  return out;
}

function content(kind, p) {
  switch (kind) {
    case 'import':
      return `<div class="card wide"><div class="h"></div>${Array.from({ length: 9 }, (_, i) => `<div class="tr${i === 0 ? ' th' : ''}">${'<span></span>'.repeat(5)}</div>`).join('')}</div>`;
    case 'budget':
      return `<div class="card wide"><div class="h"></div>${bars(8, p, 3)}</div>`;
    case 'ask':
      return `<div class="card wide"><div class="bubble q"></div><div class="bubble a"></div><div class="code">${'<span></span>'.repeat(6)}</div>${bars(4, p, 5)}</div>`;
    case 'reports':
      return `<div class="grid3"><div class="card"><div class="h"></div><svg viewBox="0 0 200 90"><path d="M0 60 C30 20 50 70 80 40 S130 30 160 50 200 20 200 20" fill="none" stroke="${p.accent}" stroke-width="4"/></svg></div><div class="card"><div class="h"></div><div class="cols">${[50, 70, 40, 80, 60, 75].map((h, i) => `<i style="height:${h}%;background:${i % 2 ? p.blue : p.accent}"></i>`).join('')}</div></div><div class="card"><div class="h"></div>${bars(4, p, 7)}</div></div>`;
    default:
      return `<div class="grid3"><div class="card"><div class="h"></div><div class="big"></div></div><div class="card"><div class="h"></div><div class="big"></div></div><div class="card"><div class="h"></div><div class="big"></div></div></div><div class="card wide">${bars(5, p, 2)}</div>`;
  }
}

function html({ kind, theme, title, file, note }) {
  const p = palettes[theme];
  return `<!doctype html><meta charset="utf-8"><style>
@font-face{font-family:Fraunces;src:url(${fontsDir}/fraunces-soft.woff2);font-weight:300 800}
@font-face{font-family:Inter;src:url(${fontsDir}/inter.woff2);font-weight:100 900}
@font-face{font-family:Plex;src:url(${fontsDir}/plex-mono-600.woff2);font-weight:600}
*{box-sizing:border-box;margin:0}
html,body{width:1600px;height:1000px;overflow:hidden;background:${p.bg};font-family:Inter;color:${p.ink}}
.app{display:grid;grid-template-columns:280px 1fr;height:100%}
.side{background:${p.side};border-right:2px solid ${p.line};padding:40px 28px}
.side .logo{width:44px;height:44px;border-radius:50%;background:${p.accent};margin-bottom:40px}
.side i{display:block;height:18px;border-radius:9px;background:${p.line};margin:0 0 26px;width:80%}
.side i:nth-child(3){background:${p.soft};width:70%}
.main{padding:48px 56px;display:grid;gap:28px;align-content:start;opacity:.55}
.top{display:flex;justify-content:space-between;align-items:center}
.top b{display:block;width:360px;height:34px;border-radius:8px;background:${p.line}}
.top span{display:block;width:180px;height:44px;border-radius:22px;background:${p.accent}}
.card{background:${p.panel};border:2px solid ${p.line};border-radius:18px;padding:28px}
.h{height:20px;width:40%;border-radius:10px;background:${p.line};margin-bottom:24px}
.grid3{display:grid;grid-template-columns:repeat(3,1fr);gap:24px}
.big{height:56px;width:70%;border-radius:12px;background:${p.soft}}
.row{display:grid;grid-template-columns:120px 1fr 90px;gap:20px;align-items:center;margin:16px 0}
.row .chip,.row .num{height:16px;border-radius:8px;background:${p.line}}
.row .bar{height:16px;border-radius:8px}
.tr{display:grid;grid-template-columns:1fr 2fr 1fr 1fr 1fr;gap:18px;padding:14px 0;border-bottom:2px solid ${p.line}}
.tr span{height:14px;border-radius:7px;background:${p.line}}.th span{background:${p.soft}}
.bubble{height:64px;border-radius:20px;margin:0 0 18px;background:${p.soft};width:60%}.bubble.q{margin-left:auto;width:50%}
.code{background:${p.bg};border-radius:12px;padding:18px;margin-bottom:18px}.code span{display:block;height:12px;border-radius:6px;background:${p.line};margin:10px 0;width:70%}
.cols{height:150px;display:flex;align-items:flex-end;gap:12px}.cols i{flex:1;border-radius:6px 6px 0 0}
svg{width:100%;height:150px}
.label{position:absolute;inset:0;display:grid;place-items:center;text-align:center}
.tag{background:${theme === 'dark' ? 'rgba(16,13,11,.86)' : 'rgba(253,250,244,.9)'};border:4px dashed ${p.accent};border-radius:28px;padding:48px 72px;box-shadow:0 30px 80px rgba(0,0,0,.18)}
.stamp{display:inline-block;color:${theme === 'dark' ? '#e9846c' : '#a9432f'};border:6px solid currentColor;border-radius:16px;padding:10px 28px 6px;font-family:Fraunces;font-weight:700;font-size:64px;letter-spacing:.1em;transform:rotate(-4deg);margin-bottom:28px}
.t{font-family:Fraunces;font-weight:560;font-size:54px;letter-spacing:-.02em}
.f{font-family:Plex;font-size:30px;margin-top:14px;color:${p.ink2}}
.n{font-size:24px;margin-top:18px;color:${p.ink2}}
</style><body><div class="app"><aside class="side"><div class="logo"></div><i></i><i></i><i></i><i></i><i></i><i></i></aside>
<main class="main"><div class="top"><b></b><span></span></div>${content(kind, p)}</main></div>
<div class="label"><div class="tag"><div class="stamp">PLACEHOLDER</div><p class="t">${title}</p><p class="f">${file} · 1600×1000</p><p class="n">${note}</p></div></div></body>`;
}

const stills = [
  { file: 'screen-overview-light.png', kind: 'overview', theme: 'light', title: 'Overview (light mode)' },
  { file: 'screen-overview-dark.png', kind: 'overview', theme: 'dark', title: 'Overview (dark mode)' },
  { file: 'screen-import.png', kind: 'import', theme: 'light', title: 'Import wizard' },
  { file: 'screen-budget.png', kind: 'budget', theme: 'light', title: 'Budgets' },
  { file: 'screen-ask.png', kind: 'ask', theme: 'light', title: 'Ask in plain English' },
  { file: 'screen-reports.png', kind: 'reports', theme: 'light', title: 'Reports' },
  { file: 'hero-poster.png', kind: 'overview', theme: 'light', title: 'Hero video poster (first frame)' },
];
const frames = [
  { kind: 'overview', title: 'Hero demo video · scene 1 of 4' },
  { kind: 'import', title: 'Hero demo video · scene 2 of 4' },
  { kind: 'budget', title: 'Hero demo video · scene 3 of 4' },
  { kind: 'ask', title: 'Hero demo video · scene 4 of 4' },
];

const written = { ...known };
const chrome = await launchChrome();
try {
  const page = await chrome.newPage();
  await page.viewport(1600, 1000);
  const render = async (spec, out) => {
    const file = path.join(tmpDir, `${path.basename(out)}.html`);
    fs.writeFileSync(file, html(spec));
    await page.goto(pathToFileURL(file).href, { settle: 150 });
    await page.screenshot(out, { clip: { x: 0, y: 0, width: 1600, height: 1000 } });
  };
  for (const still of stills) {
    if (!writable(still.file)) continue;
    const out = path.join(mediaDir, still.file);
    await render({ ...still, note: 'Replace with a real capture from the Copperwick app.' }, out);
    written[still.file] = sha256(fs.readFileSync(out));
    console.log(`src/media/${still.file}`);
  }

  const wantVideo = ['hero.mp4', 'hero.webm'].filter(writable);
  if (wantVideo.length) {
    const framePaths = [];
    for (const [i, frame] of frames.entries()) {
      const out = path.join(tmpDir, `frame-${i}.png`);
      await render({ ...frame, theme: 'light', file: 'hero.mp4 / hero.webm', note: 'Replace with a 10–15 s muted capture of the real app.' }, out);
      framePaths.push(out);
    }
    // Four 3-second scenes with 0.6 s cross-fades, looping back to the first scene: ~12 s.
    const inputs = framePaths.concat(framePaths[0]).flatMap((f) => ['-loop', '1', '-t', '3.6', '-i', f]);
    const fades = [];
    let last = '[0:v]';
    for (let i = 1; i <= 4; i++) {
      const out = i === 4 ? '[v]' : `[x${i}]`;
      fades.push(`${last}[${i}:v]xfade=transition=fade:duration=0.6:offset=${(3 * i).toFixed(1)}${out}`);
      last = out;
    }
    const filter = `${fades.join(';')};[v]trim=duration=12,format=yuv420p,fps=24[out]`;
    const encode = (out, codecArgs) => {
      const r = spawnSync('ffmpeg', ['-y', '-hide_banner', '-loglevel', 'error', ...inputs, '-filter_complex', filter, '-map', '[out]', '-an', ...codecArgs, out], { encoding: 'utf8' });
      if (r.status !== 0) throw new Error(`ffmpeg failed: ${r.stderr || r.error?.message}`);
    };
    if (wantVideo.includes('hero.mp4')) {
      encode(path.join(mediaDir, 'hero.mp4'), ['-c:v', 'libx264', '-preset', 'slow', '-crf', '30', '-pix_fmt', 'yuv420p', '-movflags', '+faststart']);
      written['hero.mp4'] = sha256(fs.readFileSync(path.join(mediaDir, 'hero.mp4')));
      console.log('src/media/hero.mp4');
    }
    if (wantVideo.includes('hero.webm')) {
      encode(path.join(mediaDir, 'hero.webm'), ['-c:v', 'libvpx-vp9', '-crf', '42', '-b:v', '0', '-deadline', 'good', '-cpu-used', '4', '-row-mt', '1']);
      written['hero.webm'] = sha256(fs.readFileSync(path.join(mediaDir, 'hero.webm')));
      console.log('src/media/hero.webm');
    }
  }
} finally {
  await chrome.close();
}

fs.writeFileSync(listFile, `${JSON.stringify({
  _note: 'SHA-256 of the generated placeholder media. The build warns while any of these files are unchanged. Replace the files with real captures (same names, 1600×1000) and they stop matching.',
  files: written,
}, null, 2)}\n`);
