// FAQ entries for the home page (also emitted as FAQPage structured data).

import { esc } from './util.mjs';

export function faqItems(ctx) {
  const u = (p) => ctx.url(p);
  const rel = ctx.release;
  return [
    {
      q: 'Is Copperwick really free?',
      a: `<p>Yes. Copperwick is completely free and open source under the <a href="${esc(rel.licenseUrl)}">MIT License</a>. Every feature is included with no time limits, no paywall, no account, and no subscription. You can download a ready-to-run installer or build it yourself from <a href="${esc(rel.sourceUrl)}">GitHub</a>.</p>`,
    },
    {
      q: 'Why does my computer warn me when I open it?',
      a: `<p>Copperwick’s open-source releases aren’t signed with a paid Apple Developer ID or Windows Authenticode certificate yet, so macOS Gatekeeper and Windows SmartScreen show a one-time warning the first time you open a freshly downloaded build. On macOS, open <strong>System Settings → Privacy &amp; Security → Open Anyway</strong>. On Windows, click <strong>More info → Run anyway</strong>. Every file also ships with a SHA-256 checksum on the <a href="${u('download/#first-launch')}">download page</a>.</p>`,
    },
    {
      q: 'Is my financial data really private?',
      a: `<p>Yes. Your ledger, bank statements, categorizer model, and Ask questions never leave your computer. There is no account, no bank login, no cloud sync, and no telemetry. The database is encrypted on disk with SQLCipher (AES-256), with an optional Argon2id passphrase. You can inspect every line of code on <a href="${esc(rel.sourceUrl)}">GitHub</a>.</p>`,
    },
    {
      q: 'Which computers does it run on?',
      a: `<p>macOS 12+ on Apple silicon and Intel (one universal download), Windows 10 and 11 (64-bit installer or portable zip), and 64-bit Linux (AppImage or <code>.deb</code> for Debian and Ubuntu). The <a href="${u('download/')}">download page</a> lists every file, checksum, and system requirement.</p>`,
    },
    {
      q: 'Which banks and files work?',
      a: `<p>Any bank or card issuer that lets you download transactions as CSV, OFX, QFX, or QIF. The import wizard detects common international formats and encodings automatically; for unusual CSVs, map the columns once and Copperwick saves that bank’s layout for next time. Duplicates are skipped and transfers between your own accounts are matched automatically.</p>`,
    },
    {
      q: 'How does plain-English Ask work without sending data to the cloud?',
      a: `<p>Common questions are answered instantaneously by a built-in deterministic parser with zero download. For freer phrasing, you can optionally download a pinned Apache-2.0 Qwen3 model (0.6 GB to 2.5 GB, SHA-256 verified from Hugging Face) that runs locally via <code>llama.cpp</code>. The model never writes SQL and never touches your database — it produces a small grammar-constrained query plan that Copperwick compiles into read-only <code>SELECT</code> statements and shows alongside the answer.</p>`,
    },
    {
      q: 'Can I export my data or move it to another computer?',
      a: `<p>Any time. Export your transactions to CSV for spreadsheets, or export your entire ledger (accounts, rules, budgets, bills, goals, and net worth) to JSON. Copperwick also makes automatic encrypted daily backups. To move your encrypted database to a new computer, add a passphrase in Settings → Security, copy the data folder over, and unlock it on the new machine.</p>`,
    },
    {
      q: 'How do updates work?',
      a: `<p>By default, Copperwick checks a small Ed25519-signed manifest on this website at launch to see if a newer release is available. You can turn that off in Settings → About for a completely silent offline app and check the <a href="${u('changelog/')}">changelog</a> or <a href="${esc(rel.releasesUrl)}">GitHub Releases</a> whenever you like.</p>`,
    },
  ];
}
