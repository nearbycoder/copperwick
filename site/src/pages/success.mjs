import { icon } from '../partials/icons.mjs';
import { closedState } from './buy.mjs';

export const meta = {
  path: 'buy/success/',
  title: 'Your Copperwick license',
  description: 'Your Copperwick license key, ready to activate on your Mac, Windows or Linux computer.',
  css: ['checkout'],
  scripts: ['js/checkout.js'],
  service: true,
  serviceAttr: true,
  noindex: true,
  ogImage: 'og-buy.png',
};

export function render(ctx) {
  const configured = Boolean(ctx.config.serviceUrl);
  return {
    body: `<section class="page-head page-head--buy ledger">
  <div class="wrap">
    <p class="kicker">License</p>
    <h1 data-success-title>Thank you</h1>
    <p class="lede" data-success-lede>Your license key will appear here in a moment.</p>
  </div>
</section>
<section class="checkout checkout--success" aria-label="Your license">
  <div class="wrap success-wrap">
    <div class="panel panel--wide" data-success data-state="${configured ? 'checking' : 'closed'}">
      <p class="sr-only" role="status" data-announce></p>
      <div class="mode-banner banner banner--test" data-test-banner hidden>${icon('alert')}<span data-test-text>Test mode — no real charges.</span></div>

      <div class="state" data-state-panel="checking"${configured ? '' : ' hidden'}>
        <p class="loading-line"><span class="spinner" aria-hidden="true"></span><span data-checking-text>Confirming your payment…</span></p>
      </div>

      <div class="state" data-state-panel="closed"${configured ? ' hidden' : ''}>
        ${closedState(ctx, { heading: 'Nothing to show here yet', text: 'Checkout isn’t open yet, so there’s no license to collect. Try Copperwick free for 14 days in the meantime.' })}
      </div>

      <div class="state" data-state-panel="ready" hidden>
        <div class="receipt-wrap">
          <div class="receipt license-receipt">
            <p class="receipt-title">Copperwick license</p>
            <p class="receipt-sub">Personal · version 1.x</p>
            <hr class="receipt-rule">
            <ul class="receipt-lines">
              <li class="receipt-line"><span>Licensed to</span><span class="leader" aria-hidden="true"></span><span class="amt" data-license-email></span></li>
              <li class="receipt-line"><span>License ID</span><span class="leader" aria-hidden="true"></span><span class="amt" data-license-id></span></li>
            </ul>
            <hr class="receipt-rule">
            <label class="key-label" for="license-key">Your license key</label>
            <textarea class="key-box" id="license-key" rows="5" readonly spellcheck="false" data-license-key></textarea>
            <div class="key-actions">
              <button class="btn btn-secondary btn-small" type="button" data-copy="license-key">${icon('copy')}<span data-copy-label>Copy key</span></button>
            </div>
          </div>
          <span class="stamp stamp--paid-small" data-reveal>Paid once</span>
        </div>
        <div class="activate">
          <a class="btn btn-primary btn-large btn-block" href="#" data-activation-link>${icon('key')}Open in Copperwick</a>
          <p class="fine">Opens Copperwick and activates it in one step.</p>
        </div>
        <div class="success-notes">
          <div>
            <h2 class="h-small">If the button doesn’t open the app</h2>
            <ol class="steps">
              <li>Open Copperwick.</li>
              <li>Go to <strong>Settings → License</strong>.</li>
              <li>Paste the key above and choose <strong>Activate</strong>.</li>
            </ol>
          </div>
          <div>
            <h2 class="h-small">Keep it safe</h2>
            <p>We also emailed your key to <strong data-license-email></strong>. Lost it later? <a href="${ctx.url('recover/')}">Recover your license</a> with the same email.</p>
          </div>
          <div>
            <h2 class="h-small">Don’t have the app yet?</h2>
            <p><a class="btn btn-quiet btn-small" href="${ctx.url('download/')}" data-download>${icon('download')}<span data-download-label>Download Copperwick</span></a></p>
            <p class="fine"><a href="${ctx.url('download/')}">All platforms</a></p>
          </div>
        </div>
      </div>

      <div class="state" data-state-panel="slow" hidden>
        <div class="notice">${icon('info')}<div><p><strong>Your payment is still being confirmed.</strong> This can take a few minutes with some banks. We’ll email your license key as soon as it clears, so it’s safe to close this page.</p></div></div>
        <button class="btn btn-secondary" type="button" data-check-again>${icon('refresh')}Check again</button>
      </div>

      <div class="state" data-state-panel="failed" hidden>
        <div class="notice notice--error">${icon('alert')}<div><p><strong>The payment didn’t go through.</strong> <span data-failed-text>Your card wasn’t charged.</span></p></div></div>
        <a class="btn btn-primary" href="${ctx.url('buy/')}">Try again</a>
      </div>

      <div class="state" data-state-panel="notfound" hidden>
        <div class="notice">${icon('info')}<div><p><strong>We couldn’t find a purchase for this link.</strong> If you’ve just paid, check your email for the license key, or <a href="${ctx.url('recover/')}">recover it with your email address</a>.</p></div></div>
        <a class="btn btn-secondary" href="${ctx.url('buy/')}">Go to checkout</a>
      </div>

      <div class="state" data-state-panel="error" hidden>
        <div class="notice notice--error">${icon('alert')}<div><p><strong>We couldn’t reach the license service.</strong> If you were charged, your key is on its way by email. You can also <a href="${ctx.url('recover/')}">recover it</a> in a few minutes.</p></div></div>
        <button class="btn btn-secondary" type="button" data-check-again>${icon('refresh')}Check again</button>
      </div>
    </div>
  </div>
</section>`,
  };
}
