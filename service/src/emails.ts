// Email templates: plain text + simple, inline-styled HTML. Every interpolated value is escaped.

import { activationLink, MAJOR_VERSION, PRODUCT_NAME } from "./license.ts";

export interface RenderedEmail {
  subject: string;
  text: string;
  html: string;
}

export interface LicenseForEmail {
  licenseId: string;
  key: string;
  email: string;
  name: string | null;
  iat: string;
}

export interface EmailContext {
  siteUrl: string;
  recoverUrl: string;
  refundDays: number;
}

const escapeHtml = (s: string): string =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

const holder = (l: LicenseForEmail): string => (l.name ? `${l.name} <${l.email}>` : l.email);

const FALLBACK = `If the link doesn't open the app: open ${PRODUCT_NAME}, choose "Enter License Key…" (Help menu, or Settings → License), and paste the key.`;

function layout(title: string, bodyHtml: string): string {
  return `<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${escapeHtml(title)}</title></head>
<body style="margin:0;padding:24px;background:#f6f3ee;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;color:#2b2622;">
<div style="max-width:560px;margin:0 auto;background:#ffffff;border-radius:12px;padding:28px;line-height:1.5;font-size:15px;">
${bodyHtml}
</div>
</body>
</html>`;
}

function keyBlockHtml(l: LicenseForEmail): string {
  const link = activationLink(l.key);
  return `<p style="margin:20px 0 8px;"><a href="${escapeHtml(link)}" style="display:inline-block;background:#b5652b;color:#ffffff;text-decoration:none;padding:10px 18px;border-radius:8px;font-weight:600;">Activate ${PRODUCT_NAME}</a></p>
<p style="margin:16px 0 4px;font-size:13px;color:#6b625a;">Your license key:</p>
<pre style="margin:0;padding:12px;background:#f6f3ee;border-radius:8px;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:12px;white-space:pre-wrap;word-break:break-all;">${escapeHtml(l.key)}</pre>
<p style="margin:8px 0 0;font-size:13px;color:#6b625a;">License ${escapeHtml(l.licenseId)} · licensed to ${escapeHtml(holder(l))} · issued ${escapeHtml(l.iat)}</p>`;
}

export function purchaseEmail(l: LicenseForEmail, ctx: EmailContext): RenderedEmail {
  const greeting = l.name ? `Hi ${l.name},` : "Hi,";
  const link = activationLink(l.key);
  const refund = `${PRODUCT_NAME} comes with a ${ctx.refundDays}-day refund policy: if it isn't right for you, reply to this email within ${ctx.refundDays} days of purchase for a full refund.`;
  const subject = `Your ${PRODUCT_NAME} license key`;
  const text = [
    greeting,
    "",
    `Thank you for buying ${PRODUCT_NAME}! Your license unlocks every ${PRODUCT_NAME} ${MAJOR_VERSION}.x release.`,
    "",
    `Activate in one click (opens ${PRODUCT_NAME}):`,
    link,
    "",
    FALLBACK,
    "",
    "Your license key:",
    l.key,
    "",
    `License ${l.licenseId}, licensed to ${holder(l)}, issued ${l.iat}.`,
    "The key is checked on your computer, offline. Keep this email somewhere safe.",
    "",
    refund,
    "",
    `Lost this email? Get your key again at ${ctx.recoverUrl}`,
    "",
    `— ${PRODUCT_NAME}`,
    ctx.siteUrl,
    "",
  ].join("\n");
  const html = layout(
    subject,
    `<p style="margin:0 0 12px;">${escapeHtml(greeting)}</p>
<p style="margin:0 0 12px;">Thank you for buying ${PRODUCT_NAME}! Your license unlocks every ${PRODUCT_NAME} ${MAJOR_VERSION}.x release.</p>
${keyBlockHtml(l)}
<p style="margin:16px 0 0;">${escapeHtml(FALLBACK)}</p>
<p style="margin:16px 0 0;">The key is checked on your computer, offline. Keep this email somewhere safe.</p>
<p style="margin:16px 0 0;">${escapeHtml(refund)}</p>
<p style="margin:16px 0 0;">Lost this email? <a href="${escapeHtml(ctx.recoverUrl)}" style="color:#b5652b;">Get your key again</a>.</p>
<p style="margin:24px 0 0;color:#6b625a;">— ${PRODUCT_NAME} · <a href="${escapeHtml(ctx.siteUrl)}" style="color:#6b625a;">${escapeHtml(ctx.siteUrl.replace(/^https?:\/\//, ""))}</a></p>`,
  );
  return { subject, text, html };
}

export function recoveryEmail(licenses: LicenseForEmail[], ctx: EmailContext): RenderedEmail {
  const many = licenses.length > 1;
  const subject = many ? `Your ${PRODUCT_NAME} license keys` : `Your ${PRODUCT_NAME} license key`;
  const intro = `Someone (hopefully you) asked us to resend the ${PRODUCT_NAME} license ${many ? `keys (${licenses.length})` : "key"} for this email address.`;
  const ignore = "Didn't ask for this? You can ignore this email. License keys are only ever sent to the address they were bought with.";
  const textBlocks = licenses.map((l, i) =>
    [
      many ? `License ${i + 1} of ${licenses.length}: ${l.licenseId}, issued ${l.iat}, licensed to ${holder(l)}` : `License ${l.licenseId}, issued ${l.iat}, licensed to ${holder(l)}`,
      `Activate: ${activationLink(l.key)}`,
      "Key:",
      l.key,
    ].join("\n"),
  );
  const text = [intro, "", ...textBlocks.flatMap((b) => [b, ""]), FALLBACK, "", ignore, "", `— ${PRODUCT_NAME}`, ctx.siteUrl, ""].join("\n");
  const html = layout(
    subject,
    `<p style="margin:0 0 12px;">${escapeHtml(intro)}</p>
${licenses.map((l) => keyBlockHtml(l)).join('\n<hr style="border:none;border-top:1px solid #eee5da;margin:24px 0;">\n')}
<p style="margin:20px 0 0;">${escapeHtml(FALLBACK)}</p>
<p style="margin:16px 0 0;color:#6b625a;">${escapeHtml(ignore)}</p>
<p style="margin:24px 0 0;color:#6b625a;">— ${PRODUCT_NAME} · <a href="${escapeHtml(ctx.siteUrl)}" style="color:#6b625a;">${escapeHtml(ctx.siteUrl.replace(/^https?:\/\//, ""))}</a></p>`,
  );
  return { subject, text, html };
}
