import { esc } from '../partials/util.mjs';
import { icon } from '../partials/icons.mjs';
import { spendingOverTime, cashFlow, byCategory } from '../partials/charts.mjs';
import { vault } from '../partials/vault.mjs';
import { faqItems } from '../partials/faq.mjs';

export const meta = {
  path: '',
  title: 'Copperwick — free, open-source private budgeting for Mac, Windows and Linux',
  ogTitle: 'Copperwick — Free. Open source. No account.',
  description:
    'A free, open-source, private budgeting app for macOS, Windows and Linux. Import bank files, budget locally, and ask questions in plain English with read-only SQL.',
  css: ['home'],
  ogImage: 'og-home.png',
};

/** Static text for an odometer: JS rolls the digits; without JS (or with reduced motion) this text shows as-is. */
function odo(value, { from, delay = 0, label } = {}) {
  const attrs = [`data-odometer`, from !== undefined ? `data-from="${from}"` : '', delay ? `data-delay="${delay}"` : '',
    label ? `data-label="${esc(label)}"` : ''].filter(Boolean).join(' ');
  return `<span class="odo" ${attrs}>${esc(value)}</span>`;
}

function plainText(html) {
  const entities = { amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'", nbsp: ' ' };
  return html.replace(/<[^>]+>/g, '').replace(/&(amp|lt|gt|quot|#39|nbsp);/g, (_, e) => entities[e]).replace(/\s+/g, ' ').trim();
}

function line(label, amount, { cls = '' } = {}) {
  return `<li class="receipt-line${cls ? ` ${cls}` : ''}"><span>${label}</span><span class="leader" aria-hidden="true"></span><span class="amt">${amount}</span></li>`;
}

/** Escape SQL and wrap keywords so they can be tinted. */
function highlightSql(sql) {
  return esc(sql).replace(/\b(SELECT|AS|SUM|COUNT|COALESCE|FROM|WHERE|AND|NOT|IS|NULL|IN|BETWEEN|GROUP BY|ORDER BY|LIMIT|DESC|ASC|lower)\b/g, '<span class="kw">$1</span>');
}

function hero(ctx) {
  const rel = ctx.release;
  const poster = ctx.picture('screen-overview-light.png', {
    dark: 'screen-overview-dark.png',
    alt: 'Copperwick’s overview: the month’s spending, income, savings and net worth, spending donut, 6-month cash flow, budget progress and upcoming bills.',
    sizes: '(min-width: 1260px) 1180px, calc(100vw - 2 * clamp(16px, 4vw, 40px))',
    eager: true,
  });
  const mp4 = ctx.mediaUrl('hero.mp4');
  const webm = ctx.mediaUrl('hero.webm');
  const quickFiles = rel.assets
    .map((a) => `<a class="quick-file" href="${esc(a.url)}" data-asset-download="${esc(a.platform)}">
      <span class="quick-file-os">${esc(a.platformName)}</span>
      <span class="quick-file-ext">.${esc(a.kind === 'appimage' ? 'AppImage' : a.kind)}</span>
      ${a.sizeLabel ? `<span class="quick-file-size">${esc(a.sizeLabel)}</span>` : ''}
    </a>`)
    .join('');

  return `<section class="hero ledger" aria-labelledby="hero-title">
  <div class="wrap">
    <div class="hero-top">
      <div class="hero-heading">
        <p class="platforms">
          <span class="chip chip--sage">MIT Open Source</span>
          <span class="chip">v${esc(rel.version)}</span>
          <span class="chip">macOS · Windows · Linux</span>
        </p>
        <h1 id="hero-title">Free. Open&nbsp;source. <br><span class="h1-accent">No&nbsp;account.</span></h1>
      </div>
      <div class="hero-copy">
        <p class="lede">A private budget that lives on your computer. Import the CSV, OFX, QFX or QIF files your bank already gives you, sort them locally, and ask questions in plain English — backed by read-only SQL.</p>
        <div class="cta-row">
          <a class="btn btn-primary btn-large" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download Copperwick</span></a>
          <a class="btn btn-secondary btn-large" href="${esc(rel.sourceUrl)}">${icon('github')}<span>View source on GitHub</span></a>
        </div>
        <p class="hero-note">
          <span data-download-meta>Version ${esc(rel.version)} · Free and open source (MIT).</span>
          <a href="${ctx.url('download/#first-launch')}">Unsigned first-launch help</a>
          · <a href="${esc(rel.checksumsUrl)}">SHA256SUMS</a>
          · <a href="${ctx.url('changelog/')}">Release notes</a>
        </p>
      </div>
    </div>
    <div class="hero-strip" aria-label="Direct downloads by platform">
      <span class="hero-strip-label">All platforms</span>
      <div class="hero-strip-files">${quickFiles}</div>
      <a class="hero-strip-more" href="${ctx.url('download/')}">Checksums &amp; details ${icon('arrow')}</a>
    </div>
    <figure class="hero-demo">
      <div class="hero-glow" aria-hidden="true"></div>
      <div class="window window--hero" data-hero>
        ${poster}
        <video class="hero-video" muted loop playsinline preload="none" width="1280" height="820" aria-hidden="true" tabindex="-1" data-hero-video>
          ${webm ? `<source src="${webm}" type="video/webm">` : ''}
          ${mp4 ? `<source src="${mp4}" type="video/mp4">` : ''}
        </video>
        <button class="demo-toggle" type="button" data-video-toggle hidden>
          ${icon('play', { className: 'icon-play' })}${icon('pause', { className: 'icon-pause' })}<span data-video-label>Play walkthrough</span>
        </button>
      </div>
      <figcaption class="sr-only">A walkthrough of Copperwick: overview, bank statement import with duplicate and transfer detection, monthly budgets, plain-English Ask with read-only SQL, and spending trends.</figcaption>
      <div class="receipt-wrap hero-receipt" aria-hidden="true">
        <div class="receipt">
          <p class="receipt-title">Import summary</p>
          <p class="receipt-sub">harbor-checking-november.csv</p>
          <hr class="receipt-rule">
          <ul class="receipt-lines">
            ${line('Rows in file', '12')}
            ${line('Duplicates skipped', '8')}
            ${line('Transfers matched', '1')}
            ${line('Sorted on-device', '2')}
          </ul>
          <hr class="receipt-rule">
          <ul class="receipt-lines">${line('Uploaded anywhere', '0 B', { cls: 'receipt-line--total' })}</ul>
        </div>
      </div>
    </figure>
  </div>
</section>`;
}

function tally() {
  const item = (value, unit, label, opts) => `<li class="counter">
      <p class="counter-value"><span class="counter-window">${odo(value, opts)}</span> <span class="counter-unit">${unit}</span></p>
      <p class="counter-label">${label}</p>
    </li>`;
  return `<section class="tally" aria-labelledby="tally-title">
  <div class="wrap">
    <h2 id="tally-title" class="sr-only">Copperwick by the numbers</h2>
    <ul class="tally-grid">
      ${item('0', 'bytes', 'of your financial data ever leave your device', { from: 9999 })}
      ${item('0', 'accounts', 'to create. No sign-up, no bank login', { from: 99, delay: 140 })}
      ${item('$0', 'forever', 'MIT open source. No trial, no subscription', { from: 99, delay: 280 })}
      ${item('3', 'platforms', 'Native Rust for macOS, Windows and Linux', { from: 0, delay: 420 })}
    </ul>
  </div>
</section>`;
}

function featureImport(ctx) {
  return `<section class="feature" aria-labelledby="f-import">
  <div class="wrap feature-grid">
    <div class="feature-copy">
      <p class="kicker">01 · Import</p>
      <h2 id="f-import">Bring the files your bank already gives&nbsp;you.</h2>
      <p class="lede">Download a statement from your bank’s website and drop it in. The import wizard recognises international encodings and layouts, remembers each bank’s columns, and keeps your ledger clean.</p>
      <ul class="ticks">
        <li>${icon('check')}<span><strong>No bank logins.</strong> No credentials handed over and no third-party aggregator in the middle. You download a file; Copperwick reads it locally.</span></li>
        <li>${icon('check')}<span><strong>Remembered per bank.</strong> Adjust columns or inverted credit-card signs once, and Copperwick reuses that layout next month.</span></li>
        <li>${icon('check')}<span><strong>No double counting.</strong> Duplicate rows are skipped automatically, transfers between your own accounts are matched, and every import can be undone.</span></li>
      </ul>
      <p class="file-tags"><span class="sr-only">Supported formats:</span> <span class="file-tag">CSV</span> <span class="file-tag">OFX</span> <span class="file-tag">QFX</span> <span class="file-tag">QIF</span></p>
    </div>
    <div class="feature-visual">
      <figure class="shot">
        <span class="shot-tab" aria-hidden="true">Import · Review</span>
        <div class="window">${ctx.picture('screen-import-light.png', { dark: 'screen-import-dark.png', alt: 'Copperwick import review showing 4 new transactions to import, 8 duplicates skipped, 1 transfer matched, and auto-categorized rows.', sizes: '(min-width: 1100px) 640px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
        <figcaption>Every duplicate, transfer match, and balance check is shown before anything is written.</figcaption>
      </figure>
    </div>
  </div>
</section>`;
}

function featureBudget(ctx) {
  const env = (name, spent, budget, i) => {
    const pct = Math.min(100, Math.round((spent / budget) * 100));
    const over = spent > budget;
    return `<li class="envelope${over ? ' envelope--over' : ''}" style="--pct:${pct}%;--i:${i}">
        <span class="envelope-name">${name}</span>
        <span class="envelope-amt">$${spent} <span class="fine">of $${budget}</span></span>
        <span class="envelope-track" aria-hidden="true"><span class="envelope-fill"></span></span>
        ${over ? `<span class="envelope-flag">${icon('alert')} $${spent - budget} over</span>` : `<span class="envelope-left">$${budget - spent} left</span>`}
      </li>`;
  };
  return `<section class="feature feature--flip" aria-labelledby="f-budget">
  <div class="wrap feature-grid">
    <div class="feature-copy">
      <p class="kicker">02 · Sort &amp; budget</p>
      <h2 id="f-budget">It learns how you sort things.</h2>
      <p class="lede">A fast on-device classifier suggests categories from day one and retrains locally from every correction you make — with zero downloads. Plain rules handle recurring payees with live previews.</p>
      <ul class="ticks">
        <li>${icon('check')}<span><strong>Monthly budgets.</strong> Set a calm cap per category, edit any cell inline, or fill from historical averages in one click.</span></li>
        <li>${icon('check')}<span><strong>Or zero-based envelopes.</strong> Switch to envelope mode to assign income to categories with automatic month-to-month carry-over.</span></li>
        <li>${icon('check')}<span><strong>Rules you can read.</strong> Every merchant rule is plain, editable, previewed before saving, and completely yours.</span></li>
      </ul>
    </div>
    <div class="feature-visual">
      <figure class="shot">
        <span class="shot-tab" aria-hidden="true">Budget</span>
        <div class="window">${ctx.picture('screen-budget-light.png', { dark: 'screen-budget-dark.png', alt: 'Copperwick budget screen showing monthly category limits, spent totals, and remaining balances.', sizes: '(min-width: 1100px) 640px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
        <figcaption>Monthly category limits, with zero-based envelopes one toggle away.</figcaption>
      </figure>
      <div class="receipt-wrap envelope-card" data-reveal aria-hidden="true">
        <div class="receipt">
          <p class="receipt-title">November envelopes</p>
          <hr class="receipt-rule">
          <ul class="envelopes">
            ${env('Groceries', 482, 550, 0)}
            ${env('Utilities', 169, 220, 1)}
            ${env('Restaurants', 319, 250, 2)}
          </ul>
        </div>
      </div>
    </div>
  </div>
</section>`;
}

const ASK_EXAMPLES = [
  {
    id: 'groceries',
    chip: 'Groceries: Oct vs Sep',
    q: 'What did I spend on groceries in October vs September?',
    answer: 'You spent <strong>$427.07</strong> on Groceries in October 2026. That’s <strong>down $266.21 (-38%)</strong> from September ($693.28).',
    sub: 'Read-only query for October (September uses the same template)',
    sql: `SELECT COALESCE(-SUM(amount_base), 0) AS value,
       COUNT(*) AS n
  FROM qa_transactions
 WHERE date BETWEEN '2026-10-01' AND '2026-10-31'
   AND is_transfer = 0 AND is_income = 0
   AND (lower(category) IN (lower('Groceries')))`,
    cols: ['month', 'value', 'n'],
    rows: [['2026-10', '$427.07', '6'], ['2026-09', '$693.28', '7']],
    matchTitle: 'Matching transactions, October',
    matches: [
      ['Oct 30 · Saturday Farmers Market', '$124.90'],
      ['Oct 7 · Saturday Farmers Market', '$79.49'],
      ['Oct 13 · Greenleaf Grocers', '$64.22'],
      ['Oct 19 · Fernwood Market', '$58.00'],
      ['+ 2 more', '…'],
    ],
  },
  {
    id: 'saved',
    chip: 'Saved last month',
    q: 'How much did I save last month?',
    answer: 'You brought in <strong>$1,795.51 more</strong> than you spent in October 2026 across 46 transactions.',
    sub: 'Net income minus spending across non-transfer rows',
    sql: `SELECT COALESCE(SUM(amount_base), 0) AS value,
       COUNT(*) AS n
  FROM qa_transactions
 WHERE date BETWEEN '2026-10-01' AND '2026-10-31'
   AND is_transfer = 0`,
    cols: ['period', 'net saved', 'txns'],
    rows: [['October 2026', '+$1,795.51', '46']],
    matchTitle: 'Largest entries, October',
    matches: [
      ['Oct 23 · Halcyon Labs Payroll', '+$2,846.12'],
      ['Oct 9 · Halcyon Labs Payroll', '+$2,846.12'],
      ['Oct 1 · Northgate Property Mgmt', '-$1,850.00'],
      ['Oct 20 · Harbor CU Auto Loan', '-$385.00'],
      ['+ 42 more', '…'],
    ],
  },
  {
    id: 'merchants',
    chip: 'Top 5 merchants',
    q: 'Top 5 merchants this year',
    answer: 'Your top merchant (2026 so far) was <strong>Northgate Property Mgmt</strong> at <strong>$20,350.00</strong>.',
    sub: 'Grouped by cleaned merchant name, excluding transfers',
    sql: `SELECT merchant, COUNT(*) AS n,
       COALESCE(-SUM(amount_base), 0) AS total
  FROM qa_transactions
 WHERE date BETWEEN '2026-01-01' AND '2026-11-28'
   AND is_transfer = 0 AND is_income = 0
 GROUP BY merchant ORDER BY total DESC LIMIT 5`,
    cols: ['merchant', 'visits', 'total'],
    rows: [
      ['Northgate Property Mgmt', '11×', '$20,350.00'],
      ['Harbor CU Auto Loan', '11×', '$4,235.00'],
      ['Saturday Farmers Market', '28×', '$2,618.40'],
    ],
    matchTitle: 'Query sandbox',
    matches: [
      ['SQLite mode', 'READ_ONLY'],
      ['PRAGMA query_only', 'ON'],
      ['Write statements', 'Denied'],
    ],
  },
];

function renderAskPanel(ex, active) {
  const head = ex.cols.map((c) => `<th scope="col">${esc(c)}</th>`).join('');
  const body = ex.rows.map((r) => `<tr>${r.map((c) => `<td>${esc(c)}</td>`).join('')}</tr>`).join('');
  const matches = ex.matches.map(([l, a]) => line(esc(l), esc(a))).join('');
  return `<div class="ask-panel${active ? ' is-active' : ''}" data-ask-panel="${esc(ex.id)}"${active ? '' : ' hidden'}>
    <div class="ask-bubble ask-bubble--q">
      <p class="ask-who">You asked</p>
      <p class="ask-text"><span class="sr-only">${esc(ex.q)}</span><span class="ask-typed" aria-hidden="true"${active ? ` data-typed="${esc(ex.q)}"` : ''}>${esc(ex.q)}</span></p>
    </div>
    <div class="ask-bubble ask-bubble--a">
      <p class="ask-who">${icon('chip')} Copperwick, on this computer</p>
      <p>${ex.answer}</p>
    </div>
    <div class="receipt-wrap ask-work">
      <div class="receipt">
        <p class="receipt-title">Shown work</p>
        <p class="receipt-sub">${esc(ex.sub)}</p>
        <hr class="receipt-rule">
        <pre class="ask-sql"><code>${highlightSql(ex.sql)}</code></pre>
        <hr class="receipt-rule">
        <table class="ask-result">
          <caption class="sr-only">Query result</caption>
          <thead><tr>${head}</tr></thead>
          <tbody>${body}</tbody>
        </table>
        <hr class="receipt-rule">
        <p class="receipt-sub ask-matches-title">${esc(ex.matchTitle)}</p>
        <ul class="receipt-lines">${matches}</ul>
      </div>
      <span class="stamp stamp--small" data-reveal="manual" style="--stamp-rot:8deg">Read only</span>
    </div>
  </div>`;
}

function featureAsk(ctx) {
  const tabs = ASK_EXAMPLES.map((ex, i) => `<button class="ask-tab${i === 0 ? ' is-active' : ''}" type="button" role="tab" aria-selected="${i === 0 ? 'true' : 'false'}" data-ask-tab="${esc(ex.id)}">${esc(ex.chip)}</button>`).join('');
  return `<section class="feature feature--ask" aria-labelledby="f-ask">
  <div class="wrap">
    <div class="ask-head">
      <p class="kicker">03 · Ask</p>
      <h2 id="f-ask">Ask in plain English. It shows its&nbsp;work.</h2>
      <p class="lede">Type a question the way you’d ask a friend. Copperwick turns it into a read-only query (using its built-in parser, or an optional on-device Qwen3 model for freer questions), runs it locally, and shows the exact SQL and matching transactions beside the answer. It can read your ledger. It can never change it.</p>
    </div>
    <div class="ask-tabs" role="tablist" aria-label="Sample questions">${tabs}</div>
    <div class="ask-grid">
      <div class="ask-demo" data-ask data-reveal>
        ${ASK_EXAMPLES.map((ex, i) => renderAskPanel(ex, i === 0)).join('\n')}
      </div>
      <figure class="shot ask-shot">
        <span class="shot-tab" aria-hidden="true">Ask · Read-only SQL</span>
        <div class="window">${ctx.picture('screen-ask-light.png', { dark: 'screen-ask-dark.png', alt: 'Copperwick answering a plain-English groceries comparison with the Read-only SQL badge, Copy SQL button, and query card.', sizes: '(min-width: 1100px) 600px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
        <figcaption>Every answer includes the exact read-only SQL, Copy SQL, and every matching transaction.</figcaption>
      </figure>
    </div>
  </div>
</section>`;
}

function featureReports(ctx) {
  return `<section class="feature feature--reports" aria-labelledby="f-reports">
  <div class="wrap">
    <div class="reports-head">
      <div>
        <p class="kicker">04 · Reports</p>
        <h2 id="f-reports">See where it all goes.</h2>
      </div>
      <p class="lede">Spending by category, by merchant and over time. Cash flow month by month. Trends with a clear average reference line. Every chart is drawn from your own ledger, right on your machine.</p>
    </div>
    <div class="charts">
      ${spendingOverTime()}
      ${cashFlow()}
      ${byCategory()}
    </div>
    <p class="fine charts-note">Interactive example charts drawn from the sample household.</p>
    <figure class="shot reports-shot">
      <span class="shot-tab" aria-hidden="true">Reports</span>
      <div class="window">${ctx.picture('screen-reports-light.png', { dark: 'screen-reports-dark.png', alt: 'Copperwick reports showing spending by category donut and ranked breakdown.', sizes: '(min-width: 1260px) 1180px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
    </figure>
  </div>
</section>`;
}

function everyday(ctx) {
  const card = (ic, title, text) => `<li class="ledger-card">${icon(ic)}<h3>${title}</h3><p>${text}</p></li>`;
  return `<section class="section everyday" aria-labelledby="everyday-title">
  <div class="wrap">
    <div class="everyday-grid">
      <div class="everyday-copy">
        <p class="kicker">And the everyday things</p>
        <h2 id="everyday-title">The whole picture, on one desk.</h2>
        <p class="lede">The bills that come round every month, the goals you’re building towards, and what it all adds up to. Crafted in warm paper light and calm walnut dark.</p>
      </div>
      <div class="compare" data-compare>
        <div class="compare-frame">
          <div class="compare-img compare-img--light">${ctx.picture('screen-overview-light.png', { alt: 'Copperwick overview in light mode showing monthly spending, income, savings and net worth.', sizes: '(min-width: 1100px) 680px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
          <div class="compare-img compare-img--dark">${ctx.picture('screen-overview-dark.png', { alt: 'The same Copperwick overview in dark mode.', sizes: '(min-width: 1100px) 680px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
          <div class="compare-handle" aria-hidden="true"><span>${icon('contrast')}</span></div>
          <label class="compare-control">
            <span class="sr-only">Compare light and dark mode</span>
            <input type="range" min="0" max="100" value="50" step="1" aria-valuetext="Half light, half dark" data-compare-range>
          </label>
        </div>
        <p class="fine compare-caption">Light and dark mode, side by side. Drag the handle to compare.</p>
      </div>
    </div>
    <ul class="ledger-cards">
      ${card('calendar', 'Recurring bills', 'Automatically detected from your history, with due-tomorrow reminders.')}
      ${card('target', 'Savings goals', 'Set a target amount and date, link an account, and track progress calmly.')}
      ${card('scale', 'Net worth', 'Cash, cards, savings, and manual assets or debts on a 12-month trajectory.')}
      ${card('globe', 'Multiple currencies', 'Keep every account in its real currency with offline dated exchange rates.')}
      ${card('archive', 'Backups & export', 'Automatic encrypted daily backups, plus one-click CSV and full JSON export.')}
      ${card('sparkle', 'Sample household', 'Explore eighteen months of realistic sample data before importing a single file.')}
    </ul>
  </div>
</section>`;
}

function privacy() {
  const point = (ic, title, text) => `<li>${icon(ic)}<div><h3>${title}</h3><p>${text}</p></div></li>`;
  return `<section class="band privacy" id="privacy" aria-labelledby="privacy-title">
  <div class="wrap">
    <div class="privacy-head">
      <p class="kicker">Privacy</p>
      <h2 id="privacy-title">Your finances never leave your&nbsp;computer.</h2>
      <p class="lede">There’s no Copperwick account and no cloud to sync to. Your ledger lives in an encrypted SQLCipher database on your own disk, and the AI that reads it lives there too.</p>
    </div>
    <div class="privacy-grid">
      ${vault()}
      <div class="privacy-points">
        <ul class="points">
          ${point('wifiOff', 'No account. No telemetry. Works offline.', 'Copperwick doesn’t track what you do or phone home, and it works completely offline.')}
          ${point('lock', 'SQLCipher AES-256 on disk', 'Encrypted at rest with your OS keychain or an optional Argon2id passphrase that never touches disk.')}
          ${point('chip', 'Local AI with a read-only sandbox', 'Categorizing is built in. Optional Qwen3 weights download only on request, verify by SHA-256, and never hold a database write handle.')}
          ${point('code', 'Open source — verify every line', 'Published under the MIT License so anyone can inspect the encryption, SQL sandbox, and network code.')}
        </ul>
        <div class="receipt-wrap network-receipt">
          <div class="receipt">
            <p class="receipt-title">Every network request Copperwick makes</p>
            <hr class="receipt-rule">
            <ol class="receipt-lines">
              <li class="receipt-line request"><span><strong>Signed update check</strong><br><span class="fine">GitHub Pages manifest · Ed25519-verified · toggle off in Settings</span></span></li>
              <li class="receipt-line request"><span><strong>AI model download</strong><br><span class="fine">Hugging Face · only when you click Download · SHA-256 verified</span></span></li>
            </ol>
            <hr class="receipt-rule">
            <p class="receipt-note">That’s the complete list. Your transactions are never part of either.</p>
          </div>
        </div>
      </div>
    </div>
  </div>
</section>`;
}

function openSourceDownload(ctx) {
  const rel = ctx.release;
  const rows = rel.assets
    .map((a) => `<li class="dl-row">
      <div class="dl-row-main">
        <span class="dl-row-title">${esc(a.label)}</span>
        <span class="dl-row-meta">${esc(a.name)}${a.sizeLabel ? ` · ${esc(a.sizeLabel)}` : ''}</span>
      </div>
      <a class="btn btn-secondary btn-small" href="${esc(a.url)}" data-asset-download="${esc(a.platform)}">${icon('download')}<span>Download</span></a>
    </li>`)
    .join('\n');

  return `<section class="section opensource ledger" id="open-source" aria-labelledby="os-title">
  <div class="wrap">
    <div class="pricing-head">
      <p class="kicker">Free &amp; open source</p>
      <h2 id="os-title">Own your budget. Literally.</h2>
      <p class="lede">Copperwick is MIT-licensed software written in Rust. Download a native build for your OS, verify its checksum, or compile it yourself from source.</p>
    </div>
    <div class="os-showcase-grid">
      <div class="price-card">
        <div class="receipt-wrap">
          <div class="receipt" data-reveal>
            <p class="receipt-title">Copperwick</p>
            <p class="receipt-sub">MIT License · Version ${esc(rel.version)}</p>
            <p class="price-big"><span class="price-now">$${odo('0', { from: 99 })}</span></p>
            <p class="price-caption">Free forever · No account required</p>
            <hr class="receipt-rule">
            <ul class="receipt-lines">
              ${line('Every feature', 'included')}
              ${line('Monthly renewal', '$0.00')}
              ${line('Bank logins required', 'none')}
              ${line('macOS, Windows &amp; Linux', 'included')}
              ${line('Full Rust source code', 'MIT')}
            </ul>
            <hr class="receipt-rule">
            <ul class="receipt-lines">${line('Total due', '$0.00', { cls: 'receipt-line--total' })}</ul>
            <div class="barcode" aria-hidden="true"></div>
          </div>
          <span class="stamp stamp--open" data-reveal>Open source<small>Free forever</small></span>
        </div>
        <div class="price-actions">
          <a class="btn btn-primary btn-large" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download Copperwick</span></a>
          <a class="btn btn-secondary btn-large" href="${esc(rel.sourceUrl)}">${icon('github')}<span>View source on GitHub</span></a>
        </div>
      </div>
      <div class="dl-ledger-card">
        <div class="dl-ledger-head">
          <div>
            <h3>Version ${esc(rel.version)} downloads</h3>
            <p class="fine">Released ${esc(rel.dateLabel)} · Stable links from GitHub Releases</p>
          </div>
          <div class="dl-ledger-links">
            <a href="${esc(rel.checksumsUrl)}">SHA256SUMS.txt</a>
            <a href="${ctx.url('changelog/')}">Release notes</a>
          </div>
        </div>
        <ul class="dl-rows">
          ${rows}
        </ul>
        <div class="unsigned-box">
          <p class="unsigned-title">${icon('shield')}<span>First launch of an unsigned build</span></p>
          <ul class="unsigned-steps">
            <li><strong>macOS:</strong> Drag to Applications, open once, then go to <em>System Settings → Privacy &amp; Security → Open Anyway</em>.</li>
            <li><strong>Windows:</strong> On SmartScreen (“Windows protected your PC”), click <em>More info → Run anyway</em>.</li>
            <li><strong>Linux:</strong> Make the AppImage executable (<code>chmod +x</code>) and run it, or install the <code>.deb</code> with <code>apt</code>.</li>
          </ul>
          <p class="fine"><a href="${ctx.url('download/#first-launch')}">Full first-launch instructions &amp; SHA-256 verification ${icon('arrow')}</a></p>
        </div>
      </div>
    </div>
  </div>
</section>`;
}

function faq(ctx) {
  const items = faqItems(ctx)
    .map((item, i) => `<details class="faq-item"${i === 0 ? ' open' : ''}>
      <summary><span>${item.q}</span>${icon('arrow', { className: 'faq-icon' })}</summary>
      <div class="faq-answer">${item.a}</div>
    </details>`)
    .join('\n');
  return `<section class="section faq" id="faq" aria-labelledby="faq-title">
  <div class="wrap faq-grid">
    <div class="faq-head">
      <p class="kicker">Questions</p>
      <h2 id="faq-title">Good questions, plain answers.</h2>
      <p class="muted">Need first-launch steps or checksums? Visit the <a href="${ctx.url('download/')}">download page</a>, read our <a href="${ctx.url('privacy/')}">privacy guarantees</a>, or browse the <a href="${esc(ctx.release.sourceUrl)}">source on GitHub</a>.</p>
    </div>
    <div class="faq-list">
${items}
    </div>
  </div>
</section>`;
}

function closing(ctx) {
  const rel = ctx.release;
  return `<section class="closing band" aria-labelledby="closing-title">
  <div class="wrap closing-inner">
    <div>
      <h2 id="closing-title">Start with the sample household.</h2>
      <p class="lede">Copperwick ships with eighteen months of realistic fictional data so you can explore budgets, reports, and read-only Ask queries before importing a single file of your own.</p>
    </div>
    <div class="closing-actions">
      <div class="cta-row">
        <a class="btn btn-primary btn-large" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download Copperwick</span></a>
        <a class="btn btn-band-ghost btn-large" href="${esc(rel.sourceUrl)}">${icon('github')}<span>GitHub</span></a>
      </div>
      <p class="fine"><span data-download-meta>Free, open source (MIT). No account, no telemetry.</span></p>
    </div>
  </div>
</section>`;
}

export function render(ctx) {
  const jsonLd = [ctx.softwareJsonLd(), {
    '@context': 'https://schema.org',
    '@type': 'FAQPage',
    mainEntity: faqItems(ctx).map((item) => ({
      '@type': 'Question',
      name: item.q,
      acceptedAnswer: { '@type': 'Answer', text: plainText(item.a) },
    })),
  }];
  return {
    jsonLd,
    body: `${hero(ctx)}
${tally()}
<div id="features" class="features">
${featureImport(ctx)}
${featureBudget(ctx)}
${featureAsk(ctx)}
${featureReports(ctx)}
</div>
${everyday(ctx)}
${privacy()}
${openSourceDownload(ctx)}
${faq(ctx)}
${closing(ctx)}`,
  };
}
