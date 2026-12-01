// A small stateful fake of the two Stripe endpoints the service calls, for test/live-mode unit
// tests (stripe-mock is stateless, so it can't model a PaymentIntent changing status).

import { randomBytes } from "node:crypto";

export interface FakePaymentIntent {
  id: string;
  object: "payment_intent";
  amount: number;
  currency: string;
  status: string;
  client_secret: string;
  created: number;
  livemode: boolean;
  metadata: Record<string, string>;
  receipt_email: string | null;
  description: string | null;
  automatic_payment_methods: { enabled: boolean } | null;
  last_payment_error: { message: string; code: string } | null;
}

export interface RecordedRequest {
  method: string;
  url: string;
  headers: Record<string, string>;
  form: Record<string, string>;
}

const token = (n: number) =>
  randomBytes(n * 2)
    .toString("base64")
    .replace(/[^A-Za-z0-9]/g, "")
    .slice(0, n);

export class FakeStripe {
  readonly intents = new Map<string, FakePaymentIntent>();
  readonly requests: RecordedRequest[] = [];
  /** Responses to serve before normal handling (status codes), e.g. [500] to fail once. */
  readonly failures: number[] = [];
  /** Make the next create fail with a 400 on this param. */
  rejectParam: string | null = null;
  down = false;
  now = Math.floor(Date.UTC(2026, 10, 30, 12) / 1000);

  readonly fetch: typeof fetch = async (input, init) => {
    const url = new URL(String(input instanceof Request ? input.url : input));
    const method = init?.method ?? "GET";
    const headers: Record<string, string> = {};
    new Headers(init?.headers).forEach((v, k) => {
      headers[k] = v;
    });
    const form: Record<string, string> = {};
    if (typeof init?.body === "string") for (const [k, v] of new URLSearchParams(init.body)) form[k] = v;
    this.requests.push({ method, url: url.href, headers, form });

    if (this.down) throw new TypeError("fetch failed");
    const fail = this.failures.shift();
    if (fail) return this.error(fail, "api_error", "Simulated failure");
    const key = headers.authorization?.replace(/^Bearer /, "") ?? "";
    if (!/^(sk|rk)_(test|live)_/.test(key)) return this.error(401, "invalid_request_error", "Invalid API Key provided");

    if (method === "POST" && url.pathname === "/v1/payment_intents") {
      if (this.rejectParam) {
        const param = this.rejectParam;
        this.rejectParam = null;
        return this.error(400, "invalid_request_error", `Invalid ${param}`, param);
      }
      const idem = headers["idempotency-key"];
      const replay = idem ? [...this.intents.values()].find((pi) => (pi as unknown as { _idem?: string })._idem === idem) : undefined;
      if (replay) return this.ok(replay);
      const id = `pi_${token(24)}`;
      const metadata: Record<string, string> = {};
      for (const [k, v] of Object.entries(form)) {
        const m = /^metadata\[(.+)\]$/.exec(k);
        if (m) metadata[m[1]!] = v;
      }
      const pi: FakePaymentIntent & { _idem?: string } = {
        id,
        object: "payment_intent",
        amount: Number(form.amount),
        currency: form.currency ?? "",
        status: "requires_payment_method",
        client_secret: `${id}_secret_${token(25)}`,
        created: this.now,
        livemode: key.includes("_live_"),
        metadata,
        receipt_email: form.receipt_email ?? null,
        description: form.description ?? null,
        automatic_payment_methods: form["automatic_payment_methods[enabled]"] ? { enabled: form["automatic_payment_methods[enabled]"] === "true" } : null,
        last_payment_error: null,
      };
      if (idem) pi._idem = idem;
      this.intents.set(id, pi);
      return this.ok(pi);
    }
    const m = /^\/v1\/payment_intents\/([^/]+)$/.exec(url.pathname);
    if (method === "GET" && m) {
      const pi = this.intents.get(decodeURIComponent(m[1]!));
      if (!pi) return this.error(404, "invalid_request_error", "No such payment_intent", "intent", "resource_missing");
      return this.ok(pi);
    }
    return this.error(404, "invalid_request_error", "Unrecognized request URL");
  };

  private ok(pi: FakePaymentIntent): Response {
    const { _idem, ...rest } = pi as FakePaymentIntent & { _idem?: string };
    void _idem;
    return new Response(JSON.stringify(rest), { status: 200, headers: { "Content-Type": "application/json" } });
  }

  private error(status: number, type: string, message: string, param?: string, code?: string): Response {
    return new Response(JSON.stringify({ error: { type, message, ...(param ? { param } : {}), ...(code ? { code } : {}) } }), {
      status,
      headers: { "Content-Type": "application/json" },
    });
  }

  /** Add a PaymentIntent directly (e.g. one made outside the service). */
  add(pi: Partial<FakePaymentIntent> & { id: string }): FakePaymentIntent {
    const full: FakePaymentIntent = {
      object: "payment_intent",
      amount: 3900,
      currency: "usd",
      status: "requires_payment_method",
      client_secret: `${pi.id}_secret_${token(25)}`,
      created: this.now,
      livemode: false,
      metadata: {},
      receipt_email: null,
      description: null,
      automatic_payment_methods: { enabled: true },
      last_payment_error: null,
      ...pi,
    };
    this.intents.set(full.id, full);
    return full;
  }

  set(id: string, patch: Partial<FakePaymentIntent>): void {
    const pi = this.intents.get(id);
    if (!pi) throw new Error(`no fake PaymentIntent ${id}`);
    Object.assign(pi, patch);
  }
}
