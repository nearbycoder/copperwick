// Tiny static file server for `npm run dev` and `npm run preview`. It serves dist/ under the base
// path the way GitHub Pages does: directory index.html, 404.html for unknown paths, gzip for text,
// and Access-Control-Allow-Origin: * (GitHub Pages sends it too; Stripe's iframe needs it for fonts).

import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import zlib from 'node:zlib';

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.avif': 'image/avif',
  '.jpg': 'image/jpeg',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.mp4': 'video/mp4',
  '.webm': 'video/webm',
};
const COMPRESSIBLE = /\.(html|css|js|mjs|json|webmanifest|xml|txt|svg)$/;

function resolveFile(root, relPath) {
  const clean = path.normalize(decodeURIComponent(relPath)).replace(/^(\.\.(\/|\\|$))+/, '');
  let file = path.join(root, clean);
  if (!file.startsWith(root)) return null;
  try {
    const stat = fs.statSync(file);
    if (stat.isDirectory()) file = path.join(file, 'index.html');
    return fs.statSync(file).isFile() ? file : null;
  } catch {
    return null;
  }
}

function sendFile(req, res, file, status = 200) {
  const ext = path.extname(file).toLowerCase();
  const headers = {
    'Content-Type': TYPES[ext] ?? 'application/octet-stream',
    'Access-Control-Allow-Origin': '*',
    'Cache-Control': 'max-age=600',
    'X-Content-Type-Options': 'nosniff',
  };
  const stat = fs.statSync(file);
  // Byte ranges, so Safari and Chrome can stream and seek the hero video.
  const range = req.headers.range && /^bytes=(\d*)-(\d*)$/.exec(req.headers.range);
  if (range && (ext === '.mp4' || ext === '.webm')) {
    const start = range[1] ? Number(range[1]) : 0;
    const end = range[2] ? Math.min(Number(range[2]), stat.size - 1) : stat.size - 1;
    res.writeHead(206, { ...headers, 'Accept-Ranges': 'bytes', 'Content-Range': `bytes ${start}-${end}/${stat.size}`, 'Content-Length': end - start + 1 });
    if (req.method === 'HEAD') return res.end();
    fs.createReadStream(file, { start, end }).pipe(res);
    return;
  }
  if (COMPRESSIBLE.test(file) && /\bgzip\b/.test(req.headers['accept-encoding'] ?? '')) {
    const body = zlib.gzipSync(fs.readFileSync(file));
    res.writeHead(status, { ...headers, 'Content-Encoding': 'gzip', 'Content-Length': body.length, Vary: 'Accept-Encoding' });
    res.end(req.method === 'HEAD' ? undefined : body);
    return;
  }
  res.writeHead(status, { ...headers, 'Accept-Ranges': 'bytes', 'Content-Length': stat.size });
  if (req.method === 'HEAD') return res.end();
  fs.createReadStream(file).pipe(res);
}

/**
 * @param {object} options
 * @param {string} options.root      directory to serve (dist/)
 * @param {string} options.basePath  e.g. "/copperwick-site/" or "/"
 * @param {number} options.port
 * @param {(req, res) => boolean} [options.extra]  handle extra routes (dev reload); return true if handled
 */
export function serve({ root, basePath, port, extra }) {
  const absRoot = path.resolve(root);
  const server = http.createServer((req, res) => {
    if (extra?.(req, res)) return;
    if (req.method !== 'GET' && req.method !== 'HEAD') {
      res.writeHead(405, { Allow: 'GET, HEAD' }).end();
      return;
    }
    const url = new URL(req.url, `http://${req.headers.host ?? 'localhost'}`);
    let pathname = url.pathname;

    if (basePath !== '/' && !pathname.startsWith(basePath)) {
      if (`${pathname}/` === basePath || pathname === '/') {
        res.writeHead(302, { Location: basePath + url.search }).end();
        return;
      }
    }
    if (basePath === '/' && pathname.startsWith('/copperwick-site/')) {
      // Links copied from the GitHub Pages URL still work in dev.
      res.writeHead(302, { Location: pathname.slice('/copperwick-site'.length) + url.search }).end();
      return;
    }
    if (pathname.startsWith(basePath)) {
      const rel = pathname.slice(basePath.length);
      // Directory without trailing slash -> redirect, like GitHub Pages.
      const candidate = path.join(absRoot, decodeURIComponent(rel));
      if (rel && !rel.endsWith('/') && fs.existsSync(candidate) && fs.statSync(candidate).isDirectory()) {
        res.writeHead(301, { Location: `${pathname}/${url.search}` }).end();
        return;
      }
      const file = resolveFile(absRoot, rel || '.');
      if (file) {
        sendFile(req, res, file);
        return;
      }
    }
    const notFound = path.join(absRoot, '404.html');
    if (fs.existsSync(notFound)) sendFile(req, res, notFound, 404);
    else res.writeHead(404).end('Not found');
  });
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => resolve(server));
  });
}
