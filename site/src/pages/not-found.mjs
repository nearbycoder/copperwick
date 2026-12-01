import { icon } from '../partials/icons.mjs';

export const meta = {
  path: '404.html',
  title: 'Page not found — Copperwick',
  description: 'This page isn’t in the ledger. Head back to the Copperwick home page or download the app.',
  css: ['pages'],
  noindex: true,
};

function line(label, amount, cls = '') {
  return `<li class="receipt-line${cls ? ` ${cls}` : ''}"><span>${label}</span><span class="leader" aria-hidden="true"></span><span class="amt">${amount}</span></li>`;
}

export function render(ctx) {
  return {
    body: `<section class="not-found ledger">
  <div class="wrap not-found-grid">
    <div>
      <p class="kicker">Error 404</p>
      <h1>This page isn’t in the ledger.</h1>
      <p class="lede">The link may be old, or the page may have moved. Nothing was charged, and nothing was lost.</p>
      <div class="cta-row">
        <a class="btn btn-primary" href="${ctx.url('')}">${icon('arrow')}Back to the home page</a>
        <a class="btn btn-secondary" href="${ctx.url('download/')}">Download Copperwick</a>
      </div>
    </div>
    <div class="receipt-wrap not-found-receipt" aria-hidden="true">
      <div class="receipt">
        <p class="receipt-title">Page lookup</p>
        <p class="receipt-sub">Ref. 404</p>
        <hr class="receipt-rule">
        <ul class="receipt-lines">
          ${line('Page requested', '1')}
          ${line('Pages found', '0')}
          ${line('Data lost', '0 B')}
        </ul>
        <hr class="receipt-rule">
        <ul class="receipt-lines">${line('Balance', '$0.00', 'receipt-line--total')}</ul>
        <div class="barcode"></div>
      </div>
      <span class="stamp stamp--void" data-reveal>Not found</span>
    </div>
  </div>
</section>`,
  };
}
