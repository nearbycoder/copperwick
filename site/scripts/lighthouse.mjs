#!/usr/bin/env node
// npm run lighthouse — runs Lighthouse (via npx) against the production build served by
// `npm run preview` (started here if it isn't running) for the key pages, in the mobile and desktop
// presets. Reports land in .cache/lighthouse/; a summary table is printed.
//   npm run lighthouse -- --pages=home,buy --presets=mobile --runs=1

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { loadConfig, PORTS, SITE_DIR } from './lib/config.mjs';
import { serve } from './lib/server.mjs';

const args = Object.fromEntries(process.argv.slice(2).filter((a) => a.startsWith('--')).map((a) => {
  const [k, v] = a.slice(2).split('=');
  return [k, v ?? 'true'];
}));
const PAGES = { home: '', download: 'download/', changelog: 'changelog/', privacy: 'privacy/' };
const pages = (args.pages ?? Object.keys(PAGES).join(',')).split(',');
const presets = (args.presets ?? 'mobile,desktop').split(',');
const runs = Number(args.runs ?? 1);
const outDir = path.join(SITE_DIR, '.cache/lighthouse');
fs.mkdirSync(outDir, { recursive: true });

const config = loadConfig();
const html = fs.readFileSync(path.join(config.outDir, 'index.html'), 'utf8');
const base = /data-base="([^"]*)"/.exec(html)?.[1] ?? config.basePath;
const origin = `http://localhost:${PORTS.preview}`;

let server;
try {
  await fetch(`${origin}${base}`);
} catch {
  server = await serve({ root: config.outDir, basePath: base, port: PORTS.preview });
  console.log(`Started preview on ${origin}${base}`);
}

// Async, not spawnSync: the preview server may be running in this same process and has to keep
// answering Lighthouse's requests while it runs.
function runCommand(cmd, args) {
  return new Promise((resolve) => {
    const child = spawn(cmd, args, { stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (d) => (stdout += d));
    child.stderr.on('data', (d) => (stderr += d));
    child.on('close', (status) => resolve({ status, stdout, stderr }));
  });
}

const CATS = ['performance', 'accessibility', 'best-practices', 'seo'];
const rows = [];
for (const page of pages) {
  for (const preset of presets) {
    const scores = [];
    for (let run = 0; run < runs; run++) {
      const file = path.join(outDir, `${page}-${preset}${runs > 1 ? `-${run + 1}` : ''}`);
      const result = await runCommand('npx', ['--yes', 'lighthouse', `${origin}${base}${PAGES[page]}`, '--quiet',
        '--output=json', '--output=html', `--output-path=${file}`, `--port=${PORTS.lighthouseChrome}`,
        '--chrome-flags=--headless=new', ...(preset === 'desktop' ? ['--preset=desktop'] : [])]);
      if (result.status !== 0) {
        console.error(result.stderr || result.stdout);
        process.exit(1);
      }
      const report = JSON.parse(fs.readFileSync(`${file}.report.json`, 'utf8'));
      scores.push(Object.fromEntries(CATS.map((c) => [c, Math.round(report.categories[c].score * 100)])));
      const failing = Object.values(report.audits).filter((a) => a.score !== null && a.score < 0.9 && a.scoreDisplayMode !== 'informative' && a.scoreDisplayMode !== 'notApplicable' && a.scoreDisplayMode !== 'manual');
      if (failing.length) console.log(`  ${page}/${preset}: ${failing.map((a) => `${a.id} (${a.displayValue ?? a.score})`).join(', ')}`);
      const m = report.audits;
      console.log(`  ${page}/${preset}: FCP ${m['first-contentful-paint'].displayValue}, LCP ${m['largest-contentful-paint'].displayValue}, TBT ${m['total-blocking-time'].displayValue}, CLS ${m['cumulative-layout-shift'].displayValue}`);
    }
    const median = Object.fromEntries(CATS.map((c) => [c, scores.map((s) => s[c]).sort((a, b) => a - b)[Math.floor(scores.length / 2)]]));
    rows.push({ page, preset, ...median });
  }
}
server?.close();

console.log(`\nLighthouse (${runs} run${runs > 1 ? 's, median' : ''}) — ${origin}${base}`);
console.log('page       preset   perf  a11y  best  seo');
for (const r of rows) {
  console.log(`${r.page.padEnd(10)} ${r.preset.padEnd(8)} ${String(r.performance).padStart(4)}  ${String(r.accessibility).padStart(4)}  ${String(r['best-practices']).padStart(4)}  ${String(r.seo).padStart(4)}`);
}
fs.writeFileSync(path.join(outDir, 'summary.json'), `${JSON.stringify(rows, null, 2)}\n`);
const low = rows.filter((r) => CATS.some((c) => r[c] < 95));
if (low.length) {
  console.log(`\n${low.length} result(s) below 95.`);
  process.exitCode = 1;
}
