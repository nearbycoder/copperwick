import { esc } from '../partials/util.mjs';

export const meta = {
  path: 'privacy/',
  title: 'Privacy — Copperwick',
  ogTitle: 'Copperwick Privacy — Everything stays on your computer',
  description:
    'Copperwick is free, open-source software designed so your financial data never leaves your computer. Zero accounts, zero telemetry, zero cookies.',
  css: ['pages'],
};

export function render(ctx) {
  const rel = ctx.release;
  return {
    body: `<section class="page-head ledger">
  <div class="wrap wrap--narrow">
    <p class="kicker">Privacy</p>
    <h1>Privacy by architecture</h1>
    <p class="lede">Copperwick is built so your financial data never leaves your computer. There is no account, no cloud sync, no bank aggregator, and no telemetry — and because Copperwick is open source, you can verify every claim in the code.</p>
    <p class="fine">Last updated December 1, 2026.</p>
  </div>
</section>
<section class="legal">
  <div class="wrap wrap--narrow prose">
    <h2>In short</h2>
    <ul>
      <li>Your accounts, transactions, imported bank statements, budgets, rules, goals, and Ask questions stay on your computer. We have no servers that store user data and no way to see it.</li>
      <li>The desktop app requires no account and sends no analytics, telemetry, crash reports, or advertising identifiers.</li>
      <li>This website sets no cookies, runs no analytics, and loads no third-party scripts or fonts.</li>
    </ul>

    <h2>The Copperwick desktop app</h2>
    <h3>What stays on your computer — all of it</h3>
    <p>Everything you enter or import lives in a single folder on your machine (<code>~/Library/Application Support/Copperwick</code> on macOS, <code>%APPDATA%\\Copperwick</code> or portable <code>Data\\</code> on Windows, and <code>~/.local/share/copperwick</code> on Linux).</p>
    <p>Your ledger (<code>copperwick.db</code>) is encrypted at rest with <strong>SQLCipher (AES-256)</strong>. Its key is kept in your OS credential store (macOS Keychain, Windows Credential Manager, or Linux Secret Service), in a private owner-only key file if no keyring is available, or derived on the fly from your optional passphrase using <strong>Argon2id</strong> (never written to disk). Automatic daily backups are encrypted the same way.</p>
    <p>Because we never receive a copy of your database or passphrase, we cannot access your finances — and if you set a passphrase and forget it, nobody can recover it.</p>

    <h3>The only network requests the app makes (both optional)</h3>
    <ol>
      <li><strong>Signed update check (enabled by default; toggle off in Settings → About).</strong> When Copperwick starts, it downloads a small Ed25519-signed manifest from <code>https://nearbycoder.github.io/copperwick-site/update-manifest.json</code> (hosted by GitHub Pages) to check whether a newer release exists. GitHub receives standard HTTP metadata (your IP address and the app version in the user agent) under <a href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement">GitHub’s privacy statement</a>. No financial or usage data is included. Turn this toggle off for a completely silent, zero-network app.</li>
      <li><strong>On-device AI model download (off until you choose it in Ask or Settings → On-device AI).</strong> If you opt into the optional Qwen3 language model for freer plain-English questions, Copperwick downloads a pinned GGUF weights file once from Hugging Face and verifies its SHA-256 digest before use. Hugging Face receives the download request under <a href="https://huggingface.co/privacy">Hugging Face’s privacy policy</a>. Your ledger and questions are never sent to Hugging Face, and you can instead import a GGUF file offline from disk.</li>
    </ol>

    <h3>Read-only AI sandbox</h3>
    <p>The optional Qwen3 model runs entirely offline via <code>llama.cpp</code>, has no network access, and never touches a database connection. It translates your question into a grammar-constrained JSON query plan, which Copperwick compiles into parameterised <code>SELECT</code> statements and executes on a strictly read-only SQLite connection.</p>

    <h2>This website</h2>
    <ul>
      <li><strong>No cookies, no analytics, no tracking.</strong> This static website sets zero cookies and loads zero third-party scripts, fonts, or tracking pixels.</li>
      <li><strong>Hosting and downloads.</strong> This website is hosted on GitHub Pages and the installers are served from <a href="${esc(rel.releasesUrl)}">GitHub Releases</a>. GitHub may log standard web server metadata (such as IP addresses) to operate and secure its infrastructure; we do not receive those logs.</li>
      <li><strong>Theme preference.</strong> If you click the light/dark toggle, your choice is stored only in your browser’s <code>localStorage</code> and never leaves your browser.</li>
    </ul>

    <h2>Open source &amp; contact</h2>
    <p>Copperwick’s full source code — including the encryption layer, SQL sandbox, and update checker — is publicly auditable at <a href="${esc(rel.sourceUrl)}">github.com/nearbycoder/copperwick</a>. To report a bug, open an issue on <a href="${esc(rel.issuesUrl)}">GitHub</a>; to report a security vulnerability privately, use <a href="${esc(rel.sourceUrl)}/security/advisories/new">GitHub Private Vulnerability Reporting</a>.</p>
  </div>
</section>`,
  };
}
