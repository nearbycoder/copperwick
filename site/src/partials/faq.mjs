// FAQ entries for the home page (also emitted as FAQPage structured data).

export function faqItems(ctx) {
  const u = (p) => ctx.url(p);
  return [
    {
      q: 'How does the free trial work?',
      a: `<p>Download Copperwick and use it for 14 days with every feature switched on. There’s no account to create and no card to enter. When you’re ready, buy a license and paste it in. Everything you set up during the trial stays exactly where it is.</p>`,
    },
    {
      q: 'What happens when the trial ends?',
      a: `<p>Copperwick becomes read-only until you activate it. You can still open your ledger, view your budgets and reports, and export everything to CSV or JSON. Importing and editing are locked until you add a license. Your data is never deleted or held back.</p>`,
    },
    {
      q: 'Can I get a refund?',
      a: `<p>Yes. If Copperwick isn’t right for you, email us within 14 days of buying, from the address on your receipt, and we’ll refund you in full. No questions asked. See the <a href="${u('refunds/')}">refund policy</a>.</p>`,
    },
    {
      q: 'Which computers does it run on?',
      a: `<p>macOS on Apple silicon and Intel (one universal download), Windows 10 and 11 (64-bit, installer or portable zip), and 64-bit Linux (AppImage, or a .deb for Debian and Ubuntu). The <a href="${u('download/')}">download page</a> lists every file and the system requirements.</p>`,
    },
    {
      q: 'Is my financial data really private?',
      a: `<p>Yes. Your data never leaves your computer: there’s no account, no telemetry and no cloud sync, and Copperwick works fully offline. The database is encrypted on disk, with an optional passphrase. The app makes only two network requests: an optional update check against this website, which you can turn off, and, only if you choose it, the one-time AI model download from Hugging Face. Neither includes any of your data.</p>`,
    },
    {
      q: 'Can I get my data out?',
      a: `<p>Any time. Export your transactions and the rest of your ledger to CSV or JSON, including after the trial ends. Copperwick also makes automatic local backups.</p>`,
    },
    {
      q: 'Which banks and files work?',
      a: `<p>Any bank or card provider that lets you download your transactions as CSV, OFX, QFX or QIF, which covers most of them. The import wizard detects common layouts automatically; for anything unusual, you map the columns once and Copperwick remembers that bank. There are no bank logins and no aggregator: you download the file and drop it in.</p>`,
    },
    {
      q: 'How big is the AI model, and where does it come from?',
      a: `<p>Categorizing and the built-in question parser need no download. For freer questions you can add a language model (Qwen3, Apache-2.0): Copperwick downloads it from Hugging Face only when you choose to, checks it against its checksum, and suggests a size for your computer’s memory, from 0.6 GB to 2.5 GB. After that it runs entirely on your computer, offline. You can also import a model file you already have.</p>`,
    },
    {
      q: 'How do updates work?',
      a: `<p>Every 1.x update is included in your license. Copperwick can check this website for new versions (a small signed file); you can turn that off and check the <a href="${u('changelog/')}">changelog</a> yourself instead.</p>`,
    },
    {
      q: 'Can I use one license on more than one computer?',
      a: `<p>Yes. One license covers your own computers, on any mix of macOS, Windows and Linux. You can deactivate a computer or move your license to a new one from inside the app.</p>`,
    },
    {
      q: 'Why does my computer warn me when I open it?',
      a: `<p>These pre-release builds aren’t code-signed yet, so macOS Gatekeeper and Windows SmartScreen show a warning the first time you open Copperwick. The <a href="${u('download/#first-launch')}">download page</a> shows how to open it anyway. The warnings go away once code signing is set up.</p>`,
    },
    {
      q: 'Lost your license key?',
      a: `<p>Enter the email you bought with on the <a href="${u('recover/')}">recover license</a> page and we’ll email your key again.</p>`,
    },
  ];
}
