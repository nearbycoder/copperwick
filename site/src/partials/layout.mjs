// Page shell: <head> (meta, CSP, social tags, fonts, inline CSS), header, footer.

import { esc } from './util.mjs';
import { icon, logoMark } from './icons.mjs';

/** Runs before first paint: marks JS as available and applies a remembered theme choice. */
export const THEME_INIT_SCRIPT =
  "(function(){var d=document.documentElement;d.classList.add('js');try{var t=localStorage.getItem('cw-theme');if(t==='dark'||t==='light')d.setAttribute('data-theme',t)}catch(e){}})();";

const NAV = [
  { label: 'Features', href: '#features' },
  { label: 'Privacy', href: '#privacy' },
  { label: 'Pricing', href: '#pricing' },
  { label: 'FAQ', href: '#faq' },
  { label: 'Download', path: 'download/' },
];

export function buildCsp(ctx, page) {
  const script = ["'self'", ...ctx.inlineScriptHashes.map((h) => `'${h}'`)];
  const connect = ["'self'"];
  const frame = [];
  const img = ["'self'", 'data:'];
  if (page.service && ctx.config.serviceOrigin) connect.push(ctx.config.serviceOrigin);
  if (page.stripe) {
    script.push('https://js.stripe.com', 'https://*.js.stripe.com');
    frame.push('https://js.stripe.com', 'https://*.js.stripe.com', 'https://hooks.stripe.com', 'https://link.com',
      'https://*.link.com');
    connect.push('https://api.stripe.com', 'https://link.com', 'https://*.link.com');
    img.push('https://*.stripe.com', 'https://*.link.com');
  }
  return [
    "default-src 'self'",
    `script-src ${script.join(' ')}`,
    "style-src 'self' 'unsafe-inline'",
    `img-src ${img.join(' ')}`,
    "font-src 'self'",
    `connect-src ${connect.join(' ')}`,
    "media-src 'self'",
    `frame-src ${frame.length ? frame.join(' ') : "'none'"}`,
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "manifest-src 'self'",
  ].join('; ');
}

function header(ctx, page) {
  const onHome = page.path === '';
  const items = NAV.map((item) => {
    const href = item.path !== undefined ? ctx.url(item.path) : onHome ? item.href : ctx.url(item.href);
    const current = item.path !== undefined && page.path === item.path ? ' aria-current="page"' : '';
    return `<li><a href="${href}"${current}>${item.label}</a></li>`;
  }).join('');
  return `<header class="site-header" data-header>
  <div class="wrap header-inner">
    <a class="brand" href="${ctx.url('')}"${onHome ? ' aria-current="page"' : ''}>${logoMark()}<span>Copperwick</span></a>
    <nav class="site-nav" id="site-nav" aria-label="Main">
      <ul>${items}</ul>
    </nav>
    <div class="header-actions">
      <button class="icon-btn theme-toggle" type="button" aria-pressed="false" data-theme-toggle>
        ${icon('sun', { className: 'icon-sun' })}${icon('moon', { className: 'icon-moon' })}<span class="sr-only">Dark theme</span>
      </button>
      <a class="btn btn-primary btn-small" href="${ctx.url('buy/')}"${page.path === 'buy/' ? ' aria-current="page"' : ''}>Buy $39</a>
      <button class="icon-btn nav-toggle" type="button" aria-expanded="false" aria-controls="site-nav" data-nav-toggle>
        ${icon('menu', { className: 'icon-open' })}${icon('close', { className: 'icon-close' })}<span class="sr-only">Menu</span>
      </button>
    </div>
  </div>
</header>`;
}

function footer(ctx) {
  const link = (path, label) => `<li><a href="${ctx.url(path)}">${label}</a></li>`;
  return `<footer class="site-footer">
  <div class="wrap footer-grid">
    <div class="footer-brand">
      <a class="brand" href="${ctx.url('')}">${logoMark()}<span>Copperwick</span></a>
      <p>A private, pay-once budgeting app for Mac, Windows and Linux. Your finances stay on your computer.</p>
      <p class="fine">This website sets no cookies and runs no analytics or trackers.</p>
    </div>
    <nav aria-label="Product">
      <h2>Product</h2>
      <ul>${link('download/', 'Download')}${link('buy/', 'Buy')}${link('changelog/', 'Changelog')}${link('recover/', 'Recover license')}</ul>
    </nav>
    <nav aria-label="Policies">
      <h2>Policies</h2>
      <ul>${link('privacy/', 'Privacy')}${link('terms/', 'Terms')}${link('refunds/', 'Refunds')}</ul>
    </nav>
  </div>
  <div class="wrap footer-base">
    <p>© ${new Date().getUTCFullYear()} Copperwick</p>
    <p>Version ${esc(ctx.release.version)}${ctx.release.prerelease ? ' (pre-release)' : ''} · <a href="${ctx.url('changelog/')}">What’s new</a></p>
  </div>
</footer>`;
}

export function layout(ctx, page) {
  const { config } = ctx;
  const title = page.title;
  const canonical = ctx.abs(page.path);
  const description = page.description;
  const ogImage = ctx.abs(`og/${page.ogImage ?? 'og-home.png'}`);
  const ogAlt = page.ogAlt ?? 'Copperwick: private, pay-once budgeting for Mac, Windows and Linux.';
  const preloads = [
    `<link rel="preload" href="${ctx.asset('fonts/fraunces-soft.woff2')}" as="font" type="font/woff2" crossorigin>`,
    `<link rel="preload" href="${ctx.asset('fonts/inter.woff2')}" as="font" type="font/woff2" crossorigin>`,
  ];
  const scripts = ['js/main.js', ...(page.scripts ?? [])]
    .map((s) => `<script type="module" src="${ctx.asset(s)}"></script>`)
    .join('\n');
  const jsonLd = (page.jsonLd ?? [])
    .map((obj) => `<script type="application/ld+json">${JSON.stringify(obj).replace(/</g, '\\u003c')}</script>`)
    .join('\n');
  const robots = page.noindex ? '<meta name="robots" content="noindex">\n' : '';
  const devReload = config.dev ? `<script type="module" src="${ctx.url('__dev/reload.js')}"></script>\n` : '';

  return `<!doctype html>
<html lang="en" data-base="${esc(config.basePath)}"${page.serviceAttr ? ` data-service="${esc(config.serviceUrl)}"` : ''}>
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${esc(buildCsp(ctx, page))}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(title)}</title>
<meta name="description" content="${esc(description)}">
${robots}<link rel="canonical" href="${esc(canonical)}">
<meta name="color-scheme" content="light dark">
<meta name="theme-color" media="(prefers-color-scheme: light)" content="#f6f0e4">
<meta name="theme-color" media="(prefers-color-scheme: dark)" content="#1b1714">
<link rel="icon" href="${ctx.url('favicon.svg')}" type="image/svg+xml">
<link rel="icon" href="${ctx.url('icon-32.png')}" sizes="32x32" type="image/png">
<link rel="apple-touch-icon" href="${ctx.url('apple-touch-icon.png')}">
<link rel="manifest" href="${ctx.url('site.webmanifest')}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Copperwick">
<meta property="og:title" content="${esc(page.ogTitle ?? title)}">
<meta property="og:description" content="${esc(description)}">
<meta property="og:url" content="${esc(canonical)}">
<meta property="og:image" content="${esc(ogImage)}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${esc(ogAlt)}">
<meta property="og:locale" content="en_US">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="${esc(page.ogTitle ?? title)}">
<meta name="twitter:description" content="${esc(description)}">
<meta name="twitter:image" content="${esc(ogImage)}">
<meta name="twitter:image:alt" content="${esc(ogAlt)}">
${preloads.join('\n')}
${page.headExtra ?? ''}<script>${THEME_INIT_SCRIPT}</script>
<style>${ctx.css(page.css ?? [])}</style>
${jsonLd}
${scripts}
${devReload}</head>
<body${page.bodyClass ? ` class="${page.bodyClass}"` : ''}>
<a class="skip-link" href="#main">Skip to content</a>
${page.banner ?? ''}${header(ctx, page)}
<main id="main" tabindex="-1">
${page.body}
</main>
${footer(ctx)}
<script type="application/json" id="release-data">${JSON.stringify(ctx.releaseClient).replace(/</g, '\\u003c')}</script>
</body>
</html>
`;
}

/** Banner shown at the top of legal pages until the owner has reviewed them. */
export function draftBanner() {
  return `<div class="banner banner--draft" role="note">${icon('info')}<span><strong>Draft — pending owner review.</strong> This policy is a working draft and may change before launch.</span></div>\n`;
}
