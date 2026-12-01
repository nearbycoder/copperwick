// npm run e2e:smoke — buy Copperwick like the browser would, against mock payments, and print the
// activation link (stdout) for driving the desktop app. Progress goes to stderr, so
//
//   LINK=$(npm run -s e2e:smoke) && open "$LINK"
//
// works. Starts stripe-mock (:4611) and the dev server (:4610) unless they're already running.
//
// Options:
//   --email ada@example.com   purchaser email (default ada@example.com)
//   --name "Ada Lovelace"     purchaser name (default "Ada Lovelace"; --name "" for none)
//   --base URL                use a service that is already running (e.g. wrangler dev on :4613)
//   --verify                  also check the key with the Rust verifier (cargo run -p cw-keygen -- verify)
//   --json                    print {key, activationLink, licenseId, email} instead of just the link
//   --keep                    leave the dev server running afterwards (Ctrl-C to stop)

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { DEV_PORT, DEV_SITE_ORIGIN, type DevServer, REPO_ROOT, startDevServer } from "./dev.ts";

const args = process.argv.slice(2);
const flag = (name: string) => args.includes(name);
const option = (name: string, fallback: string) => {
  const i = args.indexOf(name);
  return i >= 0 && i + 1 < args.length ? args[i + 1]! : fallback;
};
const log = (msg: string) => process.stderr.write(`${msg}\n`);

async function call(base: string, method: string, path: string, body?: unknown): Promise<{ status: number; body: any; cors: string | null }> {
  const res = await fetch(`${base}${path}`, {
    method,
    headers: { Origin: DEV_SITE_ORIGIN, ...(body === undefined ? {} : { "Content-Type": "application/json" }) },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
  const text = await res.text();
  return { status: res.status, body: text ? JSON.parse(text) : null, cors: res.headers.get("access-control-allow-origin") };
}

async function isServiceUp(base: string): Promise<boolean> {
  try {
    const res = await fetch(`${base}/api/health`, { signal: AbortSignal.timeout(1000) });
    return res.ok;
  } catch {
    return false;
  }
}

function expect(cond: unknown, message: string): asserts cond {
  if (!cond) throw new Error(message);
}

async function main(): Promise<void> {
  // stdout carries only the result; the in-process dev server's logs and console emails go to stderr.
  console.log = console.error;
  console.info = console.error;
  const email = option("--email", "ada@example.com");
  const name = option("--name", "Ada Lovelace");
  let base = option("--base", "").replace(/\/+$/, "");
  let dev: DevServer | null = null;

  if (!base) {
    base = `http://localhost:${DEV_PORT}`;
    if (await isServiceUp(base)) log(`using the service already running at ${base}`);
    else {
      log("starting stripe-mock and the dev server…");
      dev = await startDevServer({ quiet: true });
      base = dev.server.url;
    }
  }

  try {
    const config = await call(base, "GET", "/api/config");
    expect(config.status === 200, `GET /api/config → ${config.status} ${JSON.stringify(config.body)}`);
    expect(config.body.mode === "mock", `the service at ${base} is in ${config.body.mode} mode; the smoke test needs MOCK_PAYMENTS=1`);
    expect(config.cors === DEV_SITE_ORIGIN, `CORS: expected Access-Control-Allow-Origin ${DEV_SITE_ORIGIN}, got ${config.cors}`);
    log(`1. config: ${config.body.product} ${config.body.majorVersion}.x, $${(config.body.launchPriceCents / 100).toFixed(2)} (regular $${(config.body.regularPriceCents / 100).toFixed(2)}), mode ${config.body.mode}`);

    const checkout = await call(base, "POST", "/api/checkout", name ? { email, name } : { email });
    expect(checkout.status === 200, `POST /api/checkout → ${checkout.status} ${JSON.stringify(checkout.body)}`);
    const { paymentIntentId, clientSecret } = checkout.body as { paymentIntentId: string; clientSecret: string };
    log(`2. checkout: ${paymentIntentId} for ${checkout.body.amountCents} ${checkout.body.currency}`);

    const licensePath = `/api/license?payment_intent=${encodeURIComponent(paymentIntentId)}&payment_intent_client_secret=${encodeURIComponent(clientSecret)}`;
    const before = await call(base, "GET", licensePath);
    expect(before.status === 200 && before.body.status === "processing", `license before payment: ${before.status} ${JSON.stringify(before.body)}`);
    log("3. license before payment: processing");

    const complete = await call(base, "POST", "/api/mock/complete", { paymentIntentId });
    expect(complete.status === 200, `POST /api/mock/complete → ${complete.status} ${JSON.stringify(complete.body)}`);
    log("4. mock payment completed (signed payment_intent.succeeded dispatched through the webhook)");

    let license: { status: string; key: string; activationLink: string; licenseId: string; email: string } | undefined;
    const deadline = Date.now() + 30_000;
    while (Date.now() < deadline) {
      const res = await call(base, "GET", licensePath);
      expect(res.status === 200, `GET /api/license → ${res.status} ${JSON.stringify(res.body)}`);
      if (res.body.status === "ready") {
        license = res.body;
        break;
      }
      await new Promise((r) => setTimeout(r, 500));
    }
    expect(license, "the license did not become ready within 30 s");
    log(`5. license ready: ${license.licenseId} for ${license.email}`);

    if (flag("--verify")) {
      const out = execFileSync("cargo", ["run", "-q", "-p", "cw-keygen", "--", "verify", license.key], { cwd: REPO_ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
      log(`6. Rust verifier: ${out.trim()}`);
    }

    log("");
    log(`key:  ${license.key}`);
    log(`link: ${license.activationLink}`);
    if (flag("--json")) {
      process.stdout.write(`${JSON.stringify({ key: license.key, activationLink: license.activationLink, licenseId: license.licenseId, email: license.email })}\n`);
    } else {
      process.stdout.write(`${license.activationLink}\n`);
    }
  } finally {
    if (dev && !flag("--keep")) await dev.stop();
  }
  if (dev && flag("--keep")) {
    log(`\ndev server still running at ${base} (Ctrl-C to stop)`);
    const shutdown = () => void dev.stop().finally(() => process.exit(0));
    process.on("SIGINT", shutdown);
    process.on("SIGTERM", shutdown);
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main().catch((err: unknown) => {
    log(`e2e smoke FAILED: ${err instanceof Error ? err.message : String(err)}`);
    process.exit(1);
  });
}
