#!/usr/bin/env node
// npm run mock-service — a stand-in for the license service on http://localhost:4622 that follows
// the same API contract, for working on the site without the real service or Stripe.
//
//   npm run mock-service                         # mode "mock" (fake card form, no Stripe)
//   SERVICE_URL=http://localhost:4622 npm run dev
//
// Test hooks: an email containing "fail" makes the payment fail; one containing "slow" stays
// "processing" forever. Keys it issues are fake and will not activate the real app.
// MOCK_MODE=test|live makes /api/config report that mode (with a dummy publishable key) so the
// banner and the closed state can be checked; real Stripe needs the real service.

import crypto from 'node:crypto';
import http from 'node:http';

import { PORTS } from './lib/config.mjs';

const port = Number(process.env.PORT ?? PORTS.mockService);
const mode = process.env.MOCK_MODE ?? 'mock';
const LICENSE_DELAY_MS = Number(process.env.MOCK_LICENSE_DELAY_MS ?? 2500);
const intents = new Map();

const b64url = (buf) => Buffer.from(buf).toString('base64url');
const rand = (n) => crypto.randomBytes(n).toString('base64url').replace(/[-_]/g, '').slice(0, n);

function fakeKey(email, name) {
  const payload = { v: 1, p: 'copperwick', id: `lic_MOCK${rand(16).toUpperCase()}`, e: email, ...(name ? { n: name } : {}), ed: 'personal', mv: 1, iat: new Date().toISOString().slice(0, 10) };
  return { id: payload.id, key: `CW1-${b64url(JSON.stringify(payload))}.${b64url(crypto.randomBytes(64))}` };
}

function send(res, status, body, origin) {
  res.writeHead(status, {
    'Content-Type': 'application/json',
    'Access-Control-Allow-Origin': origin ?? '*',
    'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
    'Access-Control-Allow-Headers': 'Content-Type',
    'Access-Control-Max-Age': '600',
    Vary: 'Origin',
  });
  res.end(body === undefined ? '' : JSON.stringify(body));
}

async function readJson(req) {
  let raw = '';
  for await (const chunk of req) raw += chunk;
  try {
    return JSON.parse(raw || '{}');
  } catch {
    return null;
  }
}

const server = http.createServer(async (req, res) => {
  const origin = req.headers.origin;
  const allowed = !origin || /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/.test(origin) ? origin : undefined;
  if (origin && !allowed) return send(res, 403, { error: 'forbidden_origin' });
  if (req.method === 'OPTIONS') return send(res, 204, undefined, allowed);
  const url = new URL(req.url, `http://localhost:${port}`);
  const log = (msg) => console.log(`${new Date().toISOString().slice(11, 19)} ${req.method} ${url.pathname} ${msg ?? ''}`);

  if (req.method === 'GET' && url.pathname === '/api/config') {
    log(mode);
    return send(res, 200, {
      mode,
      publishableKey: mode === 'mock' ? null : 'pk_test_mock_not_a_real_key',
      currency: 'usd',
      launchPriceCents: 3900,
      regularPriceCents: 5900,
      refundDays: 14,
      product: 'Copperwick',
      majorVersion: 1,
    }, allowed);
  }

  if (req.method === 'POST' && url.pathname === '/api/checkout') {
    const body = await readJson(req);
    const email = typeof body?.email === 'string' ? body.email.trim() : '';
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
      log('400 invalid email');
      return send(res, 400, { error: 'invalid_email', message: 'Please enter a valid email address.' }, allowed);
    }
    // Same shape as Stripe's ids (Stripe.js validates the client-secret format).
    const id = `pi_Mock${rand(20)}`;
    const clientSecret = `${id}_secret_${rand(24)}`;
    intents.set(id, { clientSecret, email, name: typeof body.name === 'string' ? body.name.trim() : '', paidAt: 0, license: null });
    log(`created ${id} for ${email}`);
    return send(res, 200, { paymentIntentId: id, clientSecret, amountCents: 3900, currency: 'usd', mode }, allowed);
  }

  if (req.method === 'POST' && url.pathname === '/api/mock/complete') {
    if (mode !== 'mock') return send(res, 404, { error: 'not_found' }, allowed);
    const body = await readJson(req);
    const intent = intents.get(body?.paymentIntentId);
    if (!intent) return send(res, 404, { error: 'not_found' }, allowed);
    intent.paidAt = Date.now();
    log(`completed ${body.paymentIntentId}`);
    return send(res, 200, { ok: true }, allowed);
  }

  if (req.method === 'GET' && url.pathname === '/api/license') {
    const id = url.searchParams.get('payment_intent');
    const secret = url.searchParams.get('payment_intent_client_secret');
    const intent = intents.get(id);
    if (!intent || intent.clientSecret !== secret) {
      log('404');
      return send(res, 404, { error: 'not_found' }, allowed);
    }
    if (intent.paidAt && /fail/i.test(intent.email)) {
      log('402 failed');
      return send(res, 402, { status: 'failed', message: 'Your card was declined (mock). You have not been charged.' }, allowed);
    }
    if (!intent.paidAt || /slow/i.test(intent.email) || Date.now() - intent.paidAt < LICENSE_DELAY_MS) {
      log('processing');
      return send(res, 200, { status: 'processing' }, allowed);
    }
    intent.license ??= fakeKey(intent.email, intent.name);
    log(`ready ${intent.license.id}`);
    return send(res, 200, {
      status: 'ready',
      key: intent.license.key,
      activationLink: `copperwick://activate?key=${encodeURIComponent(intent.license.key)}`,
      email: intent.email,
      licenseId: intent.license.id,
    }, allowed);
  }

  if (req.method === 'POST' && url.pathname === '/api/recover') {
    const body = await readJson(req);
    log(`recover ${body?.email ?? ''}`);
    if (typeof body?.email !== 'string' || !body.email.includes('@')) {
      return send(res, 400, { error: 'invalid_email', message: 'Please enter a valid email address.' }, allowed);
    }
    return send(res, 202, { ok: true }, allowed);
  }

  send(res, 404, { error: 'not_found' }, allowed);
});

server.listen(port, '127.0.0.1', () => {
  console.log(`Mock license service (mode "${mode}") on http://localhost:${port}`);
  console.log('Emails containing "fail" fail the payment; "slow" stays processing. Keys are fake.');
});
