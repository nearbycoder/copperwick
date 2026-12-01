import { icon } from '../partials/icons.mjs';

export const meta = {
  path: 'buy/',
  title: 'Buy Copperwick — $39 once, for Mac, Windows and Linux',
  ogTitle: 'Buy Copperwick — pay once, keep it',
  description:
    'Buy Copperwick for a one-time $39 launch price (regular $59). Every feature, all 1.x updates, Mac, Windows and Linux, on your own computers. 14-day refund, no questions asked.',
  css: ['checkout'],
  scripts: ['js/checkout.js'],
  service: true,
  serviceAttr: true,
  stripe: true,
  ogImage: 'og-buy.png',
};

function line(label, amount, cls = '') {
  return `<li class="receipt-line${cls ? ` ${cls}` : ''}"><span>${label}</span><span class="leader" aria-hidden="true"></span><span class="amt">${amount}</span></li>`;
}

export function closedState(ctx, { heading = 'Checkout isn’t open yet', text } = {}) {
  return `<div class="closed-state">
        <p class="closed-icon" aria-hidden="true">${icon('receipt')}</p>
        <h2 class="panel-title">${heading}</h2>
        <p>${text ?? 'Try Copperwick free for 14 days in the meantime. The trial is the complete app, and everything you set up carries over when you buy.'}</p>
        <a class="btn btn-primary btn-large" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download the free trial</span></a>
        <p class="fine"><span data-download-meta>Free for 14 days. No account, no card.</span> <a href="${ctx.url('download/')}" data-other-platforms>All platforms</a></p>
      </div>`;
}

export function render(ctx) {
  const configured = Boolean(ctx.config.serviceUrl);
  const initial = configured ? 'loading' : 'closed';
  return {
    body: `<section class="page-head page-head--buy ledger">
  <div class="wrap">
    <p class="kicker">Buy</p>
    <h1>Buy Copperwick</h1>
    <p class="lede">One payment, and it’s yours. No subscription, no account, no renewal.</p>
  </div>
</section>
<section class="checkout" aria-label="Checkout">
  <div class="wrap checkout-grid">
    <div class="order">
      <div class="receipt-wrap">
        <div class="receipt order-receipt">
          <p class="receipt-title">Copperwick</p>
          <p class="receipt-sub">Personal license · version 1.x</p>
          <hr class="receipt-rule">
          <ul class="receipt-lines">
            ${line('Regular price', '<s><span class="sr-only">was </span>$59.00</s>')}
            ${line('Launch price', '$39.00')}
          </ul>
          <hr class="receipt-rule">
          <ul class="receipt-lines">
            ${line('Every feature', 'included')}
            ${line('All 1.x updates', 'included')}
            ${line('Mac, Windows &amp; Linux', 'included')}
            ${line('Your own computers', 'included')}
          </ul>
          <hr class="receipt-rule">
          <ul class="receipt-lines">${line('Total today', '$39.00', 'receipt-line--total')}</ul>
          <p class="receipt-note">Paid once. Prices in US dollars.</p>
        </div>
      </div>
      <ul class="order-notes">
        <li>${icon('shield')}<span><strong>14-day refund.</strong> Not for you? Email us within 14 days for a full refund, no questions asked. <a href="${ctx.url('refunds/')}">Refund policy</a></span></li>
        <li>${icon('key')}<span><strong>Instant license.</strong> Your key appears on the next page and arrives by email, with a link that activates the app in one click.</span></li>
        <li>${icon('lock')}<span><strong>Secure payment by Stripe.</strong> Your card details go straight to Stripe; they never touch our servers.</span></li>
      </ul>
    </div>
    <div class="panel" data-checkout data-state="${initial}">
      <p class="sr-only" role="status" data-announce></p>
      <div class="mode-banner banner banner--test" data-test-banner hidden>${icon('alert')}<span data-test-text>Test mode — no real charges. Use card 4242 4242 4242 4242</span></div>

      <div class="state state--loading" data-state-panel="loading"${initial === 'loading' ? '' : ' hidden'}>
        <p class="loading-line"><span class="spinner" aria-hidden="true"></span>Opening the till…</p>
      </div>

      <div class="state" data-state-panel="closed"${initial === 'closed' ? '' : ' hidden'}>
        ${closedState(ctx)}
      </div>

      <form class="state checkout-form" data-state-panel="details" data-details-form novalidate hidden>
        <h2 class="panel-title"><span class="step">1</span>Your details</h2>
        <p class="panel-lede">We’ll send your license key and receipt here. Nothing else.</p>
        <div class="field">
          <label for="email">Email</label>
          <input class="input" id="email" name="email" type="email" autocomplete="email" inputmode="email" required aria-describedby="email-hint email-error" spellcheck="false">
          <p class="field-hint" id="email-hint">Use one you’ll keep: it’s how you recover your key.</p>
          <p class="field-error" id="email-error" data-error-for="email" hidden></p>
        </div>
        <div class="field">
          <label for="name">Name <span class="optional">(optional)</span></label>
          <input class="input" id="name" name="name" type="text" autocomplete="name" maxlength="100" aria-describedby="name-hint name-error">
          <p class="field-hint" id="name-hint">Shown in the app as “Licensed to …”.</p>
          <p class="field-error" id="name-error" data-error-for="name" hidden></p>
        </div>
        <div class="form-error notice notice--error" data-form-error role="alert" hidden></div>
        <button class="btn btn-primary btn-large btn-block" type="submit" data-continue>Continue to payment ${icon('arrow')}</button>
      </form>

      <form class="state checkout-form" data-state-panel="payment" data-payment-form novalidate hidden>
        <h2 class="panel-title"><span class="step">2</span>Payment</h2>
        <p class="paying-as">For <strong data-paying-email></strong> <button class="link-btn" type="button" data-change-details>Change</button></p>
        <div class="payment-element" data-payment-element>
          <p class="loading-line"><span class="spinner" aria-hidden="true"></span>Loading secure payment form…</p>
        </div>
        <div class="mock-card" data-mock-card hidden>
          <p class="mock-label">${icon('info')}Mock payment — nothing is charged</p>
          <div class="field">
            <label for="mock-number">Card number</label>
            <input class="input mono" id="mock-number" type="text" inputmode="numeric" autocomplete="off" value="4242 4242 4242 4242">
          </div>
          <div class="field-row">
            <div class="field">
              <label for="mock-exp">Expiry</label>
              <input class="input mono" id="mock-exp" type="text" inputmode="numeric" autocomplete="off" value="12 / 34">
            </div>
            <div class="field">
              <label for="mock-cvc">CVC</label>
              <input class="input mono" id="mock-cvc" type="text" inputmode="numeric" autocomplete="off" value="123">
            </div>
          </div>
        </div>
        <div class="form-error notice notice--error" data-payment-error role="alert" hidden></div>
        <button class="btn btn-primary btn-large btn-block" type="submit" data-pay disabled>Pay $39.00</button>
        <p class="fine pay-fine">${icon('lock')}Payments are processed by Stripe. 14-day refund, no questions asked.</p>
      </form>

      <div class="state" data-state-panel="error" hidden>
        <div class="notice notice--error">${icon('alert')}<div><p><strong>Something went wrong.</strong> <span data-error-text>We couldn’t start checkout.</span></p></div></div>
        <button class="btn btn-secondary" type="button" data-retry>${icon('refresh')}Try again</button>
      </div>
    </div>
  </div>
</section>`,
  };
}
