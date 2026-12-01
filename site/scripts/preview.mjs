#!/usr/bin/env node
// npm run preview — serves the production build in dist/ on http://localhost:4621 under BASE_PATH
// (default /copperwick-site/, like GitHub Pages). Run `npm run build` first.

import fs from 'node:fs';
import path from 'node:path';

import { loadConfig, PORTS } from './lib/config.mjs';
import { serve } from './lib/server.mjs';

const config = loadConfig();
const port = Number(process.env.PORT ?? PORTS.preview);
if (!fs.existsSync(path.join(config.outDir, 'index.html'))) {
  console.error('dist/ is empty. Run `npm run build` first.');
  process.exit(1);
}
const html = fs.readFileSync(path.join(config.outDir, 'index.html'), 'utf8');
const builtBase = /data-base="([^"]*)"/.exec(html)?.[1] ?? config.basePath;
await serve({ root: config.outDir, basePath: builtBase, port });
console.log(`Preview: http://localhost:${port}${builtBase}  (dist/ built for base ${builtBase})`);
