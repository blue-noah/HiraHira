// A static server that answers like Cloudflare Pages (ADR 0015): `/play` serves `play.html`,
// `/play.html` redirects to `/play`, and a path that matches no file gets `404.html` with status
// 404, or, when there is no `404.html`, `index.html` with status 200, as Pages does for a
// single-page application. Text is compressed with brotli, as Pages does, so that what Lighthouse
// measures is close to what visitors download.
//
// A built site's Content-Security-Policy is sent too, from its `_headers` (ADR 0055): what the tests open
// runs under the policy it is published with.
//
// For the tests, `folder` may be a function that gives the folder of the moment, and `before` may answer
// a request itself, or leave it without an answer, by returning true.
//
// Usage: node web/smoke/serve.mjs <folder> [port]
import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';
import { brotliCompressSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json',
  '.webmanifest': 'application/manifest+json',
  '.svg': 'image/svg+xml',
  '.wasm': 'application/wasm',
  '.webp': 'image/webp',
  '.jpg': 'image/jpeg',
  '.png': 'image/png',
  '.woff2': 'font/woff2',
  '.txt': 'text/plain; charset=utf-8',
  '.md': 'text/markdown; charset=utf-8',
  '.xml': 'application/xml'
};
const COMPRESSED = new Set(['.html', '.css', '.js', '.mjs', '.json', '.svg', '.wasm', '.txt', '.md', '.xml']);

async function isFile(path) {
  try {
    return (await stat(path)).isFile();
  } catch {
    return false;
  }
}

// The policy `_headers` gives to a path: the last rule that sets one, as each takes off the one before. None in
// the repository's own folders, where the scripts' fingerprints are still to be written.
async function policyOf(root, pathname) {
  const headers = await readFile(join(root, '_headers'), 'utf8').catch(() => '');
  if (/script-src [^;\n]* SCRIPTS/.test(headers)) return undefined;
  let applies = false;
  let policy;
  for (const line of headers.split('\n')) {
    if (line.startsWith('/')) applies = line.endsWith('/*') ? pathname.startsWith(line.slice(0, -1)) : pathname === line;
    else if (/^https?:/.test(line)) applies = false;
    else if (applies) policy = line.match(/^ {2}Content-Security-Policy: (.*)$/)?.[1] ?? policy;
  }
  return policy;
}

// The file a path is served from and its status, or the address to redirect to.
async function resolvePath(root, pathname) {
  const clean = normalize(decodeURIComponent(pathname)).replace(/^(\.\.[/\\])+/, '');
  const direct = join(root, clean);
  if (clean.endsWith('/') && (await isFile(join(direct, 'index.html')))) {
    return { file: join(direct, 'index.html'), status: 200 };
  }
  if (clean.endsWith('.html')) return { redirect: clean.replace(/(index)?\.html$/, '') || '/' };
  if (await isFile(direct)) return { file: direct, status: 200 };
  if (await isFile(`${direct}.html`)) return { file: `${direct}.html`, status: 200 };
  if (await isFile(join(root, '404.html'))) return { file: join(root, '404.html'), status: 404 };
  return { file: join(root, 'index.html'), status: 200 };
}

// Serves `folder` on `port` (0: any free port) and resolves with the server once it listens.
export function serve(folder, port = 0, before = () => false) {
  const server = createServer(async (request, response) => {
    if (before(request, response)) return;
    const root = resolve(typeof folder === 'function' ? folder() : folder);
    const { pathname } = new URL(request.url, 'http://localhost');
    const found = await resolvePath(root, pathname);
    if (found.redirect !== undefined) {
      response.writeHead(308, { location: found.redirect }).end();
      return;
    }
    const policy = await policyOf(root, pathname);
    let body = await readFile(found.file);
    const extension = extname(found.file);
    const headers = { 'content-type': TYPES[extension] ?? 'application/octet-stream' };
    if (policy) headers['content-security-policy'] = policy;
    if (COMPRESSED.has(extension) && /\bbr\b/.test(request.headers['accept-encoding'] ?? '')) {
      body = brotliCompressSync(body);
      headers['content-encoding'] = 'br';
    }
    response.writeHead(found.status, headers).end(body);
  });
  return new Promise((done) => server.listen(port, '127.0.0.1', () => done(server)));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const folder = process.argv[2] ?? 'web/site';
  const server = await serve(folder, Number(process.argv[3] ?? 8080));
  console.log(`serving ${folder} on http://127.0.0.1:${server.address().port}`);
}
