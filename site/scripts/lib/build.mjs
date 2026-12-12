// The static site build: data + templates + assets -> dist/.

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import zlib from 'node:zlib';

import { processMedia } from './media.mjs';

const PAGES = [
  { file: 'home.mjs', out: 'index.html' },
  { file: 'download.mjs', out: 'download/index.html' },
  { file: 'changelog.mjs', out: 'changelog/index.html' },
  { file: 'privacy.mjs', out: 'privacy/index.html' },
  { file: 'not-found.mjs', out: '404.html' },
];

const CSS_BUNDLES = {
  base: ['fonts.css', 'tokens.css', 'base.css'],
  home: ['home.css'],
  pages: ['pages.css'],
};

function readJson(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (error) {
    throw new Error(`Could not read ${path.basename(file)}: ${error.message}`);
  }
}

function hashOf(buffer, length = 10) {
  return crypto.createHash('sha256').update(buffer).digest('hex').slice(0, length);
}

export function cspHash(source) {
  return `sha256-${crypto.createHash('sha256').update(source).digest('base64')}`;
}

// ---------- CSS ----------

function stripComments(css) {
  return css.replace(/\/\*[\s\S]*?\*\//g, '');
}

function prefixSelector(selectorList, root) {
  return selectorList
    .split(',')
    .map((s) => {
      const sel = s.trim();
      if (sel === ':root') return root;
      if (sel.startsWith(':root')) return root + sel.slice(5);
      return `${root} ${sel}`;
    })
    .join(',');
}

/**
 * `@dark { selector { … } }` expands to the same rules under `prefers-color-scheme: dark` (unless the
 * visitor chose light with the toggle) and under `:root[data-theme="dark"]` (toggle chose dark).
 */
export function expandDark(css) {
  let out = '';
  let i = 0;
  for (;;) {
    const at = css.indexOf('@dark', i);
    if (at === -1) {
      out += css.slice(i);
      break;
    }
    out += css.slice(i, at);
    const open = css.indexOf('{', at);
    let depth = 0;
    let j = open;
    for (; j < css.length; j++) {
      if (css[j] === '{') depth++;
      else if (css[j] === '}') {
        depth--;
        if (depth === 0) break;
      }
    }
    const inner = css.slice(open + 1, j);
    const rules = [...inner.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({ sel: m[1].trim(), body: m[2].trim() }));
    const media = rules.map((r) => `${prefixSelector(r.sel, ':root:not([data-theme="light"])')}{${r.body}}`).join('\n');
    const attr = rules.map((r) => `${prefixSelector(r.sel, ':root[data-theme="dark"]')}{${r.body}}`).join('\n');
    out += `@media (prefers-color-scheme: dark){\n${media}\n}\n${attr}\n`;
    i = j + 1;
  }
  return out;
}

export function minifyCss(css) {
  // Split around quoted strings so url("data:...") and content:"..." are never altered.
  return css
    .split(/("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')/g)
    .map((part, i) => {
      if (i % 2 === 1) return part;
      return part
        .replace(/\s+/g, ' ')
        .replace(/\s*([{};,>])\s*/g, '$1')
        .replace(/:\s+/g, ':')
        .replace(/;}/g, '}');
    })
    .join('')
    .trim();
}

export function minifyJs(src) {
  let out = '';
  let i = 0;
  let prevSig = '';
  let prevWord = '';
  const n = src.length;
  const regexAllowedBefore = new Set(['', '(', ',', '=', ':', '[', '!', '&', '|', '?', '{', '}', ';', '\n', '+', '-', '*', '%', '^', '~', '<', '>']);
  const regexAllowedWords = new Set(['return', 'case', 'throw', 'in', 'of', 'typeof', 'void', 'delete', 'new', 'else', 'do']);

  while (i < n) {
    const ch = src[i];
    const next = src[i + 1];
    // String or template literal
    if (ch === "'" || ch === '"' || ch === '`') {
      const quote = ch;
      out += ch;
      i++;
      while (i < n) {
        const c = src[i];
        out += c;
        i++;
        if (c === '\\' && i < n) {
          out += src[i++];
        } else if (c === quote) {
          break;
        }
      }
      prevSig = quote;
      prevWord = '';
      continue;
    }
    // Line comment
    if (ch === '/' && next === '/') {
      i += 2;
      while (i < n && src[i] !== '\n') i++;
      continue;
    }
    // Block comment
    if (ch === '/' && next === '*') {
      i += 2;
      while (i < n && !(src[i] === '*' && src[i + 1] === '/')) i++;
      i += 2;
      out += ' ';
      continue;
    }
    // Regex literal
    if (ch === '/' && (regexAllowedBefore.has(prevSig) || regexAllowedWords.has(prevWord))) {
      out += ch;
      i++;
      let inClass = false;
      while (i < n) {
        const c = src[i];
        out += c;
        i++;
        if (c === '\\' && i < n) {
          out += src[i++];
        } else if (c === '[') {
          inClass = true;
        } else if (c === ']') {
          inClass = false;
        } else if (c === '/' && !inClass) {
          break;
        }
      }
      prevSig = '/';
      prevWord = '';
      continue;
    }
    if (/[a-zA-Z0-9_$]/.test(ch)) {
      let start = i;
      while (i < n && /[a-zA-Z0-9_$]/.test(src[i])) i++;
      const word = src.slice(start, i);
      out += word;
      prevWord = word;
      prevSig = word[word.length - 1];
      continue;
    }
    out += ch;
    if (ch !== ' ' && ch !== '\t' && ch !== '\r') {
      prevSig = ch;
      prevWord = '';
    }
    i++;
  }
  return out
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .join('\n') + '\n';
}

export function minifyHtml(html) {
  // Preserve <pre>, <code>, <script>, <style>, <textarea> verbatim (keeps inline CSP hashes intact).
  return html
    .split(/(<(?:pre|code|script|style|textarea)\b[^>]*>[\s\S]*?<\/(?:pre|code|script|style|textarea)>)/gi)
    .map((part, i) => {
      if (i % 2 === 1) return part;
      return part
        .replace(/<!--[\s\S]*?-->/g, '')
        .replace(/[ \t]*\n+[ \t]*/g, '\n')
        .replace(/[ \t]{2,}/g, ' ');
    })
    .join('');
}

// ---------- build ----------

export async function build(config, { log = console.log, quiet = false } = {}) {
  const started = performance.now();
  const { srcDir, dataDir, outDir, basePath } = config;
  const say = quiet ? () => {} : log;

  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });

  // Data
  const release = readJson(path.join(dataDir, 'release.json'));
  const changelog = readJson(path.join(dataDir, 'changelog.json'));
  const requirements = readJson(path.join(dataDir, 'requirements.json'));
  const { releaseInfo } = await import(pathToFileURL(path.join(srcDir, 'partials/util.mjs')).href);
  const rel = releaseInfo(release);

  // Hashed assets: fonts and scripts
  const assets = new Map();
  const writeHashed = (logical, buffer) => {
    const ext = path.extname(logical);
    const outRel = `${logical.slice(0, -ext.length)}.${hashOf(buffer)}${ext}`;
    fs.mkdirSync(path.dirname(path.join(outDir, outRel)), { recursive: true });
    fs.writeFileSync(path.join(outDir, outRel), buffer);
    assets.set(logical, basePath + outRel);
  };
  const copyHashed = (logical) => {
    const src = path.join(srcDir, logical);
    writeHashed(logical, fs.readFileSync(src));
  };
  for (const font of fs.readdirSync(path.join(srcDir, 'fonts'))) {
    if (font.endsWith('.woff2')) copyHashed(`fonts/${font}`);
  }
  for (const file of ['OFL-Fraunces.txt', 'OFL-Inter.txt', 'OFL-IBMPlexMono.txt']) {
    fs.copyFileSync(path.join(srcDir, 'fonts', file), path.join(outDir, 'fonts', file));
  }
  for (const js of fs.readdirSync(path.join(srcDir, 'js'))) {
    if (js.endsWith('.js')) {
      const source = fs.readFileSync(path.join(srcDir, 'js', js), 'utf8');
      writeHashed(`js/${js}`, Buffer.from(minifyJs(source), 'utf8'));
    }
  }
  const asset = (logical) => {
    const url = assets.get(logical);
    if (!url) throw new Error(`unknown asset: ${logical}`);
    return url;
  };

  // Static files (icons) and social images, published at stable URLs
  for (const file of fs.readdirSync(path.join(srcDir, 'static'))) {
    fs.copyFileSync(path.join(srcDir, 'static', file), path.join(outDir, file));
  }
  fs.mkdirSync(path.join(outDir, 'og'), { recursive: true });
  for (const file of fs.readdirSync(path.join(srcDir, 'og'))) {
    if (file.endsWith('.png')) fs.copyFileSync(path.join(srcDir, 'og', file), path.join(outDir, 'og', file));
  }

  // Media
  const { media, placeholders } = processMedia({
    srcDir: path.join(srcDir, 'media'),
    outDir,
    cacheDir: config.cacheDir,
    basePath,
    log: say,
  });

  // CSS
  const cssCache = new Map();
  const cssFile = (name) => {
    if (!cssCache.has(name)) {
      let css = stripComments(fs.readFileSync(path.join(srcDir, 'styles', name), 'utf8'));
      css = expandDark(css);
      css = css.replace(/\{\{asset:([^}]+)\}\}/g, (_, logical) => asset(logical.trim()));
      cssCache.set(name, minifyCss(css));
    }
    return cssCache.get(name);
  };
  const cssFor = (bundles) => [...CSS_BUNDLES.base, ...bundles.flatMap((b) => CSS_BUNDLES[b] ?? [b])].map(cssFile).join('');

  // Template context
  const { THEME_INIT_SCRIPT, layout } = await import(pathToFileURL(path.join(srcDir, 'partials/layout.mjs')).href);
  const { esc } = await import(pathToFileURL(path.join(srcDir, 'partials/util.mjs')).href);
  const url = (p = '') => basePath + String(p).replace(/^\/+/, '');
  const abs = (p = '') => config.siteOrigin + url(p);

  const picture = (file, { alt, sizes, eager = false, className = '', dark } = {}) => {
    const meta = media.get(file);
    if (!meta || meta.kind !== 'image') throw new Error(`missing image src/media/${file}`);
    if (alt === undefined) throw new Error(`picture(${file}) needs alt text`);
    const srcset = (list) => list.map((v) => `${v.url} ${v.w}w`).join(', ');
    const fallback = meta.webp.length ? meta.webp : meta.png;
    const fallbackImg = fallback.find((v) => v.w >= 1280) ?? fallback[fallback.length - 1];
    const sources = [];
    if (dark) {
      const d = media.get(dark);
      if (!d) throw new Error(`missing image src/media/${dark}`);
      const dFallback = d.webp.length ? d.webp : d.png;
      if (d.avif.length) sources.push(`<source type="image/avif" media="(prefers-color-scheme: dark)" data-scheme="dark" srcset="${srcset(d.avif)}" sizes="${sizes}">`);
      sources.push(`<source${d.webp.length ? ' type="image/webp"' : ''} media="(prefers-color-scheme: dark)" data-scheme="dark" srcset="${srcset(dFallback)}" sizes="${sizes}">`);
    }
    if (meta.avif.length) sources.push(`<source type="image/avif" srcset="${srcset(meta.avif)}" sizes="${sizes}">`);
    const loading = eager ? 'fetchpriority="high"' : 'loading="lazy"';
    return `<picture${className ? ` class="${className}"` : ''}>${sources.join('')}<img src="${fallbackImg.url}" srcset="${srcset(fallback)}" sizes="${sizes}" width="${meta.width}" height="${meta.height}" alt="${esc(alt)}" ${loading} decoding="${eager ? 'sync' : 'async'}"></picture>`;
  };
  const mediaUrl = (file) => media.get(file)?.url ?? '';

  const softwareJsonLd = () => ({
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Copperwick',
    applicationCategory: 'FinanceApplication',
    operatingSystem: 'macOS, Windows, Linux',
    softwareVersion: rel.version,
    isAccessibleForFree: true,
    license: `${rel.sourceUrl}/blob/main/LICENSE`,
    codeRepository: rel.sourceUrl,
    description:
      'A free, open-source, private budgeting app for macOS, Windows and Linux. Import bank files, budget, and ask questions in plain English with on-device AI.',
    url: abs(''),
    downloadUrl: abs('download/'),
    releaseNotes: abs('changelog/'),
    image: abs('og/og-home.png'),
    offers: {
      '@type': 'Offer',
      price: '0',
      priceCurrency: 'USD',
      availability: 'https://schema.org/InStock',
    },
  });

  const releaseClient = {
    version: rel.version,
    unsigned: true,
    downloadPage: url('download/'),
    checksumsUrl: rel.checksumsUrl,
    sourceUrl: rel.sourceUrl,
    assets: rel.assets.map(({ platform, label, kind, name, url: href, size, sizeLabel }) => ({ platform, label, kind, name, url: href, size, sizeLabel })),
  };

  const ctx = {
    config,
    release: rel,
    rawRelease: release,
    changelog,
    requirements,
    url,
    abs,
    asset,
    picture,
    mediaUrl,
    softwareJsonLd,
    releaseClient,
    inlineScriptHashes: [cspHash(THEME_INIT_SCRIPT)],
    css: cssFor,
  };

  // Pages
  const report = [];
  const sitemap = [];
  for (const page of PAGES) {
    const mod = await import(pathToFileURL(path.join(srcDir, 'pages', page.file)).href);
    const rendered = mod.render(ctx);
    const meta = { ...mod.meta, ...rendered };
    const html = minifyHtml(layout(ctx, meta));
    const outFile = path.join(outDir, page.out);
    fs.mkdirSync(path.dirname(outFile), { recursive: true });
    fs.writeFileSync(outFile, html);
    report.push({ page: page.out, bytes: Buffer.byteLength(html), gzip: zlib.gzipSync(html).length });
    if (!meta.noindex && page.out !== '404.html') sitemap.push({ loc: abs(meta.path), priority: meta.path === '' ? '1.0' : '0.7' });
  }

  // sitemap.xml, robots.txt, web manifest
  const lastmod = new Date().toISOString().slice(0, 10);
  fs.writeFileSync(path.join(outDir, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${sitemap.map((s) => `  <url><loc>${esc(s.loc)}</loc><lastmod>${lastmod}</lastmod><priority>${s.priority}</priority></url>`).join('\n')}
</urlset>
`);
  fs.writeFileSync(path.join(outDir, 'robots.txt'), `User-agent: *\nAllow: /\n\nSitemap: ${abs('sitemap.xml')}\n`);
  fs.writeFileSync(path.join(outDir, 'site.webmanifest'), `${JSON.stringify({
    name: 'Copperwick',
    short_name: 'Copperwick',
    description: 'Free, open-source private budgeting for Mac, Windows and Linux.',
    start_url: basePath,
    scope: basePath,
    display: 'browser',
    background_color: '#f6f0e4',
    theme_color: '#b4643a',
    icons: [
      { src: 'icon-192.png', sizes: '192x192', type: 'image/png' },
      { src: 'icon-512.png', sizes: '512x512', type: 'image/png' },
      { src: 'icon-maskable-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
    ],
  }, null, 2)}\n`);

  if (config.dev) {
    fs.mkdirSync(path.join(outDir, '__dev'), { recursive: true });
    fs.writeFileSync(path.join(outDir, '__dev', 'reload.js'),
      "const es = new EventSource('/__dev/events');\nes.addEventListener('reload', () => location.reload());\n");
  }

  // Warnings worth seeing before publishing
  const warnings = [];
  const incomplete = rel.assets.filter((a) => !a.size || !a.sha256);
  if (incomplete.length) warnings.push(`data/release.json: ${incomplete.length} of ${rel.assets.length} installers have no size/sha256 yet`);
  if (placeholders.length) warnings.push(`src/media: still placeholders: ${placeholders.join(', ')}`);

  const ms = Math.round(performance.now() - started);
  if (!quiet) {
    say(`Built ${PAGES.length} pages to ${path.relative(process.cwd(), outDir) || '.'} in ${ms} ms (base ${basePath})`);
    for (const r of report) say(`  ${r.page.padEnd(26)} ${(r.bytes / 1024).toFixed(1).padStart(6)} KB  (${(r.gzip / 1024).toFixed(1)} KB gzip)`);
    for (const w of warnings) say(`  ! ${w}`);
  }
  return { report, warnings, ms };
}
