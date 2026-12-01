#!/usr/bin/env node
// Renders the 1280x640 GitHub social preview image (docs/images/social-preview.png)
// using the real Copperwick Overview screenshot and Copperwick's warm paper-ledger palette.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const outPath = path.join(root, 'docs', 'images', 'social-preview.png');

const chromeCandidates = [
  process.env.CHROME,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/Applications/Chromium.app/Contents/MacOS/Chromium',
  'google-chrome',
  'chromium',
].filter(Boolean);

const chrome = chromeCandidates.find((c) => c.includes('/') ? fs.existsSync(c) : true);
if (!chrome) {
  console.error('Chrome/Chromium not found; skipping social preview generation.');
  process.exit(1);
}

const b64 = (rel) => fs.readFileSync(path.join(root, rel)).toString('base64');
const fraunces = b64('site/src/fonts/fraunces-soft.woff2');
const inter = b64('site/src/fonts/inter.woff2');
const mono = b64('site/src/fonts/plex-mono-600.woff2');
const icon = b64('packaging/icons/icon-1024.png');
const overview = b64('docs/images/overview-light.png');

const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<style>
  @font-face { font-family: 'Fraunces'; src: url(data:font/woff2;base64,${fraunces}) format('woff2'); font-weight: 100 900; }
  @font-face { font-family: 'Inter'; src: url(data:font/woff2;base64,${inter}) format('woff2'); font-weight: 100 900; }
  @font-face { font-family: 'PlexMono'; src: url(data:font/woff2;base64,${mono}) format('woff2'); font-weight: 600; }
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body {
    width: 1280px; height: 640px; overflow: hidden;
    background: #F6F1E7;
    color: #201A15;
    font-family: 'Inter', -apple-system, sans-serif;
    position: relative;
  }
  .ledger-lines {
    position: absolute; inset: 0;
    background-image:
      linear-gradient(to bottom, rgba(164, 92, 46, 0.06) 1px, transparent 1px),
      radial-gradient(circle at 12% 18%, rgba(180, 93, 45, 0.10), transparent 46%),
      radial-gradient(circle at 88% 85%, rgba(71, 114, 79, 0.09), transparent 44%);
    background-size: 100% 32px, 100% 100%, 100% 100%;
  }
  .frame {
    position: relative; z-index: 1;
    width: 100%; height: 100%;
    padding: 44px 52px 62px;
    display: grid;
    grid-template-columns: 452px 1fr;
    gap: 36px;
    align-items: center;
  }
  .left {
    display: flex; flex-direction: column; gap: 22px;
  }
  .brand {
    display: flex; align-items: center; gap: 14px;
  }
  .brand img {
    width: 52px; height: 52px; border-radius: 13px;
    box-shadow: 0 6px 18px rgba(32, 26, 21, 0.14);
  }
  .brand-name {
    font-family: 'Fraunces', Georgia, serif;
    font-size: 32px; font-weight: 650; letter-spacing: -0.02em;
    color: #201A15;
  }
  .pill {
    display: inline-flex; align-items: center; gap: 8px;
    width: fit-content;
    padding: 7px 14px; border-radius: 999px;
    background: #E7EFE8; color: #2F5838;
    border: 1px solid rgba(47, 88, 56, 0.18);
    font-family: 'PlexMono', monospace; font-size: 13px; letter-spacing: 0.02em;
  }
  h1 {
    font-family: 'Fraunces', Georgia, serif;
    font-size: 48px; line-height: 1.08; font-weight: 620;
    letter-spacing: -0.028em; color: #201A15;
  }
  h1 span { color: #A45324; }
  p {
    font-size: 19px; line-height: 1.5; color: #574B40;
  }
  .chips {
    display: flex; flex-wrap: wrap; gap: 10px; margin-top: 6px;
  }
  .chip {
    padding: 7px 13px; border-radius: 8px;
    background: #FFFDF9; border: 1px solid #DFD5C5;
    font-size: 13.5px; font-weight: 500; color: #3B3128;
    box-shadow: 0 1px 2px rgba(32, 26, 21, 0.04);
  }
  .stage {
    position: relative; height: 500px; display: flex; align-items: center; justify-content: flex-end;
  }
  .window {
    width: 100%; max-width: 688px;
    border-radius: 14px;
    overflow: hidden;
    background: #FAF7F2;
    border: 1px solid rgba(32, 26, 21, 0.14);
    box-shadow:
      0 24px 54px rgba(32, 26, 21, 0.17),
      0 6px 16px rgba(32, 26, 21, 0.08);
  }
  .window-bar {
    height: 28px; padding: 0 14px;
    background: #EFE9DD; border-bottom: 1px solid #DFD5C5;
    display: flex; align-items: center; gap: 7px;
  }
  .dot { width: 10px; height: 10px; border-radius: 50%; }
  .dot.r { background: #E36B5E; }
  .dot.y { background: #E6B552; }
  .dot.g { background: #64B46C; }
  .window-bar span {
    margin-left: auto; margin-right: auto;
    font-size: 11.5px; font-weight: 500; color: #6B5D50;
  }
  .window img {
    display: block; width: 100%; height: auto;
  }
  .footer-rule {
    position: absolute; left: 60px; right: 60px; bottom: 26px;
    display: flex; justify-content: space-between; align-items: center;
    font-family: 'PlexMono', monospace; font-size: 12.5px; color: #7C6E60;
    border-top: 1px solid #DFD5C5; padding-top: 12px;
  }
</style>
</head>
<body>
  <div class="ledger-lines"></div>
  <div class="frame">
    <div class="left">
      <div class="brand">
        <img src="data:image/png;base64,${icon}" alt="">
        <div class="brand-name">Copperwick</div>
      </div>
      <div class="pill">FREE &bull; OPEN SOURCE (MIT) &bull; NO ACCOUNT</div>
      <h1>A private budget that <span>lives on your computer.</span></h1>
      <p>Import CSV, OFX, QFX or QIF bank files, budget locally, and ask plain-English questions backed by read-only SQL.</p>
      <div class="chips">
        <span class="chip">SQLCipher AES-256</span>
        <span class="chip">On-device Qwen3 AI</span>
        <span class="chip">macOS &middot; Windows &middot; Linux</span>
      </div>
    </div>
    <div class="stage">
      <div class="window">
        <div class="window-bar">
          <div class="dot r"></div><div class="dot y"></div><div class="dot g"></div>
          <span>Copperwick — Overview</span>
        </div>
        <img src="data:image/png;base64,${overview}" alt="">
      </div>
    </div>
  </div>
  <div class="footer-rule">
    <span>github.com/nearbycoder/copperwick</span>
    <span>Native Rust &middot; Rune &middot; Zero Telemetry</span>
  </div>
</body>
</html>`;

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cw-social-'));
try {
  const htmlFile = path.join(tmpDir, 'social.html');
  const rawPng = path.join(tmpDir, 'raw.png');
  fs.writeFileSync(htmlFile, html);
  execFileSync(chrome, [
    '--headless=new',
    '--disable-gpu',
    '--hide-scrollbars',
    '--force-device-scale-factor=1',
    '--window-size=1280,640',
    `--screenshot=${rawPng}`,
    `file://${htmlFile}`,
  ], { stdio: 'ignore' });
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  try {
    execFileSync('ffmpeg', [
      '-loglevel', 'error', '-y', '-i', rawPng,
      '-vf', 'split[s0][s1];[s0]palettegen=max_colors=256:stats_mode=single[p];[s1][p]paletteuse=dither=floyd_steinberg',
      outPath,
    ]);
  } catch {
    fs.copyFileSync(rawPng, outPath);
  }
  const kb = Math.round(fs.statSync(outPath).size / 1024);
  console.log(`Wrote ${outPath} (1280x640, ${kb} KB)`);
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}
