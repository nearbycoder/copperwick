// Cloudflare Workers entry point (wrangler.toml → main). Bindings: LICENSES (KV) + the env vars and
// secrets listed in PAYMENTS.md. Other hosts call handleRequest() directly — see PAYMENTS.md
// "Running on other hosts" and node/server.ts.

import { type ExecutionContextLike, handleRequest } from "./app.ts";
import type { Env } from "./config.ts";

export default {
  fetch(request: Request, env: Env, ctx: ExecutionContextLike): Promise<Response> {
    return handleRequest(request, env, ctx);
  },
};

export { type Deps, type ExecutionContextLike, handleRequest } from "./app.ts";
export type { Env } from "./config.ts";
export { type KVNamespaceLike, KvLicenseStore, type LicenseStore, MemoryKV, memoryLicenseStore } from "./store.ts";
export type { Mailer, OutgoingEmail } from "./mailer.ts";
