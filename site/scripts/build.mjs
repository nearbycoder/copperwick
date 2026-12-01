#!/usr/bin/env node
// npm run build — writes the static site to dist/. See README.md for BASE_PATH, SITE_ORIGIN, SERVICE_URL.
import { build } from './lib/build.mjs';
import { loadConfig } from './lib/config.mjs';

const dev = process.argv.includes('--dev');
try {
  await build(loadConfig({ dev }));
} catch (error) {
  console.error(`Build failed: ${error.stack ?? error.message}`);
  process.exit(1);
}
