import { icon } from '../partials/icons.mjs';
import { closedState } from './buy.mjs';

export const meta = {
  path: 'recover/',
  title: 'Recover your Copperwick license',
  description: 'Lost your Copperwick license key? Enter the email address you bought with and we’ll send it again.',
  css: ['checkout'],
  scripts: ['js/checkout.js'],
  service: true,
  serviceAttr: true,
  ogImage: 'og-buy.png',
};

export function render(ctx) {
  const configured = Boolean(ctx.config.serviceUrl);
  return {
    body: `<section class="page-head ledger">
  <div class="wrap wrap--narrow">
    <p class="kicker">License</p>
    <h1>Recover your license</h1>
    <p class="lede">Enter the email address you used at checkout and we’ll send your license key to it again.</p>
  </div>
</section>
<section class="checkout checkout--recover" aria-label="Recover license">
  <div class="wrap wrap--narrow">
    <div class="panel" data-recover data-state="${configured ? 'form' : 'closed'}">
      <p class="sr-only" role="status" data-announce></p>
      <form class="state checkout-form" data-state-panel="form" data-recover-form novalidate${configured ? '' : ' hidden'}>
        <div class="field">
          <label for="recover-email">Email</label>
          <input class="input" id="recover-email" name="email" type="email" autocomplete="email" inputmode="email" required spellcheck="false" aria-describedby="recover-error">
          <p class="field-error" id="recover-error" data-error-for="email" hidden></p>
        </div>
        <div class="form-error notice notice--error" data-form-error role="alert" hidden></div>
        <button class="btn btn-primary btn-large btn-block" type="submit">${icon('mail')}Email my license key</button>
      </form>

      <div class="state" data-state-panel="sent" hidden>
        <div class="notice notice--ok">${icon('mail')}<div><p><strong>Check your inbox.</strong> If that address bought Copperwick, we’ve emailed the key. It can take a minute or two; check your spam folder too.</p></div></div>
        <p class="fine">Still nothing? Make sure it’s the address on your receipt, or <button class="link-btn" type="button" data-recover-again>try another address</button>.</p>
      </div>

      <div class="state" data-state-panel="closed"${configured ? ' hidden' : ''}>
        ${closedState(ctx, { heading: 'Nothing to recover yet', text: 'Checkout isn’t open yet, so no licenses have been issued. Try Copperwick free for 14 days in the meantime.' })}
      </div>
    </div>
    <p class="fine recover-help">Your key is also in the email we sent right after you bought Copperwick.</p>
  </div>
</section>`,
  };
}
