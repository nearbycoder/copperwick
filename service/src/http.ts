// HTTP plumbing: JSON responses, bounded body reads, CORS.

export class HttpError extends Error {
  readonly status: number;
  readonly code: string;
  /** Shown to the customer; undefined → the body is just {"error": code}. */
  readonly publicMessage: string | undefined;
  readonly headers: Record<string, string> | undefined;
  constructor(status: number, code: string, publicMessage?: string, headers?: Record<string, string>) {
    super(publicMessage ?? code);
    this.name = "HttpError";
    this.status = status;
    this.code = code;
    this.publicMessage = publicMessage;
    this.headers = headers;
  }
}

export const BASE_HEADERS: Readonly<Record<string, string>> = {
  "Content-Type": "application/json; charset=utf-8",
  // License keys and client secrets must never sit in a shared cache.
  "Cache-Control": "no-store",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "no-referrer",
  Vary: "Origin",
};

export function json(status: number, body: unknown, headers?: Record<string, string>): Response {
  return new Response(JSON.stringify(body), { status, headers: { ...BASE_HEADERS, ...headers } });
}

export function errorBody(code: string, message?: string): Record<string, string> {
  return message === undefined ? { error: code } : { error: code, message };
}

/** Read the whole body, refusing (413) as soon as it exceeds `maxBytes`. */
export async function readBodyBytes(request: Request, maxBytes: number): Promise<Uint8Array<ArrayBuffer>> {
  const tooLarge = () => new HttpError(413, "payload_too_large", `Request body must be at most ${maxBytes} bytes.`);
  const declared = request.headers.get("Content-Length");
  if (declared !== null && /^\d+$/.test(declared) && Number(declared) > maxBytes) throw tooLarge();
  if (!request.body) return new Uint8Array(0);
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > maxBytes) {
      await reader.cancel().catch(() => {});
      throw tooLarge();
    }
    chunks.push(value);
  }
  const out = new Uint8Array(total);
  let offset = 0;
  for (const c of chunks) {
    out.set(c, offset);
    offset += c.byteLength;
  }
  return out;
}

/** Parse a JSON object body (Content-Type: application/json, at most `maxBytes`). */
export async function readJsonObject(request: Request, maxBytes: number): Promise<Record<string, unknown>> {
  const type = (request.headers.get("Content-Type") ?? "").split(";")[0]!.trim().toLowerCase();
  if (type !== "application/json") throw new HttpError(415, "unsupported_media_type", "Send a JSON body with Content-Type: application/json.");
  const bytes = await readBodyBytes(request, maxBytes);
  let value: unknown;
  try {
    value = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  } catch {
    throw new HttpError(400, "invalid_json", "The request body is not valid JSON.");
  }
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new HttpError(400, "invalid_json", "The request body must be a JSON object.");
  return value as Record<string, unknown>;
}

/** Lenient origin list for CORS on every response (invalid entries are reported by loadConfig). */
export function parseAllowedOrigins(raw: string | undefined): string[] {
  return (raw ?? "")
    .split(",")
    .map((o) => o.trim().replace(/\/+$/, ""))
    .filter(Boolean);
}

export function isOriginAllowed(origin: string, allowed: string[]): boolean {
  return allowed.includes("*") || allowed.includes(origin);
}

/** CORS response headers for an allowed Origin, or {} when there is no Origin or it isn't allowed. */
export function corsHeaders(origin: string | null, allowed: string[]): Record<string, string> {
  if (!origin || !isOriginAllowed(origin, allowed)) return {};
  return { "Access-Control-Allow-Origin": allowed.includes("*") ? "*" : origin };
}

export function preflight(origin: string | null, allowed: string[], methods: string[]): Response {
  if (!origin || !isOriginAllowed(origin, allowed)) {
    return json(403, errorBody("origin_not_allowed", "This origin may not call the license API."));
  }
  return new Response(null, {
    status: 204,
    headers: {
      ...corsHeaders(origin, allowed),
      "Access-Control-Allow-Methods": [...methods, "OPTIONS"].join(", "),
      "Access-Control-Allow-Headers": "Content-Type",
      "Access-Control-Max-Age": "86400",
      Vary: "Origin",
    },
  });
}
