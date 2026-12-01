import { esc, PLATFORM_NAMES } from '../partials/util.mjs';
import { icon } from '../partials/icons.mjs';

export const meta = {
  path: 'download/',
  title: 'Download Copperwick for macOS, Windows and Linux',
  ogTitle: 'Download Copperwick',
  description:
    'Download Copperwick for macOS (Apple silicon and Intel), Windows 10/11 and Linux (AppImage or .deb). Free 14-day trial with every feature. Checksums and system requirements included.',
  css: ['pages'],
  ogImage: 'og-download.png',
};

const PLATFORM_BLURB = {
  macos: 'One universal app for Apple silicon and Intel Macs.',
  windows: 'An installer, or a portable zip if you’d rather not install.',
  linux: 'An AppImage for most distributions, or a .deb for Debian and Ubuntu.',
};

function copyButton(targetId, label) {
  return `<button class="copy-btn" type="button" data-copy="${targetId}">${icon('copy')}<span data-copy-label>${label}</span></button>`;
}

function assetRow(asset, i) {
  const id = `sha-${asset.platform}-${i}`;
  const sha = asset.sha256
    ? `<code class="sha-value" id="${id}">${esc(asset.sha256)}</code>${copyButton(id, 'Copy')}`
    : '<span class="sha-pending">Published with the release</span>';
  const meta = [asset.sizeLabel || 'Size listed at release', `.${asset.kind === 'appimage' ? 'AppImage' : asset.kind}`].join(' · ');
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
      const list = rel.byPlatform[platform] ?? [];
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

  const appimageName = appimage?.name ?? 'Copperwick.AppImage';
  const debName = deb?.name ?? 'copperwick.deb';
  const cmdApp = `chmod +x ${appimageName}\n./${appimageName}`;
  const cmdDeb = `sudo apt install ./${debName}`;

  return {
    jsonLd: [ctx.softwareJsonLd()],
    body: `<section class="page-head ledger">
  <div class="wrap">
    <p class="kicker">Download</p>
    <h1>Download Copperwick</h1>
    <p class="lede">Every download is the complete app with a 14-day free trial. No account to create, no card to enter. When the trial ends, Copperwick stays readable until you buy a license.</p>
    <p class="release-line"><span class="chip">Version ${esc(rel.version)}</span><span class="chip">${esc(rel.dateLabel)}</span>${rel.prerelease ? '<span class="chip chip--warn">Pre-release</span>' : ''}<a href="${ctx.url('changelog/')}">What’s new</a></p>
    <div class="recommend">
      <a class="btn btn-primary btn-large" href="#downloads" data-download>${icon('download')}<span data-download-label>Choose your download</span></a>
      <p class="fine"><span data-download-meta>Pick your platform below. Every file is the full app.</span> <a href="#first-launch">First-launch steps</a></p>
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
      <p class="fine">Older versions and full release notes are on <a href="${esc(rel.releasesUrl)}">GitHub Releases</a>.</p>
    </div>
  </div>
</section>
<section class="section first-launch" id="first-launch" aria-labelledby="first-launch-title">
  <div class="wrap">
    <div class="first-launch-head">
      <p class="kicker">First launch</p>
      <h2 id="first-launch-title">Opening a pre-release build</h2>
      <p class="lede">These early builds aren’t code-signed yet, so your operating system will check with you the first time you open Copperwick. That’s expected. Here’s how to say yes on each system. Once code signing is set up, these warnings go away and none of this is needed.</p>
    </div>
    <div class="steps-grid">
      <article class="steps-card" id="first-launch-macos" aria-labelledby="fl-mac">
        <h3 id="fl-mac">macOS · Gatekeeper</h3>
        <ol class="steps">
          <li>Open the <code>.dmg</code> and drag Copperwick into <strong>Applications</strong>.</li>
          <li>In Applications, <strong>right-click</strong> (or Control-click) Copperwick and choose <strong>Open</strong>. Then click <strong>Open</strong> in the dialog.</li>
          <li>If the dialog only offers <strong>Done</strong> or <strong>Move to Trash</strong> (macOS 15 and later), click <strong>Done</strong>, open <strong>System Settings → Privacy &amp; Security</strong>, scroll down to <strong>Security</strong> and click <strong>Open Anyway</strong> next to the Copperwick message. Confirm with your password.</li>
        </ol>
        <p class="fine">macOS remembers your choice, so this happens only once.</p>
      </article>
      <article class="steps-card" id="first-launch-windows" aria-labelledby="fl-win">
        <h3 id="fl-win">Windows · SmartScreen</h3>
        <ol class="steps">
          <li>Run the installer, or unzip the portable version and run <code>Copperwick.exe</code>.</li>
          <li>If you see <strong>“Windows protected your PC”</strong>, click <strong>More info</strong>, then <strong>Run anyway</strong>.</li>
          <li>Your browser may also say the file isn’t commonly downloaded. Choose <strong>Keep</strong> (in Edge: <strong>…</strong> → <strong>Keep</strong> → <strong>Show more</strong> → <strong>Keep anyway</strong>).</li>
        </ol>
        <p class="fine">Windows remembers your choice for this version.</p>
      </article>
      <article class="steps-card" id="first-launch-linux" aria-labelledby="fl-linux">
        <h3 id="fl-linux">Linux</h3>
        <p><strong>AppImage:</strong> make it executable, then run it.</p>
        <div class="cmd"><pre id="cmd-appimage"><code>${esc(cmdApp)}</code></pre>${copyButton('cmd-appimage', 'Copy')}</div>
        <p class="fine">If it doesn’t start, your system may need FUSE 2: on Ubuntu 24.04 and later run <code>sudo apt install libfuse2t64</code>, on earlier releases <code>sudo apt install libfuse2</code>.</p>
        <p><strong>Debian / Ubuntu:</strong> install the package with apt.</p>
        <div class="cmd"><pre id="cmd-deb"><code>${esc(cmdDeb)}</code></pre>${copyButton('cmd-deb', 'Copy')}</div>
      </article>
    </div>
  </div>
</section>
<section class="section verify" aria-labelledby="verify-title">
  <div class="wrap verify-grid">
    <div>
      <p class="kicker">Optional</p>
      <h2 id="verify-title">Check your download</h2>
      <p class="lede">Every file has a SHA-256 checksum listed above. Run one command and compare the result to make sure the file arrived intact.</p>
    </div>
    <dl class="verify-list">
      <div><dt>macOS (Terminal)</dt><dd><code>shasum -a 256 ~/Downloads/${esc(rel.primary.macos?.name ?? 'Copperwick.dmg')}</code></dd></div>
      <div><dt>Windows (PowerShell)</dt><dd><code>Get-FileHash $HOME\\Downloads\\${esc(rel.primary.windows?.name ?? 'Copperwick-setup.exe')} -Algorithm SHA256</code></dd></div>
      <div><dt>Linux</dt><dd><code>sha256sum ~/Downloads/${esc(appimageName)}</code></dd></div>
    </dl>
  </div>
</section>`,
  };
}
