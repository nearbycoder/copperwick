// stripe-mock (https://github.com/stripe/stripe-mock): download a pinned release, verify it, run it.
//
//   node scripts/stripe-mock.ts            # install if needed, then run on :4611 (HTTP) / :4612 (HTTPS)
//   node scripts/stripe-mock.ts install    # download + verify only, print the binary path
//
// The release archive is checked against the release's own checksums file, and that file is checked
// against a SHA-256 pinned here, so a tampered release can't swap both. The binary lands in
// service/.bin/ (gitignored). Other scripts and the tests import ensureStripeMock() from here.

import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const STRIPE_MOCK_VERSION = "0.206.0";
export const STRIPE_MOCK_HTTP_PORT = 4611;
export const STRIPE_MOCK_HTTPS_PORT = 4612;
/** SHA-256 of `stripe-mock_0.206.0_checksums.txt` as published on the v0.206.0 release. */
const CHECKSUMS_FILE_SHA256 = "e31f7c0e1608de118e9034cb6702b50d332e5465307ed8322e627215023b41c9";

const SERVICE_DIR = join(dirname(fileURLToPath(import.meta.url)), "..");
const BIN_DIR = join(SERVICE_DIR, ".bin");
const INSTALL_DIR = join(BIN_DIR, `stripe-mock-${STRIPE_MOCK_VERSION}`);
const EXE_NAME = process.platform === "win32" ? "stripe-mock.exe" : "stripe-mock";
const RELEASE_BASE = `https://github.com/stripe/stripe-mock/releases/download/v${STRIPE_MOCK_VERSION}`;

function assetName(): string {
  const os = ({ darwin: "darwin", linux: "linux", win32: "windows" } as Record<string, string>)[process.platform];
  const arch = ({ arm64: "arm64", x64: "amd64" } as Record<string, string>)[process.arch];
  if (!os || !arch) throw new Error(`stripe-mock ${STRIPE_MOCK_VERSION} has no release for ${process.platform}/${process.arch}`);
  return `stripe-mock_${STRIPE_MOCK_VERSION}_${os}_${arch}.${os === "windows" ? "zip" : "tar.gz"}`;
}

const sha256 = (data: Uint8Array): string => createHash("sha256").update(data).digest("hex");

async function download(url: string): Promise<Buffer> {
  const res = await fetch(url, { redirect: "follow" });
  if (!res.ok) throw new Error(`download failed: GET ${url} -> HTTP ${res.status}`);
  return Buffer.from(await res.arrayBuffer());
}

function findFile(dir: string, name: string): string | undefined {
  for (const entry of readdirSync(dir)) {
    const p = join(dir, entry);
    if (statSync(p).isDirectory()) {
      const hit = findFile(p, name);
      if (hit) return hit;
    } else if (entry === name) {
      return p;
    }
  }
  return undefined;
}

/** Download + verify + unpack stripe-mock into service/.bin/ (no-op when already there). Returns the binary path. */
export async function installStripeMock(log: (msg: string) => void = console.log): Promise<string> {
  const exePath = join(INSTALL_DIR, EXE_NAME);
  if (existsSync(exePath)) return exePath;

  const asset = assetName();
  log(`stripe-mock: downloading ${asset} from github.com/stripe/stripe-mock v${STRIPE_MOCK_VERSION}`);
  const checksums = await download(`${RELEASE_BASE}/stripe-mock_${STRIPE_MOCK_VERSION}_checksums.txt`);
  const checksumsHash = sha256(checksums);
  if (checksumsHash !== CHECKSUMS_FILE_SHA256) {
    throw new Error(`stripe-mock checksums file hash mismatch: expected ${CHECKSUMS_FILE_SHA256}, got ${checksumsHash}`);
  }
  const expected = checksums
    .toString("utf8")
    .split("\n")
    .map((line) => line.trim().split(/\s+/))
    .find((parts) => parts[1] === asset)?.[0];
  if (!expected || !/^[0-9a-f]{64}$/.test(expected)) throw new Error(`no SHA-256 for ${asset} in the checksums file`);

  const archive = await download(`${RELEASE_BASE}/${asset}`);
  const actual = sha256(archive);
  if (actual !== expected) throw new Error(`${asset}: SHA-256 mismatch (expected ${expected}, got ${actual}); refusing to install`);
  log(`stripe-mock: SHA-256 verified (${actual})`);

  mkdirSync(BIN_DIR, { recursive: true });
  // Unpack into a fresh, empty directory; only the verified binary is kept.
  const work = mkdtempSync(join(BIN_DIR, "unpack-"));
  try {
    const archivePath = join(work, asset);
    writeFileSync(archivePath, archive);
    const out = join(work, "out");
    mkdirSync(out);
    execFileSync("tar", ["-xf", archivePath, "-C", out], { stdio: "ignore" }); // bsdtar/GNU tar (Windows 10+ tar reads zip too)
    const binary = findFile(out, EXE_NAME);
    if (!binary) throw new Error(`${asset} does not contain ${EXE_NAME}`);
    mkdirSync(INSTALL_DIR, { recursive: true });
    renameSync(binary, exePath);
    chmodSync(exePath, 0o755);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
  log(`stripe-mock: installed ${exePath}`);
  return exePath;
}

/** True when something on `port` answers like stripe-mock. */
export async function stripeMockIsUp(port = STRIPE_MOCK_HTTP_PORT): Promise<boolean> {
  try {
    const res = await fetch(`http://localhost:${port}/v1/payment_intents?limit=1`, {
      headers: { Authorization: "Bearer sk_test_123" },
      signal: AbortSignal.timeout(1500),
    });
    if (!res.ok) return false;
    const body = (await res.json()) as { object?: unknown };
    return body.object === "list";
  } catch {
    return false;
  }
}

export interface RunningStripeMock {
  /** True when an already-running stripe-mock was found (and will be left running by stop()). */
  reused: boolean;
  baseUrl: string;
  stop(): Promise<void>;
}

/** Use a stripe-mock already listening on :4611, or install and start one. */
export async function ensureStripeMock(opts: { quiet?: boolean; log?: (msg: string) => void } = {}): Promise<RunningStripeMock> {
  const log = opts.log ?? console.log;
  const baseUrl = `http://localhost:${STRIPE_MOCK_HTTP_PORT}`;
  if (await stripeMockIsUp()) return { reused: true, baseUrl, stop: async () => {} };

  const exe = await installStripeMock(log);
  const child: ChildProcess = spawn(exe, ["-http-port", String(STRIPE_MOCK_HTTP_PORT), "-https-port", String(STRIPE_MOCK_HTTPS_PORT)], {
    stdio: opts.quiet ? "ignore" : ["ignore", "inherit", "inherit"],
  });
  let exited = false;
  // Don't leave an orphaned stripe-mock behind if this process exits without calling stop().
  const killOnExit = () => child.kill("SIGTERM");
  process.once("exit", killOnExit);
  child.once("exit", () => {
    exited = true;
    process.off("exit", killOnExit);
  });
  const stop = async (): Promise<void> => {
    if (exited) return;
    const gone = new Promise<void>((resolve) => child.once("exit", () => resolve()));
    child.kill("SIGTERM");
    await Promise.race([gone, new Promise((r) => setTimeout(r, 3000))]);
    if (!exited) child.kill("SIGKILL");
  };
  const deadline = Date.now() + 20_000;
  while (Date.now() < deadline) {
    if (exited) throw new Error(`stripe-mock exited during startup (is port ${STRIPE_MOCK_HTTP_PORT} or ${STRIPE_MOCK_HTTPS_PORT} taken?)`);
    if (await stripeMockIsUp()) return { reused: false, baseUrl, stop };
    await new Promise((r) => setTimeout(r, 150));
  }
  await stop();
  throw new Error("stripe-mock did not become ready within 20 s");
}

async function main(): Promise<void> {
  const cmd = process.argv[2] ?? "run";
  if (cmd === "install") {
    console.log(await installStripeMock());
    return;
  }
  if (cmd !== "run") {
    console.error("usage: node scripts/stripe-mock.ts [run|install]");
    process.exit(2);
  }
  if (await stripeMockIsUp()) {
    console.log(`stripe-mock is already running on http://localhost:${STRIPE_MOCK_HTTP_PORT}`);
    return;
  }
  const exe = await installStripeMock();
  console.log(`stripe-mock: http://localhost:${STRIPE_MOCK_HTTP_PORT}  https://localhost:${STRIPE_MOCK_HTTPS_PORT}  (Ctrl-C to stop)`);
  const child = spawn(exe, ["-http-port", String(STRIPE_MOCK_HTTP_PORT), "-https-port", String(STRIPE_MOCK_HTTPS_PORT)], { stdio: "inherit" });
  for (const sig of ["SIGINT", "SIGTERM"] as const) process.on(sig, () => child.kill(sig));
  child.on("exit", (code, signal) => process.exit(code ?? (signal ? 0 : 1)));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main().catch((err: unknown) => {
    console.error(err instanceof Error ? err.message : err);
    process.exit(1);
  });
}
