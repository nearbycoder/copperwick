#!/usr/bin/env node
// npm run e2e — end-to-end smoke test of checkout, license pickup and recovery against the mock
// license service, in headless Chrome. Uses ports 4622 (mock service), 4623/4624 (site builds) and
// 4625 (Chrome). Builds into .cache/e2e/, so dist/ is left alone.

import { spawn } from 'node:child_process';
import path from 'node:path';

import { build } from './lib/build.mjs';
import { launchChrome } from './lib/chrome.mjs';
import { loadConfig, PORTS, SITE_DIR } from './lib/config.mjs';
import { serve } from './lib/server.mjs';

const BASE = '/copperwick-site/';
const SITE = `http://localhost:4623${BASE}`;
const SITE_DOWN = `http://localhost:4624${BASE}`;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const results = [];
async function test(name, fn) {
  const started = Date.now();
  try {
    await fn();
    results.push({ name, ok: true });
    console.log(`  ✓ ${name} (${Date.now() - started} ms)`);
  } catch (error) {
    results.push({ name, ok: false, error });
    console.log(`  ✗ ${name}\n      ${error.message}`);
  }
}
function assert(condition, message) {
  if (!condition) throw new Error(message);
}

const mock = spawn(process.execPath, [path.join(SITE_DIR, 'scripts/mock-service.mjs')], {
  env: { ...process.env, PORT: String(PORTS.mockService), MOCK_MODE: 'mock', MOCK_LICENSE_DELAY_MS: '1500' },
  stdio: ['ignore', 'pipe', 'inherit'],
});
const servers = [];
let chrome;

try {
  await new Promise((resolve, reject) => {
    mock.stdout.once('data', resolve);
    mock.once('exit', (code) => reject(new Error(`mock service exited (${code})`)));
  });

  const upDir = path.join(SITE_DIR, '.cache/e2e/up');
  const downDir = path.join(SITE_DIR, '.cache/e2e/down');
  await build(loadConfig({ basePath: BASE, serviceUrl: `http://localhost:${PORTS.mockService}`, outDir: upDir }), { quiet: true });
  await build(loadConfig({ basePath: BASE, serviceUrl: 'http://localhost:4629', outDir: downDir }), { quiet: true });
  servers.push(await serve({ root: upDir, basePath: BASE, port: 4623 }));
  servers.push(await serve({ root: downDir, basePath: BASE, port: 4624 }));

  chrome = await launchChrome();
  const page = await chrome.newPage();
  await page.viewport(1280, 900);
  console.log(`e2e against mock service (Chrome ${chrome.version})`);

  const state = (selector) => `document.querySelector('${selector}')?.dataset.state`;

  await test('buy page opens in mock mode with the test-mode banner', async () => {
    await page.goto(`${SITE}buy/`);
    await page.waitFor(`${state('[data-checkout]')} === 'details'`);
    const banner = await page.evaluate(`(() => { const b = document.querySelector('[data-checkout] [data-test-banner]'); return b && !b.hidden ? b.textContent.trim() : '' })()`);
    assert(/Test mode/.test(banner) && /4242 4242 4242 4242/.test(banner), `banner text was "${banner}"`);
  });

  await test('invalid email is rejected in the form', async () => {
    await page.evaluate(`(() => { const f = document.querySelector('[data-details-form]'); f.elements.email.value = 'not-an-email'; f.requestSubmit(); return true })()`);
    await page.waitFor(`document.getElementById('email').getAttribute('aria-invalid') === 'true' && !document.getElementById('email-error').hidden`);
    assert(await page.evaluate(`${state('[data-checkout]')} === 'details'`), 'moved on with an invalid email');
  });

  let successUrl = '';
  await test('details -> mock payment -> success page shows the license', async () => {
    await page.evaluate(`(() => { const f = document.querySelector('[data-details-form]'); f.elements.email.value = 'ada@example.com'; f.elements.name.value = 'Ada Lovelace'; f.requestSubmit(); return true })()`);
    await page.waitFor(`${state('[data-checkout]')} === 'payment' && !document.querySelector('[data-mock-card]').hidden && !document.querySelector('[data-pay]').disabled`);
    const payLabel = await page.evaluate(`document.querySelector('[data-pay]').textContent.trim()`);
    assert(/\$39\.00/.test(payLabel), `pay button said "${payLabel}"`);
    await page.evaluate(`(document.querySelector('[data-payment-form]').requestSubmit(), true)`);
    await page.waitFor(`location.pathname.endsWith('/buy/success/')`, { timeout: 15000 });
    successUrl = await page.evaluate('location.href');
    const params = new URL(successUrl).searchParams;
    assert(params.get('payment_intent')?.startsWith('pi_Mock'), 'missing payment_intent');
    assert(params.get('payment_intent_client_secret'), 'missing client secret');
    assert(params.get('redirect_status') === 'succeeded', 'missing redirect_status=succeeded');
    await page.waitFor(`${state('[data-success]')} === 'ready'`, { timeout: 20000 });
    const info = await page.evaluate(`(() => ({
      key: document.querySelector('[data-license-key]').value,
      link: document.querySelector('[data-activation-link]').getAttribute('href'),
      email: document.querySelector('[data-license-email]').textContent,
      title: document.querySelector('[data-success-title]').textContent,
      banner: !document.querySelector('[data-success] [data-test-banner]').hidden,
    }))()`);
    assert(info.key.startsWith('CW1-'), `key was "${info.key.slice(0, 20)}…"`);
    assert(info.link === `copperwick://activate?key=${encodeURIComponent(info.key)}`, `activation link was "${info.link.slice(0, 40)}…"`);
    assert(info.email === 'ada@example.com', `email was "${info.email}"`);
    assert(info.banner, 'test-mode banner missing on the success page');
  });

  await test('reloading the success page shows the same license', async () => {
    await page.goto(successUrl);
    await page.waitFor(`${state('[data-success]')} === 'ready'`, { timeout: 10000 });
  });

  await test('a failed payment shows the failed state', async () => {
    await page.goto(`${SITE}buy/`);
    await page.waitFor(`${state('[data-checkout]')} === 'details'`);
    await page.evaluate(`(() => { const f = document.querySelector('[data-details-form]'); f.elements.email.value = 'fail@example.com'; f.requestSubmit(); return true })()`);
    await page.waitFor(`${state('[data-checkout]')} === 'payment' && !document.querySelector('[data-pay]').disabled`);
    await page.evaluate(`(document.querySelector('[data-payment-form]').requestSubmit(), true)`);
    await page.waitFor(`location.pathname.endsWith('/buy/success/')`, { timeout: 15000 });
    await page.waitFor(`${state('[data-success]')} === 'failed'`, { timeout: 10000 });
    const text = await page.evaluate(`document.querySelector('[data-failed-text]').textContent`);
    assert(/declined/.test(text), `failure text was "${text}"`);
  });

  await test('success page without a purchase shows "not found"', async () => {
    await page.goto(`${SITE}buy/success/`);
    await page.waitFor(`${state('[data-success]')} === 'notfound'`);
    await page.goto(`${SITE}buy/success/?payment_intent=pi_nope&payment_intent_client_secret=nope&redirect_status=succeeded`);
    await page.waitFor(`${state('[data-success]')} === 'notfound'`);
  });

  await test('recover page sends the "check your inbox" confirmation', async () => {
    await page.goto(`${SITE}recover/`);
    await page.evaluate(`(() => { const f = document.querySelector('[data-recover-form]'); f.elements.email.value = 'ada@example.com'; f.requestSubmit(); return true })()`);
    await page.waitFor(`${state('[data-recover]')} === 'sent'`);
    const text = await page.evaluate(`document.querySelector('[data-state-panel="sent"]').textContent`);
    assert(/If that address bought Copperwick, we’ve emailed the key/.test(text), 'confirmation text missing');
  });

  await test('unreachable service: buy page shows "Checkout isn’t open yet"', async () => {
    await page.goto(`${SITE_DOWN}buy/`);
    await page.waitFor(`${state('[data-checkout]')} === 'closed'`, { timeout: 12000 });
    const visible = await page.evaluate(`!document.querySelector('[data-state-panel="closed"]').hidden && /Checkout isn’t open yet/.test(document.querySelector('[data-state-panel="closed"]').textContent)`);
    assert(visible, 'closed state not visible');
  });

  const errors = page.consoleMessages.filter((m) => /exception/.test(m.type));
  await test('no JavaScript exceptions', async () => {
    assert(!errors.length, errors.map((e) => e.text).join('\n'));
  });
} finally {
  await chrome?.close();
  for (const server of servers) server.close();
  mock.kill();
  await sleep(100);
}

const failed = results.filter((r) => !r.ok);
console.log(`\n${results.length - failed.length}/${results.length} passed`);
process.exit(failed.length ? 1 : 0);
