// Outgoing email, selected by EMAIL_PROVIDER: console (default), resend, postmark, webhook.
// All HTTP providers use plain fetch, so they run on any host.

import type { MailConfig, Mode } from "./config.ts";
import type { Logger } from "./log.ts";

export interface OutgoingEmail {
  to: string;
  subject: string;
  text: string;
  html: string;
  kind: "purchase" | "recovery";
  /** Stable per logical email, so provider-side retries don't double-send (where supported). */
  idempotencyKey: string;
}

export interface Mailer {
  readonly provider: string;
  send(email: OutgoingEmail): Promise<void>;
}

export class EmailSendError extends Error {
  constructor(provider: string, detail: string) {
    super(`email via ${provider} failed: ${detail}`);
    this.name = "EmailSendError";
  }
}

const TIMEOUT_MS = 15_000;

async function postJson(fetchFn: typeof fetch, provider: string, url: string, headers: Record<string, string>, body: unknown): Promise<void> {
  let res: Response;
  try {
    res = await fetchFn(url, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "application/json", ...headers },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch (err) {
    throw new EmailSendError(provider, err instanceof Error ? err.name : "network error");
  }
  // Response bodies can echo the message; only the status is kept.
  await res.body?.cancel().catch(() => {});
  if (!res.ok) throw new EmailSendError(provider, `HTTP ${res.status}`);
}

/**
 * Doesn't send. In mock mode (local development only) it prints the whole email; in test and live
 * mode, whose logs are kept, it logs only that an email was skipped, never the key or the address.
 */
export class ConsoleMailer implements Mailer {
  readonly provider = "console";
  private readonly mode: Mode;
  private readonly print: (text: string) => void;
  private readonly log: Logger;
  constructor(mode: Mode, log: Logger, print: (text: string) => void = console.log) {
    this.mode = mode;
    this.log = log;
    this.print = print;
  }
  async send(email: OutgoingEmail): Promise<void> {
    if (this.mode !== "mock") {
      this.log(this.mode === "live" ? "warn" : "info", "email.not_sent", { kind: email.kind, hint: "EMAIL_PROVIDER=console sends nothing; set a real provider" });
      return;
    }
    this.print(
      [
        "──────── email (EMAIL_PROVIDER=console, not sent) ────────",
        `To: ${email.to}`,
        `Subject: ${email.subject}`,
        "",
        email.text.trimEnd(),
        "──────────────────────────────────────────────────────────",
      ].join("\n"),
    );
  }
}

export class ResendMailer implements Mailer {
  readonly provider = "resend";
  private readonly cfg: Extract<MailConfig, { provider: "resend" }>;
  private readonly fetchFn: typeof fetch;
  constructor(cfg: Extract<MailConfig, { provider: "resend" }>, fetchFn: typeof fetch) {
    this.cfg = cfg;
    this.fetchFn = fetchFn;
  }
  send(email: OutgoingEmail): Promise<void> {
    // https://resend.com/docs/api-reference/emails/send-email
    return postJson(
      this.fetchFn,
      this.provider,
      "https://api.resend.com/emails",
      { Authorization: `Bearer ${this.cfg.apiKey}`, "Idempotency-Key": email.idempotencyKey },
      {
        from: this.cfg.from,
        to: [email.to],
        subject: email.subject,
        text: email.text,
        html: email.html,
        ...(this.cfg.replyTo ? { reply_to: this.cfg.replyTo } : {}),
        tags: [{ name: "kind", value: email.kind }],
      },
    );
  }
}

export class PostmarkMailer implements Mailer {
  readonly provider = "postmark";
  private readonly cfg: Extract<MailConfig, { provider: "postmark" }>;
  private readonly fetchFn: typeof fetch;
  constructor(cfg: Extract<MailConfig, { provider: "postmark" }>, fetchFn: typeof fetch) {
    this.cfg = cfg;
    this.fetchFn = fetchFn;
  }
  send(email: OutgoingEmail): Promise<void> {
    // https://postmarkapp.com/developer/api/email-api — link tracking off: it would rewrite copperwick:// links.
    return postJson(
      this.fetchFn,
      this.provider,
      "https://api.postmarkapp.com/email",
      { "X-Postmark-Server-Token": this.cfg.token },
      {
        From: this.cfg.from,
        To: email.to,
        Subject: email.subject,
        TextBody: email.text,
        HtmlBody: email.html,
        ...(this.cfg.replyTo ? { ReplyTo: this.cfg.replyTo } : {}),
        MessageStream: "outbound",
        Tag: email.kind,
        TrackOpens: false,
        TrackLinks: "None",
      },
    );
  }
}

/** POSTs the message as JSON to EMAIL_WEBHOOK_URL (Zapier, n8n, a Lambda in front of SES, …). */
export class WebhookMailer implements Mailer {
  readonly provider = "webhook";
  private readonly cfg: Extract<MailConfig, { provider: "webhook" }>;
  private readonly fetchFn: typeof fetch;
  constructor(cfg: Extract<MailConfig, { provider: "webhook" }>, fetchFn: typeof fetch) {
    this.cfg = cfg;
    this.fetchFn = fetchFn;
  }
  send(email: OutgoingEmail): Promise<void> {
    const headers: Record<string, string> = { "Idempotency-Key": email.idempotencyKey };
    if (this.cfg.secret) headers.Authorization = `Bearer ${this.cfg.secret}`;
    return postJson(this.fetchFn, this.provider, this.cfg.url, headers, {
      kind: email.kind,
      from: this.cfg.from,
      replyTo: this.cfg.replyTo ?? null,
      to: email.to,
      subject: email.subject,
      text: email.text,
      html: email.html,
      idempotencyKey: email.idempotencyKey,
    });
  }
}

export function createMailer(cfg: MailConfig, opts: { mode: Mode; fetch: typeof fetch; log: Logger }): Mailer {
  switch (cfg.provider) {
    case "resend":
      return new ResendMailer(cfg, opts.fetch);
    case "postmark":
      return new PostmarkMailer(cfg, opts.fetch);
    case "webhook":
      return new WebhookMailer(cfg, opts.fetch);
    case "console":
      return new ConsoleMailer(opts.mode, opts.log);
  }
}
