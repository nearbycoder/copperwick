#!/usr/bin/env node
// npm run smoke — headless Chrome checks for zero console errors, zero horizontal scroll down to
// 320px, interactive Ask tabs, theme toggling, OS download links, and optional comparison screenshots.
import path from 'node:path';

import { launchChrome } from './lib/chrome.mjs';
import { loadConfig } from './lib/config.mjs';
import { serve } from './lib/server.mjs';

const shotsArg = process.argv.find((a) => a.startsWith('--shots='));
const shotsDir = shotsArg ? shotsArg.slice('--shots='.length) : '';

const config = loadConfig();
const base = config.basePath;
const port = Number(process.env.SMOKE_PORT ?? 4623);
const origin = `http://localhost:${port}`;
const server = await serve({ root: config.outDir, basePath: base, port });
const chrome = await launchChrome();

const problems = [];
const pages = ['', 'download/', 'changelog/', 'privacy/'];
const widths = [
  [320, 720],
  [375, 812],
  [768, 1024],
  [1440, 900],
];

try {
  const page = await chrome.newPage();

  for (const rel of pages) {
    const url = `${origin}${base}${rel}`;
    for (const [w, h] of widths) {
      await page.viewport(w, h);
      await page.goto(url, { settle: 250 });
      const overflow = await page.evaluate('document.documentElement.scrollWidth - document.documentElement.clientWidth');
      if (overflow > 1) problems.push(`${rel || '/'} @ ${w}px: horizontal overflow by ${overflow}px`);
    }
    const h1 = await page.evaluate('document.querySelector("h1")?.textContent?.trim() || ""');
    console.log(`  ✓ /${rel.padEnd(11)} h1="${h1}" (320/375/768/1440px clean)`);
  }

  // Interactive checks on Home at desktop width
  await page.viewport(1440, 900);
  await page.media({ colorScheme: 'light' });
  await page.goto(`${origin}${base}`, { settle: 350 });

  const dlHref = await page.evaluate('document.querySelector("[data-download]")?.href || ""');
  if (!dlHref.startsWith('https://github.com/nearbycoder/copperwick/releases/latest/download/')) {
    problems.push(`home [data-download] href unexpected: ${dlHref}`);
  }
  const dlLabel = await page.evaluate('document.querySelector("[data-download-label]")?.textContent?.trim() || ""');
  console.log(`  ✓ OS download CTA: "${dlLabel}" -> ${dlHref}`);

  // Interactive Ask tab switch
  await page.evaluate('document.querySelector("[data-ask-tab=saved]")?.click()');
  const savedVisible = await page.evaluate('!document.querySelector("[data-ask-panel=saved]")?.hidden && document.querySelector("[data-ask-panel=groceries]")?.hidden');
  if (!savedVisible) problems.push('home Ask tab switcher did not switch to "saved" panel');
  else console.log('  ✓ Interactive Ask tabs switch cleanly');

  // Theme toggle
  const beforeTheme = await page.evaluate('document.documentElement.dataset.theme || "system"');
  await page.evaluate('document.querySelector("[data-theme-toggle]")?.click()');
  const afterTheme = await page.evaluate('document.documentElement.dataset.theme || ""');
  if (afterTheme !== 'light' && afterTheme !== 'dark') problems.push(`theme toggle failed (before=${beforeTheme}, after=${afterTheme})`);
  else console.log(`  ✓ Theme toggle switched cleanly (${beforeTheme} -> ${afterTheme})`);

  // Capture after-screenshots if requested
  if (shotsDir) {
    // Clear localStorage so prefers-color-scheme controls cleanly
    await page.evaluate('localStorage.removeItem("cw-theme")');
    for (const [name, w, h, scheme, rel] of [
      ['site-after-home-desktop-light.png', 1440, 900, 'light', ''],
      ['site-after-home-desktop-dark.png', 1440, 900, 'dark', ''],
      ['site-after-home-tablet-light.png', 768, 1024, 'light', ''],
      ['site-after-home-phone-light.png', 375, 812, 'light', ''],
      ['site-after-download-desktop-dark.png', 1440, 900, 'dark', 'download/'],
      ['site-after-download-desktop-light.png', 1440, 900, 'light', 'download/'],
    ]) {
      await page.viewport(w, h);
      await page.media({ colorScheme: scheme, reducedMotion: 'reduce' });
      await page.goto(`${origin}${base}${rel}`, { settle: 350 });
      await page.screenshot(path.join(shotsDir, name));
      console.log(`  captured ${name}`);
    }
    // Also capture Open Source & Ask sections on Home (desktop light)
    await page.viewport(1440, 900);
    await page.media({ colorScheme: 'light', reducedMotion: 'reduce' });
    await page.goto(`${origin}${base}`, { settle: 350 });
    await page.evaluate('document.getElementById("open-source").scrollIntoView({ behavior: "instant" })');
    await new Promise((r) => setTimeout(r, 250));
    await page.screenshot(path.join(shotsDir, 'site-after-opensource-desktop-light.png'));
    await page.evaluate('document.getElementById("f-ask").scrollIntoView({ behavior: "instant" })');
    await new Promise((r) => setTimeout(r, 250));
    await page.screenshot(path.join(shotsDir, 'site-after-ask-desktop-light.png'));
  }

  const badConsole = page.consoleMessages.filter((m) => m.type === 'error' || m.type === 'exception' || m.type === 'log:error');
  for (const err of badConsole) problems.push(`${err.type}: ${err.text}`);
} finally {
  await chrome.close();
  server.close();
}

if (problems.length) {
  console.error('\nSmoke test failures:');
  for (const p of problems) console.error(`  ✗ ${p}`);
  process.exit(1);
}
console.log('  ✓ All browser smoke checks passed (0 console errors, 0 horizontal overflow)');
