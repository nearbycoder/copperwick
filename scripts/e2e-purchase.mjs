#!/usr/bin/env node
// End-to-end purchase test, the whole way through:
//
//   the real site (built with SERVICE_URL) in headless Chrome
//     → the real license service (`service/`, mock payments: stripe-mock + fabricated, signed
//       webhooks) → an Ed25519-signed key on the success page
//     → the page's copperwick://activate link, handed to macOS like a click would
//     → the packaged app (running with a throwaway data folder) is licensed.
//
// Usage (repo root, Node 22.18+):
//   node scripts/e2e-purchase.mjs                     # site + service only; prints the link
//   node scripts/e2e-purchase.mjs --app dist/macos/Copperwick.app   # and activate that app (macOS)
//
// The service signs with the pre-release "staging" key (.secrets/staging_license_signing.key),
// which release builds without CW_LICENSE_PUBKEYS trust; without that file it uses the test key,
// which only debug builds (or `--features dev-keys`) trust. Ports: 4610 service, 4611/4612
// stripe-mock, 4620 site, 4625 Chrome. Never touches the real Copperwick data folder.

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const { startDevServer, DEV_PORT } = await import(path.join(ROOT, 'service/scripts/dev.ts'));
const { build } = await import(path.join(ROOT, 'site/scripts/lib/build.mjs'));
const { launchChrome } = await import(path.join(ROOT, 'site/scripts/lib/chrome.mjs'));
const { loadConfig } = await import(path.join(ROOT, 'site/scripts/lib/config.mjs'));
const { serve } = await import(path.join(ROOT, 'site/scripts/lib/server.mjs'));

const args = process.argv.slice(2);
const appIndex = args.indexOf('--app');
const app = appIndex >= 0 ? path.resolve(args[appIndex + 1]) : null;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const step = (msg) => console.log(`• ${msg}`);
function assert(condition, message) {
  if (!condition) throw new Error(message);
}

const stagingKey = path.join(ROOT, '.secrets/staging_license_signing.key');
const env = fs.existsSync(stagingKey) ? { LICENSE_SIGNING_KEY: fs.readFileSync(stagingKey, 'utf8').trim() } : {};
step(`license service on :${DEV_PORT} (mock payments, signing with the ${env.LICENSE_SIGNING_KEY ? 'staging' : 'test'} key)`);
const service = await startDevServer({ quiet: true, env });

const siteDir = fs.mkdtempSync(path.join(os.tmpdir(), 'copperwick-e2e-site-'));
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'copperwick-e2e-home-'));
let site;
let chrome;
let appPid = null;
try {
  await build(loadConfig({ basePath: '/', serviceUrl: `http://localhost:${DEV_PORT}`, outDir: siteDir }), { quiet: true });
  site = await serve({ root: siteDir, basePath: '/', port: 4620 });
  step('site on :4620 (built with SERVICE_URL=http://localhost:4610)');

  chrome = await launchChrome();
  const page = await chrome.newPage();
  await page.viewport(1280, 900);
  const state = (selector) => `document.querySelector('${selector}')?.dataset.state`;

  await page.goto('http://localhost:4620/buy/');
  await page.waitFor(`${state('[data-checkout]')} === 'details'`, { timeout: 15000 });
  const price = await page.evaluate(`(() => ({ text: document.body.textContent, was: [...document.querySelectorAll('s')].map((s) => s.textContent).join(' ') }))()`);
  assert(/\$39\.00/.test(price.text) && /\$59/.test(price.was), 'buy page should show $39 with $59 struck through');
  await page.evaluate(`(() => { const f = document.querySelector('[data-details-form]'); f.elements.email.value = 'e2e-buyer@example.com'; f.elements.name.value = 'Pat Example'; f.requestSubmit(); return true })()`);
  await page.waitFor(`${state('[data-checkout]')} === 'payment' && !document.querySelector('[data-pay]').disabled`, { timeout: 15000 });
  step('checkout: PaymentIntent created by the service (stripe-mock), mock card form shown');
  await page.evaluate(`(document.querySelector('[data-payment-form]').requestSubmit(), true)`);
  await page.waitFor(`location.pathname.endsWith('/buy/success/')`, { timeout: 20000 });
  await page.waitFor(`${state('[data-success]')} === 'ready'`, { timeout: 30000 });
  const info = await page.evaluate(`(() => ({
    key: document.querySelector('[data-license-key]').value,
    link: document.querySelector('[data-activation-link]').getAttribute('href'),
  }))()`);
  assert(info.key.startsWith('CW1-'), 'no license key on the success page');
  assert(info.link === `copperwick://activate?key=${encodeURIComponent(info.key)}`, 'activation link does not carry the key');
  step('payment confirmed → signed webhook → license issued → success page shows the key and the link');

  // The key verifies offline with the Rust verifier the app uses.
  const verified = execFileSync('cargo', ['run', '-q', '-p', 'cw-keygen', '--', 'verify', info.key], { cwd: ROOT, encoding: 'utf8' });
  step(`cw-keygen verify: ${verified.trim().split('\n')[0]}`);

  if (!app) {
    console.log(info.link);
  } else {
    assert(process.platform === 'darwin', '--app is for macOS (it uses `open`)');
    const licenseFile = path.join(home, 'license.json');
    // Start the app with a throwaway data folder, then hand it the link the way a click does.
    execFileSync('open', ['-n', '-a', app, '--env', `COPPERWICK_HOME=${home}`, '--env', 'COPPERWICK_KEYSTORE=file']);
    for (let i = 0; i < 40 && !fs.existsSync(licenseFile); i++) await sleep(250);
    assert(fs.existsSync(licenseFile), 'the app did not start (no license.json in its data folder)');
    appPid = execFileSync('pgrep', ['-n', '-f', `${app}/Contents/MacOS/Copperwick`], { encoding: 'utf8' }).trim();
    const before = JSON.parse(fs.readFileSync(licenseFile, 'utf8'));
    assert(!before.key, 'the fresh data folder already had a license');
    step(`app running (pid ${appPid}), trial clock written, no license yet`);
    execFileSync('open', [info.link]);
    let after = before;
    for (let i = 0; i < 40 && !after.key; i++) {
      await sleep(250);
      after = JSON.parse(fs.readFileSync(licenseFile, 'utf8'));
    }
    assert(after.key === info.key, 'the app did not store the key from the activation link');
    step('macOS delivered the copperwick:// link to the app; it verified the key offline and saved it');
  }
  console.log('PASS: checkout → webhook → signed key → activation link' + (app ? ' → app licensed' : ''));
} catch (error) {
  console.error(`FAIL: ${error.message}`);
  process.exitCode = 1;
} finally {
  if (appPid) {
    try {
      process.kill(Number(appPid));
    } catch {}
  }
  await chrome?.close?.();
  await site?.close?.();
  await service.stop();
  fs.rmSync(siteDir, { recursive: true, force: true });
  fs.rmSync(home, { recursive: true, force: true });
}
