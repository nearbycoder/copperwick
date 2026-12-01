// npm run dev — the license service on http://localhost:4610 with mock payments:
// in-memory store, console mailer, MOCK_PAYMENTS=1, stripe-mock on :4611 (started if not running),
// the throwaway test signing key, CORS for the site dev server on http://localhost:4620.
//
// Any variable from PAYMENTS.md set in your shell overrides the defaults below, e.g.
//   ALLOWED_ORIGINS=http://localhost:4620,http://localhost:4621 npm run dev
// Flags: --no-stripe-mock (don't start stripe-mock), --port N (default 4610).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { type RunningServer, startServer } from "../node/server.ts";
import { type Env, loadConfig } from "../src/config.ts";
import { MemoryKV } from "../src/store.ts";
import { ensureStripeMock, type RunningStripeMock, STRIPE_MOCK_HTTP_PORT } from "./stripe-mock.ts";

export const DEV_PORT = 4610;
export const DEV_SITE_ORIGIN = "http://localhost:4620";
export const REPO_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const TEST_SIGNING_KEY_PATH = join(REPO_ROOT, "crates", "cw-license", "testdata", "test_license_signing.key");
/** Development-only webhook secret (mock mode signs its fabricated events with it). */
export const DEV_WEBHOOK_SECRET = "whsec_copperwick_local_development_only";

const ENV_KEYS = [
  "STRIPE_SECRET_KEY",
  "STRIPE_PUBLISHABLE_KEY",
  "STRIPE_WEBHOOK_SECRET",
  "STRIPE_API_BASE",
  "STRIPE_API_VERSION",
  "LICENSE_SIGNING_KEY",
  "LICENSE_PUBLIC_KEY",
  "LICENSE_ID_SALT",
  "PRICE_CENTS",
  "REGULAR_PRICE_CENTS",
  "ALLOWED_ORIGINS",
  "SITE_URL",
  "RECOVER_URL",
  "MOCK_PAYMENTS",
  "EMAIL_PROVIDER",
  "EMAIL_FROM",
  "EMAIL_REPLY_TO",
  "RESEND_API_KEY",
  "POSTMARK_TOKEN",
  "EMAIL_WEBHOOK_URL",
  "EMAIL_WEBHOOK_SECRET",
] as const satisfies readonly (keyof Env)[];

export function devEnv(overrides: Partial<Env> = {}): Env {
  const fromShell: Partial<Env> = {};
  for (const key of ENV_KEYS) {
    const value = process.env[key];
    if (value !== undefined) fromShell[key] = value;
  }
  return {
    MOCK_PAYMENTS: "1",
    STRIPE_SECRET_KEY: "sk_test_123", // stripe-mock accepts any test-mode-looking key
    STRIPE_API_BASE: `http://localhost:${STRIPE_MOCK_HTTP_PORT}`,
    STRIPE_WEBHOOK_SECRET: DEV_WEBHOOK_SECRET,
    LICENSE_SIGNING_KEY: readFileSync(TEST_SIGNING_KEY_PATH, "utf8").trim(),
    LICENSE_ID_SALT: "copperwick-local-development-salt",
    ALLOWED_ORIGINS: DEV_SITE_ORIGIN,
    SITE_URL: DEV_SITE_ORIGIN,
    EMAIL_PROVIDER: "console",
    EMAIL_FROM: "Copperwick <licenses@copperwick.invalid>",
    LICENSES: new MemoryKV(),
    ...fromShell,
    ...overrides,
  };
}

export interface DevServer {
  server: RunningServer;
  stripeMock: RunningStripeMock | null;
  env: Env;
  stop(): Promise<void>;
}

export async function startDevServer(opts: { port?: number; stripeMock?: boolean; quiet?: boolean; env?: Partial<Env> } = {}): Promise<DevServer> {
  const env = devEnv(opts.env);
  loadConfig(env, ["stripe", "webhookSecret", "license", "mail", "site"]); // fail fast, before starting anything
  const usesLocalStripeMock = (env.STRIPE_API_BASE ?? "").replace(/\/+$/, "") === `http://localhost:${STRIPE_MOCK_HTTP_PORT}`;
  const stripeMock = opts.stripeMock !== false && usesLocalStripeMock ? await ensureStripeMock({ quiet: opts.quiet ?? false }) : null;
  try {
    const server = await startServer({ port: opts.port ?? DEV_PORT, env });
    return {
      server,
      stripeMock,
      env,
      async stop() {
        await server.close();
        await stripeMock?.stop();
      },
    };
  } catch (err) {
    await stripeMock?.stop();
    throw err;
  }
}

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const portArg = args.indexOf("--port");
  const port = portArg >= 0 ? Number(args[portArg + 1]) : DEV_PORT;
  const dev = await startDevServer({ port, stripeMock: !args.includes("--no-stripe-mock") });
  const cfg = loadConfig(dev.env, []);
  const dollars = (c: number) => `$${(c / 100).toFixed(2)}`;
  console.log(
    [
      "",
      `Copperwick license service (dev) → ${dev.server.url}`,
      `  mode ${cfg.mode} · price ${dollars(cfg.priceCents)} (regular ${dollars(cfg.regularPriceCents)}) · CORS ${cfg.allowedOrigins.join(", ") || "(none)"}`,
      `  stripe-mock ${dev.stripeMock ? `${dev.stripeMock.baseUrl} (${dev.stripeMock.reused ? "already running" : "started"})` : "not managed by this process"}`,
      "  store: in memory (cleared on restart) · email: printed here (EMAIL_PROVIDER=console)",
      `  try: curl -s ${dev.server.url}/api/config`,
      "",
    ].join("\n"),
  );
  let stopping = false;
  const shutdown = () => {
    if (stopping) return;
    stopping = true;
    dev.stop().finally(() => process.exit(0));
  };
  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main().catch((err: unknown) => {
    console.error(err instanceof Error ? err.message : err);
    process.exit(1);
  });
}
