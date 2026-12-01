// A tiny Stripe REST client over `fetch` + form encoding: no SDK, so it runs on any fetch-based
// host and against stripe-mock. Only the two calls the service needs are implemented.

export interface StripePaymentIntent {
  id: string;
  object: string;
  amount: number;
  currency: string;
  status: string;
  client_secret: string | null;
  created: number;
  livemode: boolean;
  metadata: Record<string, string> | null;
  receipt_email: string | null;
  last_payment_error?: { message?: string | null; code?: string | null } | null;
}

export class StripeApiError extends Error {
  readonly status: number;
  readonly type: string | undefined;
  readonly code: string | undefined;
  readonly param: string | undefined;
  constructor(status: number, body: { type?: string; code?: string; param?: string; message?: string } | undefined) {
    // Stripe error messages describe the request, never the secret key; still keep them out of responses.
    super(`Stripe API error ${status}${body?.type ? ` (${body.type}${body.code ? `/${body.code}` : ""})` : ""}`);
    this.name = "StripeApiError";
    this.status = status;
    this.type = body?.type;
    this.code = body?.code;
    this.param = body?.param;
  }
}

export interface StripeClientOptions {
  secretKey: string;
  /** `https://api.stripe.com`, or `http://localhost:4611` for stripe-mock. */
  apiBase: string;
  /** Optional `Stripe-Version` pin. Unset = the account's default API version. */
  apiVersion?: string | undefined;
  fetch: typeof fetch;
  timeoutMs?: number;
  maxRetries?: number;
}

type Params = { [key: string]: string | number | boolean | null | undefined | Params };

/** Stripe-style form encoding: nested objects become `a[b]=c`. null/undefined are skipped. */
export function formEncode(params: Params, prefix = ""): string {
  const parts: string[] = [];
  for (const [rawKey, value] of Object.entries(params)) {
    if (value === undefined || value === null) continue;
    const key = prefix ? `${prefix}[${rawKey}]` : rawKey;
    if (typeof value === "object") {
      const nested = formEncode(value, key);
      if (nested) parts.push(nested);
    } else {
      const encodedKey = encodeURIComponent(key).replace(/%5B/g, "[").replace(/%5D/g, "]");
      parts.push(`${encodedKey}=${encodeURIComponent(String(value))}`);
    }
  }
  return parts.join("&");
}

const RETRYABLE_STATUS = new Set([409, 429, 500, 502, 503, 504]);

export class StripeClient {
  private readonly opts: Required<Omit<StripeClientOptions, "apiVersion">> & { apiVersion?: string | undefined };

  constructor(opts: StripeClientOptions) {
    this.opts = { timeoutMs: 15_000, maxRetries: 2, ...opts, apiBase: opts.apiBase.replace(/\/+$/, "") };
  }

  createPaymentIntent(params: Params, idempotencyKey: string): Promise<StripePaymentIntent> {
    return this.request<StripePaymentIntent>("POST", "/v1/payment_intents", params, idempotencyKey);
  }

  /** null when Stripe says the PaymentIntent doesn't exist (404 resource_missing). */
  async retrievePaymentIntent(id: string): Promise<StripePaymentIntent | null> {
    try {
      return await this.request<StripePaymentIntent>("GET", `/v1/payment_intents/${encodeURIComponent(id)}`);
    } catch (err) {
      if (err instanceof StripeApiError && err.status === 404) return null;
      throw err;
    }
  }

  private async request<T>(method: "GET" | "POST", path: string, params?: Params, idempotencyKey?: string): Promise<T> {
    const headers: Record<string, string> = {
      Authorization: `Bearer ${this.opts.secretKey}`,
      Accept: "application/json",
      "User-Agent": "copperwick-license-service/1.0",
    };
    if (this.opts.apiVersion) headers["Stripe-Version"] = this.opts.apiVersion;
    let body: string | null = null;
    if (method === "POST") {
      headers["Content-Type"] = "application/x-www-form-urlencoded";
      // Retries below reuse this key, so a retried create can never make a second PaymentIntent.
      if (idempotencyKey) headers["Idempotency-Key"] = idempotencyKey;
      body = formEncode(params ?? {});
    }

    let lastError: unknown;
    for (let attempt = 0; attempt <= this.opts.maxRetries; attempt++) {
      if (attempt > 0) await new Promise((r) => setTimeout(r, 250 * 2 ** (attempt - 1) + Math.random() * 100));
      let res: Response;
      try {
        res = await this.opts.fetch(`${this.opts.apiBase}${path}`, {
          method,
          headers,
          body,
          signal: AbortSignal.timeout(this.opts.timeoutMs),
        });
      } catch (err) {
        // Network error or timeout: retry. Keep only the error's name: some runtimes put header
        // values (the API key) into fetch error messages.
        lastError = new Error(`could not reach Stripe (${err instanceof Error ? err.name : "network error"})`);
        continue;
      }
      const text = await res.text();
      let json: unknown;
      try {
        json = text ? JSON.parse(text) : undefined;
      } catch {
        json = undefined;
      }
      if (res.ok && json && typeof json === "object") return json as T;
      const errBody = (json as { error?: { type?: string; code?: string; param?: string; message?: string } } | undefined)?.error;
      lastError = new StripeApiError(res.status, errBody);
      const shouldRetry = res.headers.get("stripe-should-retry");
      if (shouldRetry === "false" || (shouldRetry !== "true" && !RETRYABLE_STATUS.has(res.status))) break;
    }
    throw lastError instanceof Error ? lastError : new Error("Stripe request failed");
  }
}
