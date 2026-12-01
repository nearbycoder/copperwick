import { draftBanner } from '../partials/layout.mjs';

export const meta = {
  path: 'refunds/',
  title: 'Refund policy — Copperwick',
  description: 'Copperwick comes with a 14-day refund, no questions asked. Email us from the address on your receipt.',
  css: ['pages'],
};

export function render(ctx) {
  return {
    banner: draftBanner(),
    body: `<section class="page-head ledger">
  <div class="wrap wrap--narrow">
    <p class="kicker">Policies</p>
    <h1>Refund policy</h1>
    <p class="lede">If Copperwick isn’t right for you, you can have your money back within 14 days of buying it. No questions asked.</p>
    <p class="fine">Draft of November 30, 2026.</p>
  </div>
</section>
<section class="legal">
  <div class="wrap wrap--narrow prose">
    <h2>How to ask for a refund</h2>
    <ol>
      <li>Within 14 days of your purchase, email [Contact email] from the address on your receipt. Replying to your receipt email works too.</li>
      <li>Tell us you’d like a refund. You don’t need to give a reason. If you have your license ID handy, include it; it helps us find your purchase quickly.</li>
    </ol>

    <h2>What happens next</h2>
    <ul>
      <li>We refund the full amount to your original payment method through Stripe.</li>
      <li>Your bank or card provider may take 5–10 business days to show the refund.</li>
      <li>The refunded license is cancelled and its key may no longer be used. Your data stays on your computer, and you can keep opening and exporting it.</li>
    </ul>

    <h2>Bought twice by mistake?</h2>
    <p>Tell us and we’ll refund the extra purchase, whenever you notice.</p>

    <h2>After 14 days</h2>
    <p>Refunds after 14 days are at our discretion, but if something has gone wrong, please write to us anyway. This policy doesn’t limit any rights you have under the consumer protection laws where you live.</p>

    <p class="fine">See also the <a href="${ctx.url('terms/')}">terms and license agreement</a> and the <a href="${ctx.url('privacy/')}">privacy policy</a>.</p>
  </div>
</section>`,
  };
}
