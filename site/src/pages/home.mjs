import { esc } from '../partials/util.mjs';
import { icon } from '../partials/icons.mjs';
import { spendingOverTime, cashFlow, byCategory } from '../partials/charts.mjs';
import { vault } from '../partials/vault.mjs';
import { faqItems } from '../partials/faq.mjs';

export const meta = {
  path: '',
  title: 'Copperwick — private, pay-once budgeting for Mac, Windows and Linux',
  ogTitle: 'Copperwick — your money, kept at home',
  description:
    'A private, local-first budgeting app for macOS, Windows and Linux. Import bank files, budget, and ask questions in plain English with on-device AI. $39 once, no subscription.',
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

function hero(ctx) {
  const poster = ctx.picture('hero-poster.png', {
    alt: 'Copperwick’s overview: the month’s spending, income and net worth, where the money went, cash flow, budget and upcoming bills.',
    sizes: '(min-width: 1260px) 1180px, calc(100vw - 2 * clamp(16px, 4vw, 40px))',
    eager: true,
  });
  const mp4 = ctx.mediaUrl('hero.mp4');
  const webm = ctx.mediaUrl('hero.webm');
  return `<section class="hero ledger" aria-labelledby="hero-title">
  <div class="wrap">
    <div class="hero-top">
      <div class="hero-heading">
        <p class="platforms"><span class="sr-only">Available for </span><span class="chip">macOS</span><span class="chip">Windows</span><span class="chip">Linux</span></p>
        <h1 id="hero-title">Your money, <span class="h1-accent">kept at home.</span></h1>
      </div>
      <div class="hero-copy">
        <p class="lede">Copperwick is a private budgeting app for <strong>Mac, Windows and Linux</strong>. Bring in the files your bank already gives you, let on-device AI sort them, and ask questions in plain English. Nothing leaves your computer.</p>
        <div class="cta-row">
          <a class="btn btn-primary btn-large" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download free trial</span></a>
          <a class="btn btn-secondary btn-large" href="${ctx.url('buy/')}">Buy for $39 <s class="price-was"><span class="sr-only">regular price</span> $59</s></a>
        </div>
        <p class="hero-note"><span data-download-meta>Free for 14 days, every feature included.</span> <a href="${ctx.url('download/')}" data-other-platforms>Other platforms</a></p>
      </div>
    </div>
    <figure class="hero-demo">
      <div class="hero-glow" aria-hidden="true"></div>
      <div class="window window--hero" data-hero>
        ${poster}
        <video class="hero-video" muted loop playsinline preload="none" width="1600" height="1000" aria-hidden="true" tabindex="-1" data-hero-video>
          ${webm ? `<source src="${webm}" type="video/webm">` : ''}
          ${mp4 ? `<source src="${mp4}" type="video/mp4">` : ''}
        </video>
        <button class="demo-toggle" type="button" data-video-toggle hidden>
          ${icon('play', { className: 'icon-play' })}${icon('pause', { className: 'icon-pause' })}<span data-video-label>Play the demo</span>
        </button>
      </div>
      <figcaption class="sr-only">A short, silent demo of Copperwick: importing a bank statement (eight rows already in the ledger are skipped, a transfer to savings is matched, new transactions are categorized) and asking a question in plain English.</figcaption>
      <div class="receipt-wrap hero-receipt" aria-hidden="true">
        <div class="receipt">
          <p class="receipt-title">Import summary</p>
          <p class="receipt-sub">harbor-checking-november.csv</p>
          <hr class="receipt-rule">
          <ul class="receipt-lines">
            ${line('Rows in the file', '12')}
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
      ${item('0', 'bytes', 'of your financial data ever reach us', { from: 9999 })}
      ${item('0', 'accounts', 'to create. No sign-up, no login', { from: 99, delay: 150 })}
      ${item('3', 'platforms', 'Mac, Windows and Linux on one license', { from: 0, delay: 300 })}
      ${item('1', 'payment', '$39, once. No subscription', { from: 9, delay: 450 })}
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
      <p class="lede">Download a statement file from your bank’s website and drop it in. The import wizard recognises common formats, remembers how each bank lays out its columns, and keeps your ledger tidy.</p>
      <ul class="ticks">
        <li>${icon('check')}<span><strong>No bank logins.</strong> No passwords handed over and no aggregator in the middle. You download a file; Copperwick reads it.</span></li>
        <li>${icon('check')}<span><strong>Set up once per bank.</strong> Map the columns the first time, and Copperwick saves that mapping for next month’s file.</span></li>
        <li>${icon('check')}<span><strong>No double counting.</strong> Duplicates are detected, and transfers between your own accounts are matched up.</span></li>
      </ul>
      <p class="file-tags"><span class="sr-only">Supported formats:</span> <span class="file-tag">CSV</span> <span class="file-tag">OFX</span> <span class="file-tag">QFX</span> <span class="file-tag">QIF</span></p>
    </div>
    <div class="feature-visual">
      <figure class="shot">
        <span class="shot-tab" aria-hidden="true">Import</span>
        <div class="window">${ctx.picture('screen-import.png', { alt: 'The Copperwick import wizard reading a bank’s CSV export: each column mapped to date, payee or amount, with a preview of the cleaned-up transactions.', sizes: '(min-width: 1100px) 640px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
        <figcaption>The import wizard previews every row before anything is saved.</figcaption>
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
      <p class="lede">A small machine-learning model built into Copperwick suggests a category for every transaction and learns from each correction you make, with nothing to download. Rules take care of the payees you always file the same way.</p>
      <ul class="ticks">
        <li>${icon('check')}<span><strong>Monthly budgets.</strong> Set a simple limit per category and see where each one stands.</span></li>
        <li>${icon('check')}<span><strong>Or envelopes.</strong> Prefer zero-based budgeting? Turn on envelopes and assign your income before you spend it.</span></li>
        <li>${icon('check')}<span><strong>Rules you can read.</strong> Payee and category rules are plain, editable and yours.</span></li>
      </ul>
    </div>
    <div class="feature-visual">
      <figure class="shot">
        <span class="shot-tab" aria-hidden="true">Budget</span>
        <div class="window">${ctx.picture('screen-budget.png', { alt: 'Copperwick’s budget screen showing monthly category budgets with spent and remaining amounts.', sizes: '(min-width: 1100px) 640px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
        <figcaption>Monthly category budgets, with envelope budgeting one switch away.</figcaption>
      </figure>
      <div class="receipt-wrap envelope-card" data-reveal aria-hidden="true">
        <div class="receipt">
          <p class="receipt-title">November envelopes</p>
          <hr class="receipt-rule">
          <ul class="envelopes">
            ${env('Groceries', 412, 500, 0)}
            ${env('Transport', 96, 150, 1)}
            ${env('Dining out', 138, 120, 2)}
          </ul>
        </div>
      </div>
    </div>
  </div>
</section>`;
}

/** Escape SQL and wrap keywords so they can be tinted. */
function highlightSql(sql) {
  return esc(sql).replace(/\b(SELECT|AS|SUM|COUNT|COALESCE|FROM|WHERE|AND|NOT|IS|NULL|IN|BETWEEN|lower)\b/g, '<span class="kw">$1</span>');
}

function featureAsk(ctx) {
  const q = 'What did I spend on groceries in October vs September?';
  // Copied from the app's "Show work" for this question on the sample household (one query per
  // month; the unconverted-currency column is left out here for width).
  const sql = `SELECT COALESCE(-SUM(amount_base), 0) AS value,
       COUNT(*) AS n
  FROM qa_transactions
 WHERE date BETWEEN '2026-10-01' AND '2026-10-31'
   AND is_transfer = 0 AND is_income = 0
   AND NOT (category IS NULL AND amount_base > 0)
   AND (lower(category) IN (lower('Groceries')))`;
  return `<section class="feature feature--ask" aria-labelledby="f-ask">
  <div class="wrap">
    <div class="ask-head">
      <p class="kicker">03 · Ask</p>
      <h2 id="f-ask">Ask in plain English. It shows its&nbsp;work.</h2>
      <p class="lede">Type a question the way you’d ask a friend. Copperwick turns it into a read-only query (with its built-in parser, or an optional on-device language model for freer questions), runs it on your computer, and shows you the query and the matching transactions next to the answer. It can read your ledger. It can never change it.</p>
    </div>
    <div class="ask-grid">
      <div class="ask-demo" data-ask data-reveal>
        <div class="ask-bubble ask-bubble--q">
          <p class="ask-who">You asked</p>
          <p class="ask-text"><span class="sr-only">${esc(q)}</span><span class="ask-typed" aria-hidden="true" data-typed="${esc(q)}">${esc(q)}</span></p>
        </div>
        <div class="ask-bubble ask-bubble--a">
          <p class="ask-who">${icon('chip')} Copperwick, on this computer</p>
          <p>You spent <strong>$427.07</strong> on groceries in October 2026. That’s <strong>$266.21 less</strong> than September’s $693.28.</p>
        </div>
        <div class="receipt-wrap ask-work">
          <div class="receipt">
            <p class="receipt-title">Shown work</p>
            <p class="receipt-sub">The query it ran for October (read-only; September’s is the same with its dates)</p>
            <hr class="receipt-rule">
            <pre class="ask-sql"><code>${highlightSql(sql)}</code></pre>
            <hr class="receipt-rule">
            <table class="ask-result">
              <caption class="sr-only">Query result</caption>
              <thead><tr><th scope="col">month</th><th scope="col">value</th><th scope="col">n</th></tr></thead>
              <tbody><tr><td>2026-10</td><td>427.07</td><td>6</td></tr><tr><td>2026-09</td><td>693.28</td><td>7</td></tr></tbody>
            </table>
            <hr class="receipt-rule">
            <p class="receipt-sub ask-matches-title">Matching transactions, October</p>
            <ul class="receipt-lines">
              ${line('Oct 30 · Saturday Farmers Market', '$124.90')}
              ${line('Oct 7 · Saturday Farmers Market', '$79.49')}
              ${line('Oct 13 · Greenleaf Grocers', '$64.22')}
              ${line('Oct 19 · Fernwood Market', '$58.00')}
              ${line('+ 2 more', '…')}
            </ul>
          </div>
          <span class="stamp stamp--small" data-reveal="manual" style="--stamp-rot:9deg">Read only</span>
        </div>
      </div>
      <figure class="shot ask-shot">
        <span class="shot-tab" aria-hidden="true">Ask</span>
        <div class="window">${ctx.picture('screen-ask.png', { alt: 'Copperwick answering a plain-English question, with the read-only query it ran shown beneath the answer.', sizes: '(min-width: 1100px) 600px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
        <figcaption>Every answer comes with the query and the rows behind it, so you can check it yourself.</figcaption>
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
      <p class="lede">Spending by category, by merchant and over time. Cash flow month by month. Trends that show whether this year looks like the last. Every chart is drawn from your own ledger, on your own machine.</p>
    </div>
    <div class="charts">
      ${spendingOverTime()}
      ${cashFlow()}
      ${byCategory()}
    </div>
    <p class="fine charts-note">Example charts with sample data.</p>
    <figure class="shot reports-shot">
      <span class="shot-tab" aria-hidden="true">Reports</span>
      <div class="window">${ctx.picture('screen-reports.png', { alt: 'Copperwick’s reports: spending by category as a donut and a ranked list, and spending by month.', sizes: '(min-width: 1260px) 1180px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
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
        <p class="lede">The bills that come round every month, the things you’re saving for, and what it all adds up to. In light or dark, whichever suits the hour.</p>
      </div>
      <div class="compare" data-compare>
        <div class="compare-frame">
          <div class="compare-img compare-img--light">${ctx.picture('screen-overview-light.png', { alt: 'Copperwick’s overview in light mode: the month’s spending, income and net worth, where the money went, cash flow, budget and upcoming bills.', sizes: '(min-width: 1100px) 680px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
          <div class="compare-img compare-img--dark">${ctx.picture('screen-overview-dark.png', { alt: 'The same overview in dark mode.', sizes: '(min-width: 1100px) 680px, calc(100vw - 2 * clamp(16px, 4vw, 40px))' })}</div>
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
      ${card('calendar', 'Recurring bills', 'See what’s due next and what you pay every month, all in one list.')}
      ${card('target', 'Savings goals', 'Set a target, put money towards it, and watch the progress add up.')}
      ${card('scale', 'Net worth', 'Your accounts, assets and debts, added up in one place.')}
      ${card('globe', 'Multiple currencies', 'Keep each account in the currency it’s actually in.')}
      ${card('archive', 'Backups and export', 'Automatic local backups, plus CSV and JSON export whenever you like.')}
      ${card('sparkle', 'Sample data', 'Explore a sample household’s finances before you import anything of your own.')}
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
      <p class="lede">There’s no Copperwick account and no cloud to sync to. Your ledger lives in an encrypted database on your own disk, and the AI that reads it lives there too.</p>
    </div>
    <div class="privacy-grid">
      ${vault()}
      <div class="privacy-points">
        <ul class="points">
          ${point('wifiOff', 'No account. No telemetry. Works offline.', 'Copperwick doesn’t track what you do or count your clicks, and it doesn’t need the internet to do its job.')}
          ${point('lock', 'Encrypted on disk', 'The database is encrypted where it sits. Add a passphrase if you want one more lock on the door.')}
          ${point('chip', 'The AI runs on your machine', 'Categorizing is built in. The optional language model for freer questions downloads only if you ask for it, is checked against its checksum, and runs locally from then on.')}
          ${point('archive', 'Backed up, and yours to take', 'Automatic local backups, and export to CSV or JSON any time, even after the trial.')}
        </ul>
        <div class="receipt-wrap network-receipt">
          <div class="receipt">
            <p class="receipt-title">Every network request Copperwick makes</p>
            <hr class="receipt-rule">
            <ol class="receipt-lines">
              <li class="receipt-line request"><span><strong>Update check</strong><br><span class="fine">This website (GitHub Pages) · optional, can be turned off</span></span></li>
              <li class="receipt-line request"><span><strong>AI model download</strong><br><span class="fine">Hugging Face · only if you choose it, checksum-verified</span></span></li>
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

function platforms(ctx) {
  const plat = (name, detail, files) => `<li class="platform-card">
        <h3>${name}</h3>
        <p>${detail}</p>
        <p class="platform-files">${files.map((f) => `<span class="file-tag">${f}</span>`).join(' ')}</p>
      </li>`;
  return `<section class="section platforms-section" aria-labelledby="platforms-title">
  <div class="wrap">
    <div class="platforms-head">
      <p class="kicker">Mac · Windows · Linux</p>
      <h2 id="platforms-title">One app for every computer you&nbsp;own.</h2>
      <p class="lede">Copperwick is a native app on all three, not a web page in a wrapper. It’s a small download, it starts quickly, and one license covers your own computers, whichever systems they run.</p>
    </div>
    <ul class="platform-list">
      ${plat('macOS', 'One universal download for Apple silicon and Intel Macs.', ['.dmg'])}
      ${plat('Windows', 'An installer for Windows 10 and 11, or a portable zip if you’d rather not install.', ['.exe', '.zip'])}
      ${plat('Linux', 'An AppImage that runs on most distributions, or a .deb for Debian and Ubuntu.', ['.AppImage', '.deb'])}
    </ul>
    <ul class="craft-list">
      <li>${icon('laptop')}<div><h3>Native and light</h3><p>A small download that opens fast.</p></div></li>
      <li>${icon('keyboard')}<div><h3>Keyboard navigation</h3><p>Get around without reaching for the mouse.</p></div></li>
      <li>${icon('info')}<div><h3>Screen-reader support</h3><p>Labels and structure assistive technology can read.</p></div></li>
      <li>${icon('contrast')}<div><h3>Light and dark</h3><p>For daytime budgeting and late-night checking.</p></div></li>
    </ul>
    <p class="platforms-cta"><a class="btn btn-secondary" href="${ctx.url('download/')}">${icon('download')}See all downloads</a></p>
  </div>
</section>`;
}

function pricing(ctx) {
  return `<section class="section pricing ledger" id="pricing" aria-labelledby="pricing-title">
  <div class="wrap">
    <div class="pricing-head">
      <p class="kicker">Pricing</p>
      <h2 id="pricing-title">Pay once. Keep it.</h2>
      <p class="lede">No subscription, no account, no renewal reminders. Try every feature free for 14 days, then buy it once.</p>
    </div>
    <div class="pricing-grid">
      <div class="compare-receipt">
        <div class="receipt-wrap">
          <div class="receipt" data-reveal>
            <p class="receipt-title">A subscription, tallied</p>
            <p class="receipt-sub">Annual plans · US list prices · Nov 2026</p>
            <hr class="receipt-rule">
            <ul class="receipt-lines">
              ${line('1 year', `$${odo('99', { from: 0 })}–$${odo('109', { from: 0, delay: 100 })}`)}
              ${line('3 years', `$${odo('297', { from: 0, delay: 250 })}–$${odo('327', { from: 0, delay: 350 })}`)}
              ${line('5 years', `$${odo('495', { from: 0, delay: 500 })}–$${odo('545', { from: 0, delay: 600 })}`)}
            </ul>
            <hr class="receipt-rule">
            <ul class="receipt-lines">${line('Copperwick, once', `$${odo('39', { from: 0, delay: 800 })}`, { cls: 'receipt-line--total' })}</ul>
          </div>
        </div>
        <p class="fine compare-source">Popular subscription budgeting apps list $99–$109 a year on annual plans (US list prices, November 2026).</p>
      </div>
      <div class="price-card">
        <div class="receipt-wrap">
          <div class="receipt">
            <p class="receipt-title">Copperwick</p>
            <p class="receipt-sub">Personal license · version 1.x</p>
            <p class="price-big"><span class="sr-only">Launch price </span><span class="price-now">$39</span> <span class="sr-only">, regular price </span><s class="price-was">$59</s></p>
            <p class="price-caption">Launch price, paid once</p>
            <hr class="receipt-rule">
            <ul class="receipt-lines">
              ${line('Every feature', 'included')}
              ${line('All 1.x updates', 'included')}
              ${line('Mac, Windows &amp; Linux', 'included')}
              ${line('Your own computers', 'included')}
              ${line('14-day refund', 'included')}
            </ul>
            <hr class="receipt-rule">
            <ul class="receipt-lines">${line('Total, paid once', '$39.00', { cls: 'receipt-line--total' })}</ul>
            <div class="barcode" aria-hidden="true"></div>
          </div>
          <span class="stamp stamp--paid" data-reveal>Paid once<small>No subscription</small></span>
        </div>
        <div class="price-actions">
          <a class="btn btn-primary btn-large" href="${ctx.url('buy/')}">Buy Copperwick for $39</a>
          <a class="btn btn-secondary btn-large" href="${ctx.url('download/')}">Try free for 14 days</a>
        </div>
        <p class="fine price-fine">14-day refund policy: if it isn’t for you, email us within 14 days for a full refund, no questions asked. Payments are processed securely by Stripe.</p>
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
      <p class="muted">Something else on your mind? The <a href="${ctx.url('download/')}">download page</a> covers installing, and the <a href="${ctx.url('privacy/')}">privacy policy</a> covers the rest.</p>
    </div>
    <div class="faq-list">
${items}
    </div>
  </div>
</section>`;
}

function closing(ctx) {
  return `<section class="closing band" aria-labelledby="closing-title">
  <div class="wrap closing-inner">
    <div>
      <h2 id="closing-title">Start with the sample household.</h2>
      <p class="lede">Copperwick comes with sample data, so you can try budgets, reports and plain-English questions before importing a single file of your own.</p>
    </div>
    <div class="closing-actions">
      <a class="btn btn-primary btn-large" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download free trial</span></a>
      <p class="fine"><span data-download-meta>Free for 14 days. No account, no card.</span></p>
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
${platforms(ctx)}
${pricing(ctx)}
${faq(ctx)}
${closing(ctx)}`,
  };
}
