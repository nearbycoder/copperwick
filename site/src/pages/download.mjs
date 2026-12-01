import { esc, PLATFORM_NAMES } from '../partials/util.mjs';
import { icon } from '../partials/icons.mjs';

export const meta = {
  path: 'download/',
  title: 'Download Copperwick for macOS, Windows and Linux',
  ogTitle: 'Download Copperwick — Free & Open Source',
  description:
    'Download Copperwick for macOS (Apple silicon and Intel), Windows 10/11 and Linux (AppImage or .deb). Free, open source (MIT), no account required. SHA-256 checksums and first-launch help included.',
  css: ['pages'],
  ogImage: 'og-download.png',
};

const PLATFORM_BLURB = {
  macos: 'One universal app for Apple silicon and Intel Macs.',
  windows: 'An installer for Windows 10/11, or a portable zip if you’d rather not install.',
  linux: 'An AppImage for most distributions, or a .deb for Debian and Ubuntu.',
};

function copyButton(targetId, label) {
  return `<button class="copy-btn" type="button" data-copy="${targetId}">${icon('copy')}<span data-copy-label>${label}</span></button>`;
}

function assetRow(asset, i) {
  const id = `sha-${asset.platform}-${i}`;
  const sha = asset.sha256
    ? `<code class="sha-value" id="${id}">${esc(asset.sha256)}</code>${copyButton(id, 'Copy')}`
    : `<a href="${esc(asset.checksumsUrl || '#verify')}">See SHA256SUMS.txt</a>`;
  const meta = [asset.sizeLabel || 'Size on release', `.${asset.kind === 'appimage' ? 'AppImage' : asset.kind}`].join(' · ');
  return `<li class="asset">
          <div class="asset-head">
            <div>
              <h3>${esc(asset.label)}</h3>
              <p class="asset-meta">${esc(meta)}</p>
            </div>
            <a class="btn btn-primary btn-small" href="${esc(asset.url)}" data-asset-download="${esc(asset.platform)}">${icon('download')}Download<span class="sr-only"> ${esc(asset.label)}</span></a>
          </div>
          <p class="asset-file">${esc(asset.name)}</p>
          <div class="sha"><span class="sha-label">SHA-256</span>${sha}</div>
        </li>`;
}

function reqList(items) {
  return `<ul class="req-list">${items.map((r) => `<li>${esc(r)}</li>`).join('')}</ul>`;
}

export function render(ctx) {
  const rel = ctx.release;
  const req = ctx.requirements;
  const appimage = rel.byPlatform.linux.find((a) => a.kind === 'appimage');
  const deb = rel.byPlatform.linux.find((a) => a.kind === 'deb');
  const cards = ['macos', 'windows', 'linux']
    .map((platform) => {
      const list = (rel.byPlatform[platform] ?? []).map((a) => ({ ...a, checksumsUrl: rel.checksumsUrl }));
      return `<article class="os-card" id="${platform}" data-os-card="${platform}" aria-labelledby="${platform}-title">
        <header class="os-card-head">
          <p class="os-badge" data-os-badge hidden>${icon('check')}Recommended for this computer</p>
          <h2 id="${platform}-title">${PLATFORM_NAMES[platform]}</h2>
          <p>${PLATFORM_BLURB[platform]}</p>
        </header>
        <ul class="asset-list">
        ${list.map(assetRow).join('\n        ')}
        </ul>
        <div class="req">
          <h3>Requirements</h3>
          ${reqList(req[platform] ?? [])}
        </div>
      </article>`;
    })
    .join('\n');

  const appimageName = appimage?.name ?? 'Copperwick-linux-x86_64.AppImage';
  const debName = deb?.name ?? 'copperwick_amd64.deb';
  const cmdApp = `chmod +x ${appimageName}\n./${appimageName}`;
  const cmdDeb = `sudo apt install ./${debName}`;

  return {
    jsonLd: [ctx.softwareJsonLd()],
    body: `<section class="page-head ledger">
  <div class="wrap">
    <p class="kicker">Download</p>
    <h1>Download Copperwick</h1>
    <p class="lede">Free, open source (MIT), and no account required. Every download is the complete native app with SQLCipher encryption and local AI support.</p>
    <p class="release-line">
      <span class="chip">Version ${esc(rel.version)}</span>
      <span class="chip">${esc(rel.dateLabel)}</span>
      <span class="chip chip--sage">MIT License</span>
      <a href="${ctx.url('changelog/')}">Release notes</a>
      <a href="${esc(rel.checksumsUrl)}">SHA256SUMS.txt</a>
      <a href="${esc(rel.sourceUrl)}">View source on GitHub</a>
    </p>
    <div class="recommend">
      <div class="cta-row">
        <a class="btn btn-primary btn-large" href="#downloads" data-download>${icon('download')}<span data-download-label>Choose your download</span></a>
        <a class="btn btn-secondary btn-large" href="${esc(rel.buildingUrl)}">${icon('code')}<span>Build from source</span></a>
      </div>
      <p class="fine"><span data-download-meta>Pick your platform below. Every file is the complete app.</span> <a href="#first-launch">First-launch help for unsigned builds</a></p>
    </div>
  </div>
</section>
<section class="downloads" id="downloads" aria-label="Downloads by platform">
  <div class="wrap">
    <div class="os-grid">
${cards}
    </div>
    <div class="all-req">
      <h2 class="h-small">On every platform</h2>
      ${reqList(req.all ?? [])}
      <p class="fine">All versions, full checksums (<a href="${esc(rel.checksumsUrl)}">SHA256SUMS.txt</a>), and release notes are published on <a href="${esc(rel.releasesUrl)}">GitHub Releases</a>.</p>
    </div>
  </div>
</section>
<section class="section first-launch" id="first-launch" aria-labelledby="first-launch-title">
  <div class="wrap">
    <div class="first-launch-head">
      <p class="kicker">First launch</p>
      <h2 id="first-launch-title">Opening an unsigned build</h2>
      <p class="lede">Open-source Copperwick releases are not signed with a paid Apple Developer ID or Windows Authenticode certificate yet, so your operating system shows a one-time warning on first launch. Here is the exact step on each platform.</p>
    </div>
    <div class="steps-grid">
      <article class="steps-card" id="first-launch-macos" aria-labelledby="fl-mac">
        <h3 id="fl-mac">macOS · Gatekeeper</h3>
        <ol class="steps">
          <li>Open <code>Copperwick-macos-universal.dmg</code> and drag <strong>Copperwick.app</strong> into <strong>Applications</strong>.</li>
          <li>Double-click <strong>Copperwick</strong> in Applications once; click <strong>Done</strong> on the Gatekeeper dialog.</li>
          <li>Open <strong>System Settings → Privacy &amp; Security</strong>, scroll down to <strong>Security</strong>, and click <strong>Open Anyway</strong> beside Copperwick. Confirm with Touch ID or your password.</li>
        </ol>
        <p class="fine">macOS remembers your choice, so this happens only once per downloaded release.</p>
      </article>
      <article class="steps-card" id="first-launch-windows" aria-labelledby="fl-win">
        <h3 id="fl-win">Windows · SmartScreen</h3>
        <ol class="steps">
          <li>Run <code>Copperwick-windows-x64-setup.exe</code> (or unzip the portable archive and run <code>Copperwick.exe</code>).</li>
          <li>On <strong>“Windows protected your PC”</strong>, click <strong>More info</strong>, then click <strong>Run anyway</strong>.</li>
          <li>If your browser asks whether to keep the download, choose <strong>Keep</strong>.</li>
        </ol>
        <p class="fine">Windows remembers your approval for this version.</p>
      </article>
      <article class="steps-card" id="first-launch-linux" aria-labelledby="fl-linux">
        <h3 id="fl-linux">Linux</h3>
        <p><strong>AppImage:</strong> make it executable, then run it.</p>
        <div class="cmd"><pre id="cmd-appimage"><code>${esc(cmdApp)}</code></pre>${copyButton('cmd-appimage', 'Copy')}</div>
        <p class="fine">If FUSE 2 isn’t installed, run with <code>--appimage-extract-and-run</code> or install <code>libfuse2</code> / <code>libfuse2t64</code>.</p>
        <p><strong>Debian / Ubuntu:</strong> install the package with apt.</p>
        <div class="cmd"><pre id="cmd-deb"><code>${esc(cmdDeb)}</code></pre>${copyButton('cmd-deb', 'Copy')}</div>
      </article>
    </div>
  </div>
</section>
<section class="section verify" id="verify" aria-labelledby="verify-title">
  <div class="wrap verify-grid">
    <div>
      <p class="kicker">Integrity</p>
      <h2 id="verify-title">Verify your download</h2>
      <p class="lede">Every release ships with a <a href="${esc(rel.checksumsUrl)}">SHA256SUMS.txt</a> file and per-file SHA-256 checksums above. Run one command to confirm your download arrived intact.</p>
    </div>
    <dl class="verify-list">
      <div><dt>macOS (Terminal)</dt><dd><code>shasum -a 256 ~/Downloads/${esc(rel.primary.macos?.name ?? 'Copperwick-macos-universal.dmg')}</code></dd></div>
      <div><dt>Windows (PowerShell)</dt><dd><code>Get-FileHash $HOME\\Downloads\\${esc(rel.primary.windows?.name ?? 'Copperwick-windows-x64-setup.exe')} -Algorithm SHA256</code></dd></div>
      <div><dt>Linux</dt><dd><code>sha256sum ~/Downloads/${esc(appimageName)}</code></dd></div>
    </dl>
  </div>
</section>`,
  };
}
