import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { MailConfig } from "../../src/config.ts";
import { purchaseEmail, recoveryEmail } from "../../src/emails.ts";
import { ConsoleMailer, createMailer, EmailSendError, type OutgoingEmail } from "../../src/mailer.ts";
import { silentLogger } from "../../src/log.ts";
import { harness, succeededEvent } from "../helpers.ts";

const KEY = "CW1-eyJ2IjoxfQ.c2ln";
const lic = { licenseId: "lic_0123456789ABCDEFGHJKMNPQRS", key: KEY, email: "ada@example.com", name: "Ada <Lovelace> & \"Co\"", iat: "2026-11-30" };
const ctx = { siteUrl: "https://copperwick.example", recoverUrl: "https://copperwick.example/recover/", refundDays: 14 };

function capture(status = 200) {
  const calls: { url: string; init: RequestInit }[] = [];
  const fetch = (async (input: string | URL | Request, init?: RequestInit) => {
    calls.push({ url: String(input), init: init! });
    return new Response(JSON.stringify({ id: "msg_1", echo: "Your license key: CW1-…" }), { status });
  }) as typeof globalThis.fetch;
  return { calls, fetch };
}

const email: OutgoingEmail = { to: "ada@example.com", subject: "Your Copperwick license key", text: "text body", html: "<p>html</p>", kind: "purchase", idempotencyKey: "purchase-lic_1" };

describe("email templates", () => {
  test("purchase email: key, activation link, Enter-license fallback, refund policy, recovery link", () => {
    const m = purchaseEmail(lic, ctx);
    assert.equal(m.subject, "Your Copperwick license key");
    for (const part of [m.text, m.html]) {
      assert.ok(part.includes(KEY));
      assert.ok(part.includes(`copperwick://activate?key=${KEY}`));
      assert.ok(part.includes("Enter License Key…"));
      assert.ok(part.includes("14-day refund policy"));
      assert.ok(part.includes("https://copperwick.example/recover/"));
    }
    assert.ok(m.text.includes('Hi Ada <Lovelace> & "Co",'));
  });

  test("HTML escapes customer-supplied text", () => {
    const m = purchaseEmail(lic, ctx);
    assert.ok(!m.html.includes("<Lovelace>"));
    assert.ok(m.html.includes("Ada &lt;Lovelace&gt; &amp; &quot;Co&quot;"));
  });

  test("no name → plain greeting", () => {
    assert.ok(purchaseEmail({ ...lic, name: null }, ctx).text.startsWith("Hi,\n"));
  });

  test("recovery email lists every key", () => {
    const other = { ...lic, licenseId: "lic_ZZZZZZZZZZZZZZZZZZZZZZZZZZ", key: "CW1-b3RoZXI.c2ln2" };
    const m = recoveryEmail([lic, other], ctx);
    assert.equal(m.subject, "Your Copperwick license keys");
    for (const l of [lic, other]) {
      assert.ok(m.text.includes(l.key) && m.html.includes(l.key));
      assert.ok(m.text.includes(`copperwick://activate?key=${l.key}`));
    }
    assert.ok(m.text.includes("Enter License Key…"));
    assert.equal(recoveryEmail([lic], ctx).subject, "Your Copperwick license key");
  });
});

describe("providers (fetch is faked: nothing is sent)", () => {
  test("resend", async () => {
    const { calls, fetch } = capture();
    const cfg: MailConfig = { provider: "resend", from: "Copperwick <licenses@copperwick.example>", replyTo: "help@copperwick.example", apiKey: "re_test_key" };
    await createMailer(cfg, { mode: "test", fetch, log: silentLogger }).send(email);
    const [call] = calls;
    assert.equal(call!.url, "https://api.resend.com/emails");
    const headers = new Headers(call!.init.headers);
    assert.equal(headers.get("authorization"), "Bearer re_test_key");
    assert.equal(headers.get("idempotency-key"), "purchase-lic_1");
    assert.equal(headers.get("content-type"), "application/json");
    assert.deepEqual(JSON.parse(String(call!.init.body)), {
      from: "Copperwick <licenses@copperwick.example>",
      to: ["ada@example.com"],
      subject: "Your Copperwick license key",
      text: "text body",
      html: "<p>html</p>",
      reply_to: "help@copperwick.example",
      tags: [{ name: "kind", value: "purchase" }],
    });
  });

  test("postmark (link tracking off, so copperwick:// links survive)", async () => {
    const { calls, fetch } = capture();
    const cfg: MailConfig = { provider: "postmark", from: "licenses@copperwick.example", replyTo: undefined, token: "pm-server-token" };
    await createMailer(cfg, { mode: "live", fetch, log: silentLogger }).send(email);
    const [call] = calls;
    assert.equal(call!.url, "https://api.postmarkapp.com/email");
    assert.equal(new Headers(call!.init.headers).get("x-postmark-server-token"), "pm-server-token");
    assert.deepEqual(JSON.parse(String(call!.init.body)), {
      From: "licenses@copperwick.example",
      To: "ada@example.com",
      Subject: "Your Copperwick license key",
      TextBody: "text body",
      HtmlBody: "<p>html</p>",
      MessageStream: "outbound",
      Tag: "purchase",
      TrackOpens: false,
      TrackLinks: "None",
    });
  });

  test("webhook (with and without a bearer secret)", async () => {
    const { calls, fetch } = capture();
    await createMailer({ provider: "webhook", from: "Copperwick <l@c.example>", replyTo: undefined, url: "https://hooks.example/send", secret: "hook-secret" }, { mode: "live", fetch, log: silentLogger }).send(email);
    await createMailer({ provider: "webhook", from: "Copperwick <l@c.example>", replyTo: undefined, url: "https://hooks.example/send", secret: undefined }, { mode: "live", fetch, log: silentLogger }).send(email);
    assert.equal(calls[0]!.url, "https://hooks.example/send");
    assert.equal(new Headers(calls[0]!.init.headers).get("authorization"), "Bearer hook-secret");
    assert.equal(new Headers(calls[1]!.init.headers).get("authorization"), null);
    assert.deepEqual(JSON.parse(String(calls[0]!.init.body)), {
      kind: "purchase",
      from: "Copperwick <l@c.example>",
      replyTo: null,
      to: "ada@example.com",
      subject: "Your Copperwick license key",
      text: "text body",
      html: "<p>html</p>",
      idempotencyKey: "purchase-lic_1",
    });
  });

  test("provider errors carry the status only (never the response body)", async () => {
    const { fetch } = capture(422);
    const mailer = createMailer({ provider: "resend", from: "a@b.co", replyTo: undefined, apiKey: "re_x" }, { mode: "test", fetch, log: silentLogger });
    await assert.rejects(mailer.send(email), (err: unknown) => err instanceof EmailSendError && err.message === "email via resend failed: HTTP 422");
    const down = (async () => {
      throw new TypeError("connect ECONNREFUSED");
    }) as typeof fetch;
    await assert.rejects(createMailer({ provider: "postmark", from: "a@b.co", replyTo: undefined, token: "t" }, { mode: "test", fetch: down, log: silentLogger }).send(email), EmailSendError);
  });

  test("console: prints the email only in mock mode; test/live logs (kept by the host) get no key or address", async () => {
    const printed: string[] = [];
    await new ConsoleMailer("mock", silentLogger, (t) => printed.push(t)).send(email);
    assert.match(printed[0]!, /To: ada@example.com/);
    assert.match(printed[0]!, /text body/);
    for (const mode of ["test", "live"] as const) {
      const logs: { level: string; event: string }[] = [];
      const deployedPrinted: string[] = [];
      await new ConsoleMailer(mode, (level, event, fields) => logs.push({ level, event, ...fields }), (t) => deployedPrinted.push(t)).send(email);
      assert.equal(deployedPrinted.length, 0, mode);
      assert.equal(logs[0]?.event, "email.not_sent");
      assert.equal(logs[0]?.level, mode === "live" ? "warn" : "info");
      assert.doesNotMatch(JSON.stringify(logs), /ada@example.com|text body|CW1-/);
    }
  });

  test("EMAIL_PROVIDER=resend through the service sends via the Resend API", async () => {
    const { calls, fetch } = capture();
    const h = harness({ env: { EMAIL_PROVIDER: "resend", RESEND_API_KEY: "re_test_key", EMAIL_FROM: "Copperwick <licenses@copperwick.example>" }, fetch, deps: { mailer: undefined } });
    assert.equal((await h.webhook(succeededEvent({ id: "pi_ResendPath00001" }))).status, 200);
    assert.equal(calls.length, 1);
    assert.equal(calls[0]!.url, "https://api.resend.com/emails");
    const body = JSON.parse(String(calls[0]!.init.body));
    const rec = await h.store.getByPaymentIntent("pi_ResendPath00001");
    assert.ok(body.text.includes(rec!.key));
    assert.equal(new Headers(calls[0]!.init.headers).get("idempotency-key"), `purchase-${rec!.licenseId}`);
  });
});
