import { draftBanner } from '../partials/layout.mjs';

export const meta = {
  path: 'privacy/',
  title: 'Privacy policy — Copperwick',
  description:
    'Copperwick keeps your financial data on your computer. This policy explains the little personal information we handle when you buy a license or visit this site.',
  css: ['pages'],
};

export function render(ctx) {
  return {
    banner: draftBanner(),
    body: `<section class="page-head ledger">
  <div class="wrap wrap--narrow">
    <p class="kicker">Policies</p>
    <h1>Privacy policy</h1>
    <p class="lede">Copperwick keeps your financial data on your own computer. We never see it. This policy covers the small amount of personal information we do handle: when you buy a license, when you write to us, and when you visit this website.</p>
    <p class="fine">Draft of November 30, 2026.</p>
  </div>
</section>
<section class="legal">
  <div class="wrap wrap--narrow prose">
    <h2>In short</h2>
    <ul>
      <li>Your transactions, accounts, budgets and questions stay on your computer. We have no copy and no way to see them.</li>
      <li>The app has no account, no telemetry and no analytics.</li>
      <li>When you buy a license we keep your email address (and your name, if you give it) to deliver your license, send your receipt and help you recover your key.</li>
      <li>This website sets no cookies and uses no analytics. Stripe’s script loads on the checkout page only.</li>
      <li>We don’t sell or rent personal information, and we don’t send marketing email.</li>
    </ul>

    <h2>Who we are</h2>
    <p>Copperwick is made by [Company legal name] (“we”, “us”). You can reach us at [Contact email].</p>

    <h2>The Copperwick app</h2>
    <h3>Your financial data stays on your computer</h3>
    <p>Everything you put into Copperwick (imported files, transactions, accounts, categories, rules, budgets, goals, the questions you ask and their answers) is stored in an encrypted database on your computer. It is not sent to us or to anyone else. Because we never have a copy, we cannot recover it for you, and if you set a passphrase and forget it, we cannot unlock it.</p>
    <p>Automatic backups and any exports you make (CSV or JSON) are written to your computer. Where they go after that is up to you.</p>

    <h3>No account, no telemetry</h3>
    <p>Copperwick doesn’t require an account and doesn’t send usage statistics, analytics or telemetry of any kind. It works fully offline.</p>

    <h3>The only network requests the app makes</h3>
    <ol>
      <li><strong>Update check (optional).</strong> Copperwick can check this website for a newer version (it downloads one small, signed file). You can turn this off in the app’s settings. GitHub, Inc. receives the request, including your IP address and basic technical information such as the app’s user agent, under <a href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement">GitHub’s privacy statement</a>. No information about your finances or how you use the app is included.</li>
      <li><strong>AI model download (only if you choose it).</strong> If you add the optional language model for freer questions, Copperwick downloads it once from Hugging Face and checks it against a published checksum. Hugging Face receives the request, including your IP address, under <a href="https://huggingface.co/privacy">Hugging Face’s privacy policy</a>. After that, the model runs entirely on your computer.</li>
    </ol>

    <h3>License keys</h3>
    <p>Your license key contains the email address, and the name if you gave one, that you bought with, so the app can show who it’s licensed to. Keys are checked on your computer; activating Copperwick doesn’t send your key or anything else to us.</p>

    <h2>Buying a license</h2>
    <p>Payments are processed by Stripe, Inc. You enter your card or other payment details directly into Stripe’s secure form; we never receive or store your full card number. Stripe handles that information under the <a href="https://stripe.com/privacy">Stripe privacy policy</a>.</p>
    <p>When you buy Copperwick we receive and keep:</p>
    <ul>
      <li>your email address, and your name if you choose to give it;</li>
      <li>the amount, currency and date of the payment, and Stripe’s reference for it;</li>
      <li>the license we issued to you (its ID and key);</li>
      <li>limited payment details that Stripe shares with merchants, such as the card brand, the last four digits and the billing country.</li>
    </ul>
    <p>We use this information to issue and deliver your license, send your receipt, let you recover your key, handle refunds and questions, prevent fraud, and keep the records that tax and accounting law requires. Where the GDPR or similar laws apply, our legal bases are performing our contract with you, complying with legal obligations, and our legitimate interest in preventing fraud and helping you recover your license.</p>

    <h3>Email</h3>
    <p>We only send email you need: your receipt and license key, license recovery emails you ask for, and replies when you write to us. We don’t send newsletters or marketing. Emails are delivered by an email provider that processes your address on our behalf.</p>

    <h3>How long we keep it</h3>
    <p>We keep purchase records for as long as tax and accounting law requires ([retention period]) and, so that you can recover your key, for as long as your license is active. If you ask us to delete your information, we will delete what we’re not legally required to keep; after that we can no longer help you recover your key.</p>

    <h2>This website</h2>
    <ul>
      <li><strong>No cookies, no analytics, no tracking.</strong> This site doesn’t use cookies, analytics, advertising, tracking pixels or third-party fonts.</li>
      <li><strong>Checkout.</strong> The buy page loads Stripe.js from Stripe to take payments securely. Stripe may set cookies on that page to prevent fraud, as described in <a href="https://stripe.com/cookie-settings">Stripe’s cookie policy</a>.</li>
      <li><strong>Hosting and downloads.</strong> This website and the Copperwick installers are hosted by GitHub (GitHub Pages and GitHub Releases). GitHub may log technical information such as IP addresses to operate and secure its service. We don’t receive those logs.</li>
      <li><strong>Your theme choice.</strong> If you switch between light and dark mode, your choice is saved in your browser’s local storage. It never leaves your browser.</li>
      <li><strong>License service.</strong> When you check out or recover a license, your browser talks to our license service, which is run by a hosting provider on our behalf and processes the information described above.</li>
    </ul>

    <h2>Who we share information with</h2>
    <p>We don’t sell or rent personal information. We share it only with the service providers that help us run Copperwick (Stripe for payments, our email delivery provider, and the provider that hosts our license service), each limited to what they need to provide their service, and with authorities when the law requires it.</p>
    <p>These providers may process information in countries other than yours. Where that happens, we rely on appropriate safeguards such as the European Commission’s standard contractual clauses.</p>

    <h2>Your rights</h2>
    <p>Depending on where you live, you may have the right to access, correct, export or delete your personal information, and to object to or restrict how we use it. To make a request, email [Contact email] from the address you bought with. You also have the right to complain to your local data protection authority.</p>

    <h2>Children</h2>
    <p>Copperwick is not directed at children, and we don’t knowingly collect personal information from children under 16.</p>

    <h2>Security</h2>
    <p>We protect the information we hold with access controls and encryption in transit. In the app, your database is encrypted on disk, and you can add a passphrase for extra protection.</p>

    <h2>Changes to this policy</h2>
    <p>If we change this policy, we’ll update this page and the date at the top. If a change materially affects how we handle your information, we’ll say so here before it takes effect.</p>

    <h2>Contact</h2>
    <p>[Company legal name] · [Contact email] · [Jurisdiction]</p>
  </div>
</section>`,
  };
}
