// Input validation for customer-supplied values and Stripe ids.

export const MAX_EMAIL_LENGTH = 254;
export const MAX_NAME_LENGTH = 100;

/** Stripe PaymentIntent ids (`pi_…`) and client secrets (`pi_…_secret_…`); stripe-mock ids match too. */
export const PAYMENT_INTENT_ID_RE = /^pi_[A-Za-z0-9_]{6,100}$/;
export const CLIENT_SECRET_RE = /^pi_[A-Za-z0-9_]{6,100}_secret_[A-Za-z0-9]{6,100}$/;

const LOCAL_PART_RE = /^[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+)*$/;
const DOMAIN_LABEL_RE = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/;
const TLD_RE = /^(?:[A-Za-z]{2,63}|xn--[A-Za-z0-9-]{1,59})$/;

/**
 * A pragmatic address check (dot-atom local part, LDH domain with a real-looking TLD). Returns the
 * trimmed address, or null. Internationalised (non-ASCII) addresses are not accepted.
 */
export function normalizeEmail(input: unknown): string | null {
  if (typeof input !== "string" || input.length > MAX_EMAIL_LENGTH + 64) return null;
  const email = input.trim();
  if (email.length < 6 || email.length > MAX_EMAIL_LENGTH) return null;
  const at = email.lastIndexOf("@");
  if (at < 1) return null;
  const local = email.slice(0, at);
  const domain = email.slice(at + 1);
  if (local.length > 64 || !LOCAL_PART_RE.test(local)) return null;
  const labels = domain.split(".");
  if (labels.length < 2 || !labels.every((l) => DOMAIN_LABEL_RE.test(l))) return null;
  if (!TLD_RE.test(labels[labels.length - 1]!)) return null;
  return email;
}

// Control characters, lone surrogates, and bidi controls that could disguise "Licensed to …" text.
const CONTROL_RE = /[\p{Cc}\u2028\u2029]/u;
const BIDI_RE = /[\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069]/u;
const LONE_SURROGATE_RE = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/;

export type NameResult = { ok: true; name: string | null } | { ok: false };

/**
 * Optional purchaser name: absent/blank → null; otherwise NFC-normalised, whitespace collapsed,
 * at most 100 characters, no control/bidi characters.
 */
export function normalizeName(input: unknown): NameResult {
  if (input === undefined || input === null) return { ok: true, name: null };
  if (typeof input !== "string" || input.length > MAX_NAME_LENGTH * 4) return { ok: false };
  if (LONE_SURROGATE_RE.test(input)) return { ok: false };
  const name = input.normalize("NFC").replace(/[\t\n\r ]+/g, " ").replace(/\s+/gu, " ").trim();
  if (!name) return { ok: true, name: null };
  if (CONTROL_RE.test(name) || BIDI_RE.test(name)) return { ok: false };
  if ([...name].length > MAX_NAME_LENGTH) return { ok: false };
  return { ok: true, name };
}
