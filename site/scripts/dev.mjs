#!/usr/bin/env node
// npm run dev — builds with BASE_PATH=/ (unless set), serves http://localhost:4620, rebuilds when
// src/ or data/ change and reloads open pages. SERVICE_URL is passed through, e.g.
//   SERVICE_URL=http://localhost:4610 npm run dev

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { loadConfig, PORTS, SITE_DIR } from './lib/config.mjs';
import { serve } from './lib/server.mjs';

// Dev builds go to .cache/dev/ so they never overwrite the production build in dist/.
const config = loadConfig({ dev: true, outDir: process.env.OUT_DIR ? undefined : path.join(SITE_DIR, '.cache/dev') });
const port = Number(process.env.PORT ?? PORTS.dev);
const clients = new Set();

function runBuild() {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join(SITE_DIR, 'scripts/build.mjs'), '--dev'], {
      stdio: 'inherit',
      env: { ...process.env, BASE_PATH: config.basePath, OUT_DIR: config.outDir },
    });
    child.on('exit', (code) => resolve(code === 0));
  });
}

let building = false;
let queued = false;
async function rebuild() {
  if (building) {
    queued = true;
    return;
  }
  building = true;
  const ok = await runBuild();
  building = false;
  if (ok) for (const res of clients) res.write('event: reload\ndata: now\n\n');
  if (queued) {
    queued = false;
    rebuild();
  }
}

await runBuild();

await serve({
  root: config.outDir,
  basePath: config.basePath,
  port,
  extra(req, res) {
    if (req.url !== '/__dev/events') return false;
    res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-cache', Connection: 'keep-alive' });
    res.write('retry: 1000\n\n');
    clients.add(res);
    req.on('close', () => clients.delete(res));
    return true;
  },
});

let timer;
for (const dir of ['src', 'data']) {
  fs.watch(path.join(SITE_DIR, dir), { recursive: true }, (_event, file) => {
    if (file && /(^|\/)\.|placeholders\.json$/.test(file)) return;
    clearTimeout(timer);
    timer = setTimeout(rebuild, 120);
  });
}

console.log(`\nDev server: http://localhost:${port}${config.basePath}`);
console.log(config.serviceUrl ? `License service: ${config.serviceUrl}` : 'SERVICE_URL not set: checkout pages show "Checkout isn’t open yet".');
console.log('Watching src/ and data/ for changes. Ctrl+C to stop.\n');
