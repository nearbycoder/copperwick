// Image and video pipeline for files in src/media/.
//
// Stills (PNG) are converted to AVIF (ffmpeg + libaom-av1 or libsvtav1) and WebP (cwebp, or
// ffmpeg + libwebp) at several widths when those tools are on PATH. Without them the original
// PNG is published as-is. Results are cached in .cache/media/ by content hash, so only new or
// changed files are encoded again.

import { spawnSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const STILL_WIDTHS = [640, 800, 960, 1280, 1600];

function probe(cmd, args) {
  const result = spawnSync(cmd, args, { encoding: 'utf8' });
  if (result.error || result.status !== 0) return null;
  return `${result.stdout}\n${result.stderr}`;
}

let toolsCache;
export function detectTools() {
  if (toolsCache) return toolsCache;
  const encoders = probe('ffmpeg', ['-hide_banner', '-encoders']) ?? '';
  const avifEncoder = /\blibaom-av1\b/.test(encoders)
    ? 'libaom-av1'
    : /\blibsvtav1\b/.test(encoders)
      ? 'libsvtav1'
      : null;
  toolsCache = {
    ffmpeg: Boolean(encoders),
    avifEncoder,
    cwebp: probe('cwebp', ['-version']) !== null,
    ffmpegWebp: /\blibwebp\b/.test(encoders),
  };
  return toolsCache;
}

export function sha256(buffer) {
  return crypto.createHash('sha256').update(buffer).digest('hex');
}

export function pngSize(buffer) {
  const signature = '89504e470d0a1a0a';
  if (buffer.subarray(0, 8).toString('hex') !== signature) throw new Error('not a PNG file');
  return { width: buffer.readUInt32BE(16), height: buffer.readUInt32BE(20) };
}

function run(cmd, args) {
  const result = spawnSync(cmd, args, {
    encoding: 'utf8',
    env: { ...process.env, SVT_LOG: '1' },
  });
  if (result.error || result.status !== 0) {
    throw new Error(`${cmd} failed: ${result.error?.message ?? result.stderr.slice(-800)}`);
  }
}

function encodeAvif(tools, src, out, width) {
  const scale = `scale=${width}:-2:flags=lanczos`;
  if (tools.avifEncoder === 'libaom-av1') {
    run('ffmpeg', ['-y', '-hide_banner', '-loglevel', 'error', '-i', src, '-vf', `${scale},format=yuv444p`,
      '-frames:v', '1', '-c:v', 'libaom-av1', '-still-picture', '1', '-crf', '30', '-cpu-used', '4', out]);
  } else {
    run('ffmpeg', ['-y', '-hide_banner', '-loglevel', 'error', '-i', src, '-vf', `${scale},format=yuv420p`,
      '-frames:v', '1', '-c:v', 'libsvtav1', '-crf', '30', '-preset', '5', '-svtav1-params', 'tune=0', out]);
  }
}

function encodeWebp(tools, src, out, width) {
  if (tools.cwebp) {
    run('cwebp', ['-quiet', '-q', '82', '-m', '6', '-sharp_yuv', '-resize', String(width), '0', src, '-o', out]);
  } else {
    run('ffmpeg', ['-y', '-hide_banner', '-loglevel', 'error', '-i', src, '-vf', `scale=${width}:-2:flags=lanczos`,
      '-frames:v', '1', '-c:v', 'libwebp', '-quality', '82', out]);
  }
}

/**
 * Process every still and video in `srcDir`, writing outputs to `<outDir>/media/`.
 * Returns a map from source file name (e.g. "screen-import.png") to metadata used by templates.
 */
export function processMedia({ srcDir, outDir, cacheDir, basePath, log = console.log }) {
  const tools = detectTools();
  const mediaOut = path.join(outDir, 'media');
  const cache = path.join(cacheDir, 'media');
  fs.mkdirSync(mediaOut, { recursive: true });
  fs.mkdirSync(cache, { recursive: true });

  const placeholderList = readPlaceholderList(srcDir);
  const result = new Map();
  const placeholders = [];
  const files = fs.existsSync(srcDir) ? fs.readdirSync(srcDir).sort() : [];

  for (const file of files) {
    const ext = path.extname(file).toLowerCase();
    const src = path.join(srcDir, file);
    if (!['.png', '.mp4', '.webm'].includes(ext)) continue;
    const buffer = fs.readFileSync(src);
    const fullHash = sha256(buffer);
    const hash = fullHash.slice(0, 10);
    const stem = path.basename(file, ext);
    if (placeholderList[file] === fullHash) placeholders.push(file);

    if (ext === '.mp4' || ext === '.webm') {
      const outName = `${stem}-${hash}${ext}`;
      fs.copyFileSync(src, path.join(mediaOut, outName));
      result.set(file, { kind: 'video', url: `${basePath}media/${outName}`, bytes: buffer.length });
      continue;
    }

    const { width, height } = pngSize(buffer);
    const widths = STILL_WIDTHS.filter((w) => w < width).concat(width);
    const meta = { kind: 'image', width, height, hash, avif: [], webp: [], png: [] };
    const canAvif = Boolean(tools.avifEncoder);
    const canWebp = tools.cwebp || tools.ffmpegWebp;

    for (const w of widths) {
      for (const format of ['avif', 'webp']) {
        if ((format === 'avif' && !canAvif) || (format === 'webp' && !canWebp)) continue;
        const outName = `${stem}-${hash}-${w}.${format}`;
        const cached = path.join(cache, outName);
        if (!fs.existsSync(cached)) {
          const tmp = `${cached}.tmp.${format}`;
          if (format === 'avif') encodeAvif(tools, src, tmp, w);
          else encodeWebp(tools, src, tmp, w);
          fs.renameSync(tmp, cached);
        }
        fs.copyFileSync(cached, path.join(mediaOut, outName));
        meta[format].push({ w, url: `${basePath}media/${outName}`, bytes: fs.statSync(cached).size });
      }
    }
    if (!meta.webp.length) {
      // No encoder available: publish the original PNG so the page still works.
      const outName = `${stem}-${hash}.png`;
      fs.copyFileSync(src, path.join(mediaOut, outName));
      meta.png.push({ w: width, url: `${basePath}media/${outName}`, bytes: buffer.length });
    }
    result.set(file, meta);
  }

  if (!tools.avifEncoder || !(tools.cwebp || tools.ffmpegWebp)) {
    log(`  media: ${tools.avifEncoder ? '' : 'no AVIF encoder (ffmpeg with libaom-av1/libsvtav1) '}${tools.cwebp || tools.ffmpegWebp ? '' : 'no WebP encoder (cwebp) '}found; using fallbacks`);
  }
  return { media: result, placeholders, tools };
}

function readPlaceholderList(srcDir) {
  const file = path.join(srcDir, 'placeholders.json');
  if (!fs.existsSync(file)) return {};
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8')).files ?? {};
  } catch {
    return {};
  }
}
