// Minimal headless-Chrome driver over the DevTools protocol (no dependencies; uses Node's WebSocket).
// Used to render the social images, icons and media placeholders, and by the e2e smoke test.

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { PORTS } from './config.mjs';

export function findChrome() {
  const candidates = [
    process.env.CHROME_PATH,
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/Applications/Chromium.app/Contents/MacOS/Chromium',
    '/usr/bin/google-chrome',
    '/usr/bin/google-chrome-stable',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ].filter(Boolean);
  const found = candidates.find((candidate) => fs.existsSync(candidate));
  if (!found) throw new Error('Google Chrome not found. Set CHROME_PATH to its executable.');
  return found;
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function getJson(url, init) {
  const response = await fetch(url, init);
  if (!response.ok) throw new Error(`${url} -> ${response.status}`);
  return response.json();
}

class Page {
  constructor(ws) {
    this.ws = ws;
    this.nextId = 1;
    this.pending = new Map();
    this.listeners = new Map();
    this.consoleMessages = [];
    ws.addEventListener('message', (event) => {
      const msg = JSON.parse(typeof event.data === 'string' ? event.data : event.data.toString());
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) reject(new Error(`${msg.error.message} (${msg.error.code})`));
        else resolve(msg.result);
      } else if (msg.method) {
        for (const handler of this.listeners.get(msg.method) ?? []) handler(msg.params);
      }
    });
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  on(method, handler) {
    if (!this.listeners.has(method)) this.listeners.set(method, []);
    this.listeners.get(method).push(handler);
  }

  once(method, timeout = 30000) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`timed out waiting for ${method}`)), timeout);
      const handler = (params) => {
        clearTimeout(timer);
        const list = this.listeners.get(method);
        list.splice(list.indexOf(handler), 1);
        resolve(params);
      };
      this.on(method, handler);
    });
  }

  async init() {
    await this.send('Page.enable');
    await this.send('Runtime.enable');
    await this.send('Log.enable');
    this.on('Runtime.consoleAPICalled', (p) => {
      this.consoleMessages.push({ type: p.type, text: p.args.map((a) => a.value ?? a.description ?? '').join(' ') });
    });
    this.on('Runtime.exceptionThrown', (p) => {
      this.consoleMessages.push({ type: 'exception', text: p.exceptionDetails?.exception?.description ?? p.exceptionDetails?.text });
    });
    this.on('Log.entryAdded', (p) => {
      this.consoleMessages.push({ type: `log:${p.entry.level}`, text: `${p.entry.text} ${p.entry.url ?? ''}`.trim() });
    });
  }

  async viewport(width, height, { dpr = 1, mobile = false } = {}) {
    await this.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: dpr, mobile });
  }

  async media({ colorScheme, reducedMotion } = {}) {
    const features = [];
    if (colorScheme) features.push({ name: 'prefers-color-scheme', value: colorScheme });
    if (reducedMotion) features.push({ name: 'prefers-reduced-motion', value: reducedMotion });
    await this.send('Emulation.setEmulatedMedia', { features });
  }

  async goto(url, { settle = 400 } = {}) {
    const loaded = this.once('Page.loadEventFired', 45000);
    await this.send('Page.navigate', { url });
    await loaded;
    await this.evaluate('document.fonts ? document.fonts.ready.then(() => true) : true');
    if (settle) await sleep(settle);
  }

  async evaluate(expression) {
    const result = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value;
  }

  async waitFor(expression, { timeout = 15000, interval = 100 } = {}) {
    const start = Date.now();
    for (;;) {
      const value = await this.evaluate(expression).catch(() => false);
      if (value) return value;
      if (Date.now() - start > timeout) throw new Error(`timed out waiting for: ${expression}`);
      await sleep(interval);
    }
  }

  async screenshot(file, { fullPage = false, clip } = {}) {
    let area = clip;
    if (fullPage && !area) {
      const metrics = await this.send('Page.getLayoutMetrics');
      const size = metrics.cssContentSize ?? metrics.contentSize;
      area = { x: 0, y: 0, width: Math.ceil(size.width), height: Math.ceil(size.height) };
    }
    const result = await this.send('Page.captureScreenshot', {
      format: 'png',
      captureBeyondViewport: Boolean(area),
      ...(area ? { clip: { ...area, scale: 1 } } : {}),
    });
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, Buffer.from(result.data, 'base64'));
    return file;
  }

  close() {
    this.ws.close();
  }
}

export async function launchChrome({ port = PORTS.chrome, headless = true } = {}) {
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'cw-chrome-'));
  const args = [
    `--remote-debugging-port=${port}`,
    `--user-data-dir=${userDataDir}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--hide-scrollbars',
    '--mute-audio',
    '--disable-extensions',
    '--disable-background-networking',
    '--disable-component-update',
    '--disable-sync',
    '--force-color-profile=srgb',
    ...(headless ? ['--headless=new'] : []),
    'about:blank',
  ];
  const proc = spawn(findChrome(), args, { stdio: 'ignore' });
  let version;
  for (let i = 0; i < 100; i++) {
    try {
      version = await getJson(`http://127.0.0.1:${port}/json/version`);
      break;
    } catch {
      await sleep(100);
    }
  }
  if (!version) {
    proc.kill();
    throw new Error(`Chrome did not start on port ${port}`);
  }

  const pages = [];
  return {
    version: version.Browser,
    async newPage() {
      const target = await getJson(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' });
      const ws = new WebSocket(target.webSocketDebuggerUrl);
      await new Promise((resolve, reject) => {
        ws.addEventListener('open', resolve, { once: true });
        ws.addEventListener('error', reject, { once: true });
      });
      const page = new Page(ws);
      await page.init();
      pages.push(page);
      return page;
    },
    async close() {
      for (const page of pages) page.close();
      proc.kill();
      await sleep(200);
      fs.rmSync(userDataDir, { recursive: true, force: true });
    },
  };
}
