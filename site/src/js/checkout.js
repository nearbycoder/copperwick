// Checkout, license pickup and license recovery against the Copperwick license service.
// Stripe.js is loaded on the buy page only, and only once the service reports test or live mode.

const doc = document.documentElement;
const CW = window.Copperwick ?? {};
const SERVICE = (doc.dataset.service || '').replace(/\/+$/, '');
const BASE = doc.dataset.base || '/';
const announce = CW.announce ?? (() => {});
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// ---------- Service API ----------

async function api(path, { method = 'GET', body, timeout = 12000 } = {}) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeout);
  try {
    const response = await fetch(SERVICE + path, {
      method,
      headers: body ? { 'Content-Type': 'application/json' } : { Accept: 'application/json' },
      body: body ? JSON.stringify(body) : undefined,
      signal: controller.signal,
      credentials: 'omit',
      cache: 'no-store',
    });
    let data = null;
    try {
      data = await response.json();
    } catch {
      data = null;
    }
    return { ok: response.ok, status: response.status, data };
  } finally {
    clearTimeout(timer);
  }
}

let configPromise;
function getConfig() {
  configPromise ??= api('/api/config', { timeout: 8000 }).then((result) => {
    const cfg = result.data;
    if (!result.ok || !cfg || !['mock', 'test', 'live'].includes(cfg.mode)) throw new Error('service unavailable');
    return cfg;
  });
  return configPromise;
}

// ---------- UI helpers ----------

function setState(root, state) {
  root.dataset.state = state;
  for (const panel of root.querySelectorAll('[data-state-panel]')) {
    panel.hidden = panel.dataset.statePanel !== state;
  }
}

function money(cents, currency = 'usd') {
  try {
    return new Intl.NumberFormat('en-US', { style: 'currency', currency: currency.toUpperCase() }).format(cents / 100);
  } catch {
    return `$${(cents / 100).toFixed(2)}`;
  }
}

function showTestBanner(root, cfg) {
  const banner = root.querySelector('[data-test-banner]');
  if (!banner || (cfg.mode !== 'test' && cfg.mode !== 'mock')) return;
  const text = banner.querySelector('[data-test-text]');
  text.innerHTML = `${cfg.mode === 'mock' ? 'Test mode (mock payments)' : 'Test mode'} — no real charges. Use card <span class="nowrap">4242 4242 4242 4242</span>`;
  banner.hidden = false;
}

const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

function clearErrors(form) {
  for (const el of form.querySelectorAll('[data-error-for]')) {
    el.hidden = true;
    el.textContent = '';
  }
  for (const el of form.querySelectorAll('[aria-invalid]')) el.removeAttribute('aria-invalid');
  const formError = form.querySelector('[data-form-error]');
  if (formError) {
    formError.hidden = true;
    formError.textContent = '';
  }
}

function fieldError(form, name, message) {
  const input = form.elements[name];
  const el = form.querySelector(`[data-error-for="${name}"]`);
  input?.setAttribute('aria-invalid', 'true');
  if (el) {
    el.textContent = message;
    el.hidden = false;
  }
  input?.focus();
}

function formError(container, message) {
  if (!container) return;
  container.textContent = message;
  container.hidden = false;
}

function busy(button, on, text) {
  if (on) {
    button.dataset.idle ??= button.innerHTML;
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    button.innerHTML = `<span class="spinner" aria-hidden="true"></span>${text}`;
  } else {
    if (button.dataset.idle !== undefined) button.innerHTML = button.dataset.idle;
    button.disabled = false;
    button.removeAttribute('aria-busy');
  }
}

function successUrl(params) {
  const url = new URL(`${BASE}buy/success/`, location.origin);
  if (params) for (const [key, value] of Object.entries(params)) url.searchParams.set(key, value);
  return url.href;
}

// ---------- Stripe ----------

let stripeLoading;
function loadStripe(publishableKey) {
  stripeLoading ??= new Promise((resolve, reject) => {
    const ready = () => (window.Stripe ? resolve(window.Stripe(publishableKey)) : reject(new Error('Stripe.js did not load')));
    if (window.Stripe) {
      ready();
      return;
    }
    const script = document.createElement('script');
    script.src = 'https://js.stripe.com/v3/';
    script.async = true;
    script.onload = ready;
    script.onerror = () => reject(new Error('Stripe.js could not be loaded'));
    document.head.append(script);
  });
  return stripeLoading;
}

function token(name) {
  return getComputedStyle(doc).getPropertyValue(name).trim();
}

function hexToRgba(hex, alpha) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex);
  if (!m) return `rgba(47, 92, 140, ${alpha})`;
  const n = parseInt(m[1], 16);
  return `rgba(${n >> 16}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
}

/** Stripe Appearance API settings mirroring the site's tokens (re-read on theme change). */
function stripeAppearance() {
  const dark = (CW.currentTheme?.() ?? 'light') === 'dark';
  const focus = token('--focus');
  return {
    theme: dark ? 'night' : 'stripe',
    labels: 'above',
    variables: {
      colorPrimary: token('--btn-bg'),
      colorBackground: token('--bg-raised'),
      colorText: token('--text'),
      colorTextSecondary: token('--text-2'),
      colorTextPlaceholder: token('--text-3'),
      colorDanger: token('--danger'),
      colorSuccess: token('--success'),
      fontFamily: 'Inter, "Inter Fallback", system-ui, -apple-system, "Segoe UI", Roboto, Arial, sans-serif',
      fontSizeBase: '16px',
      fontWeightNormal: '420',
      spacingUnit: '4px',
      borderRadius: '10px',
      focusBoxShadow: `0 0 0 3px ${hexToRgba(focus, 0.35)}`,
      focusOutline: 'none',
    },
    rules: {
      '.Input': {
        border: `1px solid ${token('--line-strong')}`,
        boxShadow: 'none',
        padding: '12px 14px',
      },
      '.Input:focus': {
        borderColor: focus,
        boxShadow: `0 0 0 3px ${hexToRgba(focus, 0.35)}`,
      },
      '.Label': {
        color: token('--text'),
        fontWeight: '600',
      },
      '.Tab': {
        border: `1px solid ${token('--line-strong')}`,
        boxShadow: 'none',
      },
      '.Tab--selected': {
        borderColor: token('--copper'),
        boxShadow: `0 0 0 1px ${token('--copper')}`,
      },
    },
  };
}

function stripeFonts() {
  const preload = document.querySelector('link[rel="preload"][href*="fonts/inter"]');
  if (!preload) return [];
  const src = `url(${new URL(preload.getAttribute('href'), location.href).href})`;
  return ['400', '500', '600'].map((weight) => ({ family: 'Inter', src, weight, display: 'swap' }));
}

// ---------- Buy page ----------

async function initBuy(root) {
  if (!SERVICE) {
    setState(root, 'closed');
    return;
  }
  let cfg;
  try {
    cfg = await getConfig();
  } catch {
    setState(root, 'closed');
    return;
  }
  if (cfg.mode !== 'mock' && !cfg.publishableKey) {
    setState(root, 'closed');
    return;
  }
  showTestBanner(root, cfg);
  if (cfg.mode !== 'mock') loadStripe(cfg.publishableKey).catch(() => {});

  const details = root.querySelector('[data-details-form]');
  const payment = root.querySelector('[data-payment-form]');
  const payButton = payment.querySelector('[data-pay]');
  const paymentError = payment.querySelector('[data-payment-error]');
  const mount = payment.querySelector('[data-payment-element]');
  const mockCard = payment.querySelector('[data-mock-card]');
  let session = null;
  let stripe = null;
  let elements = null;
  let paymentElement = null;

  if (cfg.launchPriceCents) payButton.textContent = `Pay ${money(cfg.launchPriceCents, cfg.currency)}`;
  setState(root, 'details');

  const showPaymentError = (message) => formError(paymentError, message);

  const resetPayment = () => {
    paymentElement?.destroy();
    paymentElement = null;
    elements = null;
    paymentError.hidden = true;
    mount.innerHTML = '<p class="loading-line"><span class="spinner" aria-hidden="true"></span>Loading secure payment form…</p>';
  };

  async function setupStripe() {
    mockCard.hidden = true;
    mount.hidden = false;
    payButton.disabled = true;
    try {
      stripe = await loadStripe(cfg.publishableKey);
    } catch {
      showPaymentError('The secure payment form couldn’t load. Check your connection, or allow js.stripe.com in any content blocker, then reload the page.');
      return;
    }
    try {
      elements = stripe.elements({
        clientSecret: session.clientSecret,
        appearance: stripeAppearance(),
        fonts: stripeFonts(),
        loader: 'auto',
      });
      const billingDetails = { email: session.email };
      if (session.name) billingDetails.name = session.name;
      paymentElement = elements.create('payment', { layout: { type: 'tabs' }, defaultValues: { billingDetails } });
      mount.innerHTML = '';
      paymentElement.mount(mount);
    } catch (error) {
      console.error(error);
      showPaymentError('The payment form couldn’t start. Please reload the page and try again.');
      return;
    }
    const slow = setTimeout(() => {
      showPaymentError('The payment form is taking longer than usual to load. Check your connection, or reload the page to try again.');
    }, 20000);
    paymentElement.on('ready', () => {
      clearTimeout(slow);
      paymentError.hidden = true;
      payButton.disabled = false;
    });
    paymentElement.on('loaderror', (event) => {
      clearTimeout(slow);
      showPaymentError(event?.error?.message ?? 'The payment form couldn’t load. Please reload the page and try again.');
    });
  }

  function setupMock() {
    mount.hidden = true;
    mockCard.hidden = false;
    payButton.disabled = false;
  }

  details.addEventListener('submit', async (event) => {
    event.preventDefault();
    clearErrors(details);
    const email = details.elements.email.value.trim();
    const name = details.elements.name.value.trim();
    if (!EMAIL_RE.test(email)) {
      fieldError(details, 'email', 'Enter an email address, like name@example.com.');
      return;
    }
    const button = details.querySelector('[data-continue]');
    busy(button, true, 'Starting checkout…');
    try {
      const result = await api('/api/checkout', { method: 'POST', body: name ? { email, name } : { email } });
      if (!result.ok || !result.data?.clientSecret) {
        const message = result.data?.message ?? 'We couldn’t start checkout. Please try again.';
        const code = result.data?.error ?? '';
        if (result.status === 400 && /email/i.test(`${code} ${message}`)) fieldError(details, 'email', message);
        else if (result.status === 400 && code === 'invalid_name') fieldError(details, 'name', message);
        else formError(details.querySelector('[data-form-error]'), message);
        return;
      }
      session = { ...result.data, email, name };
      resetPayment();
      payment.querySelector('[data-paying-email]').textContent = email;
      const amount = session.amountCents ? money(session.amountCents, session.currency ?? cfg.currency) : null;
      payButton.textContent = amount ? `Pay ${amount}${cfg.mode === 'mock' ? ' (mock)' : ''}` : payButton.textContent;
      payButton.dataset.idle = payButton.innerHTML;
    } catch {
      formError(details.querySelector('[data-form-error]'), 'We couldn’t reach the checkout service. Check your connection and try again.');
      return;
    } finally {
      busy(button, false);
    }
    setState(root, 'payment');
    announce('Step 2 of 2: payment.');
    payment.querySelector('.panel-title')?.setAttribute('tabindex', '-1');
    payment.querySelector('.panel-title')?.focus();
    if (cfg.mode === 'mock') setupMock();
    else await setupStripe();
  });

  root.querySelector('[data-change-details]')?.addEventListener('click', () => {
    resetPayment();
    setState(root, 'details');
    details.elements.email.focus();
  });

  payment.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (!session) return;
    paymentError.hidden = true;
    busy(payButton, true, 'Paying…');

    if (cfg.mode === 'mock') {
      try {
        const result = await api('/api/mock/complete', { method: 'POST', body: { paymentIntentId: session.paymentIntentId } });
        if (!result.ok) throw new Error(result.data?.message ?? `status ${result.status}`);
        location.assign(successUrl({
          payment_intent: session.paymentIntentId,
          payment_intent_client_secret: session.clientSecret,
          redirect_status: 'succeeded',
        }));
      } catch (error) {
        showPaymentError(`The mock payment didn’t complete (${error.message}).`);
        busy(payButton, false);
      }
      return;
    }

    if (!stripe || !elements) {
      busy(payButton, false);
      return;
    }
    const { error } = await stripe.confirmPayment({ elements, confirmParams: { return_url: successUrl() } });
    // Only reached when confirmation fails right away; otherwise Stripe redirects to the success page.
    showPaymentError(error && (error.type === 'card_error' || error.type === 'validation_error')
      ? error.message
      : 'Something went wrong with the payment. You haven’t been charged. Please try again.');
    busy(payButton, false);
  });

  document.addEventListener('cw:themechange', () => elements?.update({ appearance: stripeAppearance() }));
}

// ---------- Success page ----------

function initSuccess(root) {
  const title = document.querySelector('[data-success-title]');
  const lede = document.querySelector('[data-success-lede]');
  const setHead = (h, p) => {
    if (title) title.textContent = h;
    if (lede) lede.textContent = p;
  };
  if (!SERVICE) {
    setState(root, 'closed');
    return;
  }
  const params = new URLSearchParams(location.search);
  const paymentIntent = params.get('payment_intent');
  const clientSecret = params.get('payment_intent_client_secret');
  const redirectStatus = params.get('redirect_status');

  getConfig().then((cfg) => showTestBanner(root, cfg)).catch(() => {});

  if (!paymentIntent || !clientSecret) {
    setHead('No purchase found', 'This page shows your license key right after checkout.');
    setState(root, 'notfound');
    return;
  }
  if (['failed', 'requires_payment_method', 'canceled'].includes(redirectStatus)) {
    setHead('Payment not completed', 'Nothing was charged. You can try again whenever you like.');
    setState(root, 'failed');
    return;
  }

  const showLicense = (data) => {
    const key = String(data.key ?? '');
    root.querySelector('[data-license-key]').value = key;
    for (const el of root.querySelectorAll('[data-license-email]')) el.textContent = data.email ?? '';
    const id = root.querySelector('[data-license-id]');
    if (id) id.textContent = data.licenseId ?? '';
    const link = root.querySelector('[data-activation-link]');
    const activation = typeof data.activationLink === 'string' && /^copperwick:/i.test(data.activationLink)
      ? data.activationLink
      : `copperwick://activate?key=${encodeURIComponent(key)}`;
    link.setAttribute('href', activation);
    setHead('You’re all set', 'Copperwick is yours. Here’s your license key.');
    setState(root, 'ready');
    root.querySelector('[data-state-panel="ready"] .stamp')?.classList.add('is-in');
    announce('Your license key is ready.');
  };

  let polling = false;
  let background = null;
  const query = new URLSearchParams({ payment_intent: paymentIntent, payment_intent_client_secret: clientSecret });

  // After the first minute, keep checking quietly every 10 s for a few more minutes (some payment
  // methods take longer to clear); the "slow" state already says the key will arrive by email.
  function keepChecking() {
    const until = Date.now() + 4 * 60000;
    clearInterval(background);
    background = setInterval(async () => {
      if (Date.now() > until || root.dataset.state !== 'slow') {
        clearInterval(background);
        return;
      }
      try {
        const result = await api(`/api/license?${query}`, { timeout: 8000 });
        if (result.ok && result.data?.status === 'ready') {
          clearInterval(background);
          showLicense(result.data);
        }
      } catch {
        // Ignore: the visitor can press "Check again".
      }
    }, 10000);
  }

  async function poll() {
    if (polling) return;
    polling = true;
    clearInterval(background);
    setState(root, 'checking');
    const checking = root.querySelector('[data-checking-text]');
    if (checking) checking.textContent = 'Confirming your payment…';
    const started = Date.now();
    let failures = 0;
    try {
      while (Date.now() - started < 60000) {
        let result;
        try {
          result = await api(`/api/license?${query}`, { timeout: 10000 });
        } catch {
          failures += 1;
          if (failures >= 3) {
            setState(root, 'error');
            return;
          }
          await sleep(2000);
          continue;
        }
        const status = result.data?.status;
        if (result.ok && status === 'ready') {
          showLicense(result.data);
          return;
        }
        if (result.status === 402 || status === 'failed') {
          const failedText = root.querySelector('[data-failed-text]');
          if (failedText && result.data?.message) failedText.textContent = result.data.message;
          setHead('Payment not completed', 'Nothing was charged. You can try again whenever you like.');
          setState(root, 'failed');
          return;
        }
        if (result.status === 404) {
          setHead('No purchase found', 'We couldn’t match this link to a purchase.');
          setState(root, 'notfound');
          return;
        }
        if (!(result.ok && status === 'processing')) {
          failures += 1;
          if (failures >= 3) {
            setState(root, 'error');
            return;
          }
        }
        if (checking && Date.now() - started > 10000) checking.textContent = 'Still confirming with your bank. This can take up to a minute…';
        await sleep(2000);
      }
      setHead('Almost there', 'Your payment is still being confirmed.');
      setState(root, 'slow');
      keepChecking();
    } finally {
      polling = false;
    }
  }

  for (const button of root.querySelectorAll('[data-check-again]')) button.addEventListener('click', poll);
  poll();
}

// ---------- Recover page ----------

function initRecover(root) {
  if (!SERVICE) {
    setState(root, 'closed');
    return;
  }
  const form = root.querySelector('[data-recover-form]');
  setState(root, 'form');
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    clearErrors(form);
    const email = form.elements.email.value.trim();
    if (!EMAIL_RE.test(email)) {
      fieldError(form, 'email', 'Enter the email address you bought with, like name@example.com.');
      return;
    }
    const button = form.querySelector('[type="submit"]');
    busy(button, true, 'Sending…');
    try {
      const result = await api('/api/recover', { method: 'POST', body: { email } });
      if (result.ok) {
        setState(root, 'sent');
        announce('If that address bought Copperwick, we’ve emailed the key.');
      } else if (result.status === 400) {
        fieldError(form, 'email', result.data?.message ?? 'That email address doesn’t look right.');
      } else if (result.status === 429) {
        formError(form.querySelector('[data-form-error]'), 'That’s a lot of requests. Please wait a few minutes and try again.');
      } else {
        formError(form.querySelector('[data-form-error]'), 'We couldn’t reach the license service. Please try again in a few minutes.');
      }
    } catch {
      formError(form.querySelector('[data-form-error]'), 'We couldn’t reach the license service. Please try again in a few minutes.');
    } finally {
      busy(button, false);
    }
  });
  root.querySelector('[data-recover-again]')?.addEventListener('click', () => {
    setState(root, 'form');
    form.elements.email.focus();
    form.elements.email.select();
  });
}

const buyRoot = document.querySelector('[data-checkout]');
if (buyRoot) initBuy(buyRoot);
const successRoot = document.querySelector('[data-success]');
if (successRoot) initSuccess(successRoot);
const recoverRoot = document.querySelector('[data-recover]');
if (recoverRoot) initRecover(recoverRoot);
