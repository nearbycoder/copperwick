// Copperwick site: progressive enhancement for every page.
// No third-party code, no cookies, no tracking. The only storage is the theme choice (localStorage).

const doc = document.documentElement;
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const prefersDark = matchMedia('(prefers-color-scheme: dark)');
const idle = window.requestIdleCallback ?? ((cb) => setTimeout(cb, 1));

const release = (() => {
  try {
    return JSON.parse(document.getElementById('release-data')?.textContent ?? '{}');
  } catch {
    return {};
  }
})();

const PLATFORM_NAMES = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

// ---------- Utilities ----------

let liveRegion;
let announceTimer;
function announce(message) {
  if (!liveRegion) return;
  clearTimeout(announceTimer);
  liveRegion.textContent = '';
  announceTimer = setTimeout(() => {
    liveRegion.textContent = message;
  }, 60);
}

function onVisible(elements, callback, options = { threshold: 0.3 }) {
  const list = [...elements];
  if (!list.length) return;
  if (!('IntersectionObserver' in window)) {
    list.forEach(callback);
    return;
  }
  let remaining = list.length;
  const io = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting) {
        io.unobserve(entry.target);
        remaining -= 1;
        if (remaining <= 0) io.disconnect();
        callback(entry.target);
      }
    }
  }, options);
  list.forEach((el) => io.observe(el));
}

// ---------- Theme ----------

function currentTheme() {
  return doc.dataset.theme || (prefersDark.matches ? 'dark' : 'light');
}

function syncThemePictures() {
  const explicit = doc.dataset.theme;
  for (const source of document.querySelectorAll('source[data-scheme]')) {
    if (source.dataset.media === undefined) source.dataset.media = source.media;
    source.media = explicit ? (explicit === source.dataset.scheme ? 'all' : 'not all') : source.dataset.media;
  }
}

function applyThemeUi() {
  const dark = currentTheme() === 'dark';
  for (const button of document.querySelectorAll('[data-theme-toggle]')) {
    button.setAttribute('aria-pressed', String(dark));
  }
  syncThemePictures();
  document.dispatchEvent(new CustomEvent('cw:themechange', { detail: { theme: currentTheme() } }));
}

function initTheme() {
  for (const button of document.querySelectorAll('[data-theme-toggle]')) {
    button.addEventListener('click', () => {
      const next = currentTheme() === 'dark' ? 'light' : 'dark';
      doc.dataset.theme = next;
      try {
        localStorage.setItem('cw-theme', next);
      } catch {
        // Storage can be unavailable (private mode, blocked site data); the choice lasts for this page only.
      }
      applyThemeUi();
    });
  }
  prefersDark.addEventListener('change', () => {
    if (!doc.dataset.theme) applyThemeUi();
  });
  applyThemeUi();
}

// ---------- Navigation ----------

function initNav() {
  const header = document.querySelector('[data-header]');
  const button = header?.querySelector('[data-nav-toggle]');
  if (!header || !button) return;
  const setOpen = (open) => {
    header.classList.toggle('nav-open', open);
    button.setAttribute('aria-expanded', String(open));
  };
  button.addEventListener('click', () => setOpen(!header.classList.contains('nav-open')));
  for (const link of header.querySelectorAll('.site-nav a')) link.addEventListener('click', () => setOpen(false));
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && header.classList.contains('nav-open')) {
      setOpen(false);
      button.focus();
    }
  });
}

// ---------- OS detection and download buttons ----------

function detectOs() {
  const uaData = navigator.userAgentData;
  const ua = navigator.userAgent || '';
  const platform = `${uaData?.platform ?? ''} ${navigator.platform ?? ''}`;
  if (uaData?.mobile || /Android|iPhone|iPad|iPod/i.test(ua)) return 'mobile';
  if (/Mac/i.test(platform) || /Macintosh|Mac OS X/i.test(ua)) {
    return navigator.maxTouchPoints > 1 ? 'mobile' : 'macos';
  }
  if (/Win/i.test(platform) || /Windows/i.test(ua)) return 'windows';
  if (/CrOS|Chrome OS/i.test(`${platform} ${ua}`)) return 'other';
  if (/Linux/i.test(platform) || /Linux|X11/i.test(ua)) return 'linux';
  return 'other';
}

function primaryAsset(os) {
  return (release.assets ?? []).find((asset) => asset.platform === os) ?? null;
}

function assetMeta(asset) {
  const ext = asset.kind === 'appimage' ? 'AppImage' : asset.kind;
  return [`Version ${release.version}`, asset.sizeLabel, `.${ext}`, 'free & open source (MIT)'].filter(Boolean).join(' · ');
}

function initDownloads() {
  const os = detectOs();
  doc.dataset.os = os;
  const asset = primaryAsset(os);

  for (const button of document.querySelectorAll('[data-download]')) {
    const label = button.querySelector('[data-download-label]');
    if (asset) {
      button.href = asset.url;
      button.dataset.assetPlatform = os;
      if (label) label.textContent = `Download for ${PLATFORM_NAMES[os]}`;
    } else if (os === 'mobile' && !button.getAttribute('href').startsWith('#')) {
      button.href = release.downloadPage ?? button.href;
      if (label) label.textContent = 'Get it for Mac, Windows or Linux';
    }
  }
  for (const meta of document.querySelectorAll('[data-download-meta]')) {
    if (asset) meta.textContent = `${assetMeta(asset)}.`;
    else if (os === 'mobile') meta.textContent = 'Copperwick is a desktop app. Open this page on your computer to download it.';
  }

  // Highlight visitor's platform on download page and hero quick strip.
  const card = asset ? document.querySelector(`[data-os-card="${os}"]`) : null;
  if (card) {
    card.classList.add('is-recommended');
    card.querySelector('[data-os-badge]')?.removeAttribute('hidden');
  }
  if (asset) {
    document.querySelector(`.quick-file[data-asset-download="${os}"]`)?.classList.add('is-current');
  }
}

let tipParts;
function downloadTip(platform) {
  const page = release.downloadPage ?? '/';
  const tips = {
    macos: 'Unsigned build: drag Copperwick to Applications, open once, then go to System Settings → Privacy & Security → Open Anyway.',
    windows: 'Unsigned build: if SmartScreen says “Windows protected your PC”, click More info, then Run anyway.',
    linux: 'Make the AppImage executable (chmod +x) and run it, or install the .deb package with apt.',
  };
  if (!Object.hasOwn(tips, platform)) return;
  if (!tipParts) {
    const tip = document.createElement('section');
    tip.className = 'download-tip';
    tip.dataset.downloadTip = '';
    tip.setAttribute('aria-labelledby', 'download-tip-title');

    const heading = document.createElement('h2');
    heading.id = 'download-tip-title';
    heading.textContent = 'Your download is starting';

    const body = document.createElement('p');
    const linkWrap = document.createElement('p');
    const guideLink = document.createElement('a');
    guideLink.textContent = 'Step-by-step first-launch guide';
    linkWrap.append(guideLink);

    const closeBtn = document.createElement('button');
    closeBtn.className = 'icon-btn';
    closeBtn.type = 'button';
    closeBtn.dataset.closeTip = '';
    const svgNs = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(svgNs, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('fill', 'none');
    svg.setAttribute('stroke', 'currentColor');
    svg.setAttribute('stroke-width', '1.75');
    svg.setAttribute('stroke-linecap', 'round');
    svg.setAttribute('aria-hidden', 'true');
    svg.setAttribute('focusable', 'false');
    const pathEl = document.createElementNS(svgNs, 'path');
    pathEl.setAttribute('d', 'M6 6l12 12M18 6 6 18');
    svg.append(pathEl);
    const sr = document.createElement('span');
    sr.className = 'sr-only';
    sr.textContent = 'Close';
    closeBtn.append(svg, sr);
    closeBtn.addEventListener('click', () => {
      tip.hidden = true;
    });

    tip.append(heading, body, linkWrap, closeBtn);
    document.body.append(tip);
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && !tip.hidden) tip.hidden = true;
    });
    tipParts = { tip, body, guideLink };
  }
  tipParts.body.textContent = tips[platform];
  tipParts.guideLink.href = `${page}#first-launch-${platform}`;
  tipParts.tip.hidden = false;
  announce('Your download is starting. Unsigned builds take one extra step on first launch.');
}

function initDownloadTips() {
  if (!release.unsigned) return;
  document.addEventListener('click', (event) => {
    const link = event.target.closest?.('a[data-asset-platform], a[data-asset-download]');
    if (!link) return;
    downloadTip(link.dataset.assetPlatform || link.dataset.assetDownload);
  });
}

// ---------- Reveal-on-scroll and odometers ----------

function initReveal() {
  const targets = document.querySelectorAll('[data-reveal]:not([data-reveal="manual"])');
  if (reduceMotion.matches) {
    targets.forEach((el) => el.classList.add('is-in'));
    return;
  }
  onVisible(targets, (el) => el.classList.add('is-in'), { threshold: 0.35, rootMargin: '0px 0px -5% 0px' });
}

const STRIP = Array.from({ length: 30 }, (_, i) => i % 10).join('\n');

function buildOdometer(el) {
  const target = el.textContent.trim();
  const digits = target.replace(/\D/g, '');
  const from = (el.dataset.from ?? '0').replace(/\D/g, '');
  const fromDigits = from.padStart(digits.length, '0').slice(-digits.length);
  const delay = Number(el.dataset.delay ?? 0);
  let index = 0;
  const visual = document.createElement('span');
  visual.setAttribute('aria-hidden', 'true');
  visual.className = 'odo-visual';
  for (const ch of target) {
    if (/\d/.test(ch)) {
      const fromDigit = Number(fromDigits[index]);
      const position = digits.length - index - 1;
      const to = Number(ch) + (position === 0 ? 20 : 10);
      const digit = document.createElement('span');
      digit.className = 'odo-digit';
      const strip = document.createElement('span');
      strip.className = 'odo-strip';
      strip.textContent = STRIP;
      strip.style.setProperty('--from', String(fromDigit));
      strip.style.setProperty('--to', String(to));
      strip.style.setProperty('--odo-delay', `${delay + index * 90}ms`);
      strip.style.setProperty('--odo-dur', `${1500 + position * 250}ms`);
      digit.append(strip);
      visual.append(digit);
      index += 1;
    } else {
      visual.append(document.createTextNode(ch));
    }
  }
  const text = document.createElement('span');
  text.className = 'sr-only';
  text.textContent = target;
  el.replaceChildren(text, visual);
}

function initOdometers() {
  const els = document.querySelectorAll('[data-odometer]');
  if (!els.length || reduceMotion.matches) return;
  els.forEach(buildOdometer);
  onVisible(els, (el) => {
    requestAnimationFrame(() => requestAnimationFrame(() => el.classList.add('is-rolling')));
  }, { threshold: 0.6 });
}

// ---------- Ask demo (interactive sample question switcher + typed reveal) ----------

function initAsk() {
  const demo = document.querySelector('[data-ask]');
  if (!demo) return;
  const tabs = [...document.querySelectorAll('[data-ask-tab]')];
  const panels = [...demo.querySelectorAll('[data-ask-panel]')];
  let typingTimer;
  let stampTimer;
  const typed = demo.querySelector('[data-typed]');

  const activatePanel = (id, immediate = false) => {
    clearTimeout(typingTimer);
    clearTimeout(stampTimer);
    if (typed) {
      typed.classList.remove('is-typing');
      if (typed.dataset.typed) typed.textContent = typed.dataset.typed;
    }
    for (const tab of tabs) {
      const active = tab.dataset.askTab === id;
      tab.classList.toggle('is-active', active);
      tab.setAttribute('aria-selected', String(active));
    }
    for (const panel of panels) {
      const active = panel.dataset.askPanel === id;
      panel.hidden = !active;
      panel.classList.toggle('is-active', active);
      if (active) {
        const stamp = panel.querySelector('[data-reveal="manual"]');
        if (immediate || reduceMotion.matches) {
          demo.classList.add('is-answered');
          if (stamp) stamp.classList.add('is-in');
        } else {
          demo.classList.add('is-answered');
          if (stamp) {
            stamp.classList.remove('is-in');
            requestAnimationFrame(() => stamp.classList.add('is-in'));
          }
        }
      }
    }
  };

  for (const tab of tabs) {
    tab.addEventListener('click', () => activatePanel(tab.dataset.askTab, false));
  }

  const firstStamp = panels[0]?.querySelector('[data-reveal="manual"]');
  const finish = () => {
    demo.classList.add('is-answered');
    if (firstStamp) {
      clearTimeout(stampTimer);
      stampTimer = setTimeout(() => firstStamp.classList.add('is-in'), reduceMotion.matches ? 0 : 900);
    }
  };
  if (reduceMotion.matches || !typed) {
    finish();
    return;
  }
  const text = typed.dataset.typed;
  typed.textContent = '';
  typed.classList.add('is-typing');
  onVisible([demo], () => {
    let i = 0;
    const step = () => {
      i += 1;
      typed.textContent = text.slice(0, i);
      if (i < text.length) {
        typingTimer = setTimeout(step, 24 + Math.random() * 28);
      } else {
        typingTimer = setTimeout(() => {
          typed.classList.remove('is-typing');
          finish();
        }, 320);
      }
    };
    typingTimer = setTimeout(step, 260);
  }, { threshold: 0.45 });
}

// ---------- Hero demo video ----------

function initHeroVideo() {
  const wrap = document.querySelector('[data-hero]');
  const video = wrap?.querySelector('[data-hero-video]');
  const button = wrap?.querySelector('[data-video-toggle]');
  if (!video || !button || !video.querySelector('source')) return;
  const label = button.querySelector('[data-video-label]');
  let userPaused = false;
  const setState = (playing) => {
    button.dataset.state = playing ? 'playing' : 'paused';
    label.textContent = playing ? 'Pause walkthrough' : 'Play walkthrough';
  };
  const play = () => {
    video.preload = 'auto';
    const attempt = video.play();
    attempt?.catch(() => setState(false));
  };
  setState(false);
  button.hidden = false;
  video.addEventListener('playing', () => {
    video.classList.add('is-playing');
    setState(true);
  });
  video.addEventListener('pause', () => setState(false));
  button.addEventListener('click', () => {
    if (video.paused) {
      userPaused = false;
      play();
    } else {
      userPaused = true;
      video.pause();
    }
  });

  let inViewport = true;
  if ('IntersectionObserver' in window) {
    new IntersectionObserver(([entry]) => {
      inViewport = entry.isIntersecting;
      if (!inViewport && !video.paused) video.pause();
      else if (inViewport && !document.hidden && video.paused && video.classList.contains('is-playing') && !userPaused) play();
    }, { threshold: 0.15 }).observe(wrap);
  }
  document.addEventListener('visibilitychange', () => {
    if (document.hidden && !video.paused) video.pause();
    else if (!document.hidden && inViewport && video.paused && video.classList.contains('is-playing') && !userPaused) play();
  });

  // Keep dark-mode hero showing the real dark-mode Overview still by default; let visitors press Play anytime.
  const autoplay = !reduceMotion.matches && currentTheme() !== 'dark' && matchMedia('(min-width: 900px)').matches && !navigator.connection?.saveData;
  if (!autoplay) return;
  const start = () => setTimeout(() => idle(() => onVisible([wrap], () => !userPaused && play(), { threshold: 0.5 })), 2600);
  if (document.readyState === 'complete') start();
  else addEventListener('load', start, { once: true });
}

// ---------- Light/dark comparison ----------

function initCompare() {
  for (const root of document.querySelectorAll('[data-compare]')) {
    const frame = root.querySelector('.compare-frame');
    const range = root.querySelector('[data-compare-range]');
    if (!frame || !range) continue;
    const describe = (v) => (v >= 98 ? 'All light' : v <= 2 ? 'All dark' : `${v}% light, ${100 - v}% dark`);
    const set = (value) => {
      const v = Math.round(Number(value));
      frame.style.setProperty('--pos', `${v}%`);
      range.value = String(v);
      range.setAttribute('aria-valuetext', describe(v));
    };
    const preferred = () => (currentTheme() === 'dark' ? 28 : 72);
    range.addEventListener('input', () => {
      frame.classList.remove('is-gliding');
      set(range.value);
    });
    set(preferred());
    document.addEventListener('cw:themechange', () => {
      frame.classList.add('is-gliding');
      set(preferred());
    });
  }
}

// ---------- Vault ----------

function initVault() {
  const vault = document.querySelector('[data-vault]');
  if (!vault) return;
  const button = vault.querySelector('[data-vault-toggle]');
  const set = (open) => {
    vault.classList.toggle('is-open', open);
    if (button) button.textContent = open ? 'Close the vault' : 'Open the vault';
  };
  if (button) {
    button.hidden = false;
    button.addEventListener('click', () => set(!vault.classList.contains('is-open')));
  }
  if (reduceMotion.matches) {
    set(true);
    return;
  }
  set(false);
  onVisible([vault], () => set(true), { threshold: 0.55 });
}

// ---------- Copy buttons ----------

function initCopy() {
  document.addEventListener('click', async (event) => {
    const button = event.target.closest?.('[data-copy]');
    if (!button) return;
    const target = document.getElementById(button.dataset.copy);
    if (!target) return;
    const text = target.tagName === 'TEXTAREA' || target.tagName === 'INPUT' ? target.value : target.textContent.trim();
    let ok = false;
    try {
      await navigator.clipboard.writeText(text);
      ok = true;
    } catch {
      if (typeof target.select === 'function') {
        target.focus();
        target.select();
      }
    }
    const label = button.querySelector('[data-copy-label]');
    if (label) {
      label.dataset.original ??= label.textContent;
      label.textContent = ok ? 'Copied' : 'Selected: press Ctrl+C';
      clearTimeout(Number(label.dataset.timer));
      label.dataset.timer = String(setTimeout(() => {
        label.textContent = label.dataset.original;
      }, 2200));
    }
    announce(ok ? 'Copied to the clipboard.' : 'Text selected. Press Control C or Command C to copy.');
  });
}

// ---------- Start ----------

function init() {
  liveRegion = document.createElement('div');
  liveRegion.className = 'sr-only';
  liveRegion.setAttribute('role', 'status');
  document.body.append(liveRegion);

  initTheme();
  initNav();
  initDownloads();
  initDownloadTips();
  initCopy();
  initOdometers();
  initReveal();
  initAsk();
  initHeroVideo();
  initCompare();
  initVault();
}

window.Copperwick = { release, detectOs, currentTheme, announce, onVisible };
init();
