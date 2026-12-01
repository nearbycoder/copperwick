// Node adapter: serves the same fetch handler over node:http (used by `npm run dev`, the e2e
// smoke test, and as the template for self-hosting on Node).

import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { Readable } from "node:stream";
import { type Deps, type ExecutionContextLike, handleRequest } from "../src/app.ts";
import type { Env } from "../src/config.ts";
import { consoleLogger, errorMessage } from "../src/log.ts";

/** waitUntil for Node: background work keeps running; failures are logged; drain() awaits it all. */
export class NodeExecutionContext implements ExecutionContextLike {
  private readonly pending = new Set<Promise<unknown>>();
  waitUntil(promise: Promise<unknown>): void {
    const tracked = promise
      .catch((err: unknown) => consoleLogger("error", "waitUntil.failed", { error: errorMessage(err) }))
      .finally(() => this.pending.delete(tracked));
    this.pending.add(tracked);
  }
  async drain(): Promise<void> {
    while (this.pending.size > 0) await Promise.all([...this.pending]);
  }
}

function toRequest(req: IncomingMessage, origin: string): Request {
  const headers = new Headers();
  for (const [name, value] of Object.entries(req.headers)) {
    if (value === undefined) continue;
    for (const v of Array.isArray(value) ? value : [value]) headers.append(name, v);
  }
  const method = req.method ?? "GET";
  const hasBody = method !== "GET" && method !== "HEAD";
  return new Request(new URL(req.url ?? "/", origin), {
    method,
    headers,
    body: hasBody ? (Readable.toWeb(req) as ReadableStream<Uint8Array>) : null,
    // Required by Node's fetch implementation for streaming request bodies.
    ...(hasBody ? { duplex: "half" } : {}),
  } as RequestInit);
}

async function writeResponse(res: ServerResponse, response: Response): Promise<void> {
  res.statusCode = response.status;
  response.headers.forEach((value, name) => res.setHeader(name, value));
  if (!response.body) {
    res.end();
    return;
  }
  const body = Buffer.from(await response.arrayBuffer());
  res.setHeader("Content-Length", String(body.length));
  res.end(body);
}

export interface NodeServerOptions {
  port: number;
  host?: string;
  env: Env;
  deps?: Omit<Deps, "clientIp">;
}

export interface RunningServer {
  url: string;
  server: Server;
  ctx: NodeExecutionContext;
  close(): Promise<void>;
}

export function startServer(opts: NodeServerOptions): Promise<RunningServer> {
  const host = opts.host ?? "localhost";
  const ctx = new NodeExecutionContext();
  const origin = `http://${host}:${opts.port}`;
  const server = createServer((req, res) => {
    void (async () => {
      try {
        const request = toRequest(req, origin);
        // The socket address is the client here (no proxy in front of the dev server).
        const response = await handleRequest(request, opts.env, ctx, { ...opts.deps, clientIp: req.socket.remoteAddress ?? null });
        await writeResponse(res, response);
      } catch (err) {
        consoleLogger("error", "node_adapter.failed", { error: errorMessage(err) });
        if (!res.headersSent) res.statusCode = 500;
        res.end();
      }
    })();
  });
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(opts.port, host, () => {
      server.off("error", reject);
      resolve({
        url: origin,
        server,
        ctx,
        close: () =>
          new Promise<void>((done) => {
            server.close(() => done());
            server.closeAllConnections();
          }).then(() => ctx.drain()),
      });
    });
  });
}
