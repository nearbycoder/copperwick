import { draftBanner } from '../partials/layout.mjs';

export const meta = {
  path: 'terms/',
  title: 'Terms and license agreement — Copperwick',
  description: 'The terms of sale and end user license agreement for Copperwick, a one-time-purchase budgeting app for macOS, Windows and Linux.',
  css: ['pages'],
};

export function render(ctx) {
  return {
    banner: draftBanner(),
    body: `<section class="page-head ledger">
  <div class="wrap wrap--narrow">
    <p class="kicker">Policies</p>
    <h1>Terms and license agreement</h1>
    <p class="lede">The agreement between you and us when you download, try or buy Copperwick. We’ve tried to keep it short and readable.</p>
    <p class="fine">Draft of November 30, 2026.</p>
  </div>
</section>
<section class="legal">
  <div class="wrap wrap--narrow prose">
    <h2>1. About these terms</h2>
    <p>Copperwick is made by [Company legal name] (“we”, “us”). These terms cover the Copperwick desktop app for macOS, Windows and Linux, the free trial, and licenses bought from this website. By installing or using Copperwick you agree to them. If you don’t agree, please don’t install or use the app.</p>

    <h2>2. The free trial</h2>
    <p>You can use every feature of Copperwick free for 14 days from the first time you open it. When the trial ends, Copperwick becomes read-only until you activate a license: you can still open your data, view budgets and reports, and export everything, but importing and editing are locked. Nothing is deleted.</p>

    <h2>3. Buying a license</h2>
    <p>A Copperwick license is a one-time purchase. The price is shown on the <a href="${ctx.url('buy/')}">buy page</a> and at checkout before you pay. Prices are in US dollars; if we are required to collect sales tax or VAT, it is shown at checkout. Payments are processed by Stripe. Your license key is shown after payment and sent to the email address you gave at checkout.</p>

    <h2>4. Your license</h2>
    <p>When you buy a license, we grant you a personal, non-exclusive, non-transferable license to install and use Copperwick version 1.x on computers that you own or control, for your own use. You may install it on more than one of your computers, on any mix of macOS, Windows and Linux. You can deactivate Copperwick on one computer and activate it on another from within the app.</p>
    <p>You may not:</p>
    <ul>
      <li>share, publish, sell or give away your license key, or let other people use it on their computers;</li>
      <li>bypass, disable or tamper with the trial or license checks;</li>
      <li>redistribute, rent or sell Copperwick or modified copies of it;</li>
      <li>reverse engineer or decompile Copperwick, except where the law expressly allows it.</li>
    </ul>
    <p>Copperwick and its content remain ours; you receive a license to use it, not ownership of the software.</p>

    <h2>5. Updates</h2>
    <p>Your license includes every 1.x update we release. A future major version (2.0 or later) may be offered as a separate purchase; your 1.x license keeps working with the 1.x releases either way. Copperwick can check GitHub Releases for updates, and you can turn that check off.</p>

    <h2>6. Your data</h2>
    <p>Your data is yours. It stays on your computer and we have no access to it. That also means we cannot recover it: please keep your own backups in addition to the automatic local backups Copperwick makes. If you set a passphrase and forget it, we cannot unlock your data.</p>

    <h2>7. AI features and financial information</h2>
    <p>Copperwick uses an AI model that runs on your computer to suggest categories and to answer questions about your data. Suggestions and answers can be wrong. Copperwick shows the query behind each answer so you can check it, and you should check figures that matter. Copperwick is a tool for organizing your own records; it does not provide financial, tax, investment or legal advice.</p>

    <h2>8. Third-party components</h2>
    <p>Copperwick includes open-source software and uses an AI model published by a third party. Each is provided under its own license terms, which apply to that component.</p>

    <h2>9. Refunds</h2>
    <p>If Copperwick isn’t right for you, you can get a full refund within 14 days of purchase, no questions asked. See the <a href="${ctx.url('refunds/')}">refund policy</a>. A refunded license is cancelled and its key may no longer be used.</p>

    <h2>10. No warranty</h2>
    <p>We work hard to make Copperwick reliable, but it is provided “as is” and “as available”, without warranties of any kind, to the extent the law allows. We don’t promise that it will be error-free or that it will meet every need. Nothing in these terms affects rights you have as a consumer that cannot be excluded by contract.</p>

    <h2>11. Limitation of liability</h2>
    <p>To the extent the law allows, we are not liable for indirect, incidental or consequential losses, or for loss of data, profits or savings, arising from your use of Copperwick. Our total liability to you for any claim is limited to the amount you paid for your license. Some places don’t allow these limitations, so they may not apply to you.</p>

    <h2>12. Ending this agreement</h2>
    <p>You can stop using Copperwick at any time. If you seriously break these terms, for example by sharing your license key publicly, your license ends and you must stop using the key.</p>

    <h2>13. Governing law</h2>
    <p>These terms are governed by the laws of [Jurisdiction]. If you are a consumer, you also keep the protection of the mandatory laws of the country where you live, and you may bring claims in your local courts.</p>

    <h2>14. Changes to these terms</h2>
    <p>We may update these terms, for example when we add features or when the law changes. The version that applied when you bought your license continues to govern that purchase unless you agree otherwise. We’ll update the date at the top of this page whenever these terms change.</p>

    <h2>15. Contact</h2>
    <p>[Company legal name] · [Contact email]</p>
  </div>
</section>`,
  };
}
