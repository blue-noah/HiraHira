// The way back from HiraHira's service worker (ADR 0052): published in its place as /play-worker.js, it
// deletes what was kept and removes itself. Pages already open go on; the next ones open as if there
// had never been a worker. It answers no request, so it cannot break one.
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", event => event.waitUntil((async () => {
  const names = (await caches.keys()).filter(name => name.startsWith("hirahira-"));
  await Promise.all(names.map(name => caches.delete(name)));
  await self.registration.unregister();
})()));
