// HiraHira's service worker (ADR 0052): it keeps one whole build of the game, so that the game opens
// without a network. scripts/offline.py writes the three lists below and publishes this file as
// /play-worker.js; it sees only /play and what that page asks for, never the website's other pages.
//
// Two rules make an update safe:
//   - the page comes from the network, and from here only when the network does not answer: whoever
//     is online plays the newest version, whatever this worker is;
//   - everything else is asked for with an address that changes with its content: a page finds its own
//     files or none, never those of another build.

/// The build: a fingerprint of the page, of its files and of this worker.
const BUILD = "";
/// The pages, which name their build and their files.
const PAGES = [];
/// The files, each with its SHA-256: their addresses change with their content. An HTML file, the page of
/// an emulator, has none: Cloudflare adds its visits' beacon to it.
const FILES = [];

const PREFIX = "hirahira-";
const NAME = PREFIX + BUILD;
/// How long the network may take to begin its answer before the kept page opens, in milliseconds.
const PATIENCE = 5000;
/// The page is the same whatever comes after its "?", and "Vary" says nothing about these files.
const PAGE = { ignoreSearch: true, ignoreVary: true };
const FILE = { ignoreVary: true };

/// A file with the very content the build has: a wrong copy left in the browser's own cache is asked
/// for again.
async function download(address, integrity) {
  const get = cache => fetch(address, { integrity, cache });
  const answer = await get("default").catch(() => get("reload"));
  if (!answer.ok) throw new Error(`${address}: ${answer.status}`);
  return answer;
}

/// A page of this build: while a new version is being published another one may answer.
async function downloadPage(address) {
  const answer = await fetch(address, { cache: "no-cache" });
  const text = await answer.clone().text();
  if (!answer.ok || answer.redirected || !text.includes(`name="hirahira-build" content="${BUILD}"`)) {
    throw new Error(`${address} is not of build ${BUILD}`);
  }
  return answer;
}

/// Keeps the whole build, or nothing: without room, or without one of the files, this worker is not
/// installed, the one before stays as it was and the browser tries again at the next visit. The files
/// that have not changed since the build before are not downloaded again.
async function keep() {
  const cache = await caches.open(NAME);
  try {
    for (const [address, integrity] of FILES) {
      await cache.put(address, await caches.match(address, FILE) ?? await download(address, integrity));
    }
    for (const address of PAGES) await cache.put(address, await downloadPage(address));
  } catch (error) {
    await caches.delete(NAME);
    throw error;
  }
}

/// Only this build and the one before it stay: a page still open may be of that one, and ask for a
/// painting later.
async function tidy() {
  const others = (await caches.keys()).filter(name => name.startsWith(PREFIX) && name !== NAME);
  await Promise.all(others.slice(0, -1).map(name => caches.delete(name)));
}

const later = milliseconds => new Promise(done => setTimeout(done, milliseconds));

/// The page from the network; the kept one if the network fails, is silent or answers with an error
/// of the server.
async function openPage(request) {
  const giveUp = new AbortController();
  const network = fetch(request, { signal: giveUp.signal });
  const answer = await Promise.race([network.catch(() => null), later(PATIENCE)]);
  if (answer && answer.status < 500) return answer;
  const kept = await caches.open(NAME).then(cache => cache.match(request, PAGE)).catch(() => null);
  if (!kept) return network;
  // A request left hanging would hold back the next one for the same page.
  giveUp.abort();
  return kept;
}

/// A file from any build kept, since its address says its content, or else from the network.
async function openFile(request) {
  return await caches.match(request, FILE).catch(() => null) ?? fetch(request);
}

self.addEventListener("install", event => event.waitUntil(keep().then(() => self.skipWaiting())));
self.addEventListener("activate", event => event.waitUntil(tidy()));
self.addEventListener("fetch", event => {
  const { request } = event;
  const { origin, pathname, search } = new URL(request.url);
  // Everything else is the browser's own business, as without a worker: the statistics (ADR 0034),
  // Cloudflare's beacon, the links to the website.
  if (request.method !== "GET" || origin !== self.location.origin) return;
  if (request.mode === "navigate" && PAGES.includes(pathname)) event.respondWith(openPage(request));
  else if (/^\/(v|player-build)\//.test(pathname) || search.startsWith("?v=")) event.respondWith(openFile(request));
});
