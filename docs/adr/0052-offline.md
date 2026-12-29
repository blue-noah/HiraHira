# 0052. The browser game without a network, and as an app

## Status

Accepted on 28 December 2026 (issue #207). It amends ADR 0026 (where Q leads) and ADR 0015 (what is published).

## Context

The game in the browser could be installed, but without a network it did not start, and the installed app opened the website's home page. A service worker solves the first, and is the one part of a website that can go wrong for good: it stays in the browser and decides what a page gets. A careless one leaves players on an old version, or gives them the code of one build and the page of another. So the update came first, and the rest follows from it.

Read on 28 December 2026:

- the browser asks for the worker's script again every time a page in its scope is opened, and installs it if a byte has changed; with `updateViaCache: "none"` its own cache is never used for that ([Service Workers](https://w3c.github.io/ServiceWorker/), [MDN](https://developer.mozilla.org/en-US/docs/Web/API/ServiceWorkerRegistration/update));
- [Safari's storage policy](https://webkit.org/blog/14403/updates-to-storage-policy/): from Safari 17 a site may use up to 60% of the disk, the same in a Home Screen app; beyond it, or with the disk full, writing fails with `QuotaExceededError`; under pressure a site loses everything at once;
- [Safari's tracking prevention](https://webkit.org/tracking-prevention/): after seven days without a touch or a key on a site, everything its scripts wrote is deleted, workers and their caches included. **Home Screen apps are exempt**;
- Cloudflare's zone gives `.js` files four hours in the browser's cache, whatever `no-cache` says in `_headers`; `no-store` is left alone.

## Decision

- **The page comes from the network.** The kept page opens only if the network fails, says nothing for five seconds, or answers with an error of the server (5xx). Whoever is online plays the newest version whatever worker they have: an update does not depend on the worker at all.
- **Everything else has an address that changes with its content:** `/v/<fingerprint>/` for the code, `?v=<fingerprint>` for paintings, font and scripts. The worker looks for that very address among what it keeps, and otherwise lets the network answer. A page finds its own files or none, never another build's.
- **A build is kept whole or not at all.** `scripts/offline.py` runs at the end of `scripts/build-web.sh`: it writes a fingerprint of the whole build in the page and in `/play-worker.js`, with the list of the files and the SHA-256 of each. The browser refuses a file with another content; the worker refuses a page that names another build, as can happen for a moment while Cloudflare is publishing. If anything is missing, or there is no room, the worker is not installed, what it had written is deleted, the one before stays, and the next visit tries again. Files that have not changed are not downloaded again.
- **A new worker takes over as soon as it has everything,** without waiting for pages to close (`skipWaiting`). It is safe because of the second rule. It keeps the build before its own too, for a page still open that asks for a painting later; older ones go.
- **Only `/play` has a worker.** The scope is `/play`; the script is asked for three seconds after the game has started, and only where it can start. The website's other pages never meet it: they do not get heavier, and are not kept. They are pages to read, with 100 KB of their own and pictures by the megabyte, and whoever wants the game offline does not want those.
- **The statistics never go through it** (ADR 0034). It answers only GET requests to the site itself, for the page and for files with a fingerprint: `/api/stats`, and Cloudflare's beacon, on another site or as POST, are the browser's own business. Without a network a note is lost.
- **A page left open** asks which version is published when it is looked at again, after an hour at least, and opens the new one only if no game is being played: on the pond, never under the player's hands.
- **The app opens the game.** `start_url` and `scope` are `/play`, so the website opens beside the app and not inside it. `id` stays `/`, what it was by default: who had installed the app keeps it, and the browser moves it to the new address. The manifest is written by Zola, with four screenshots from the game (`scripts/site-images.sh app`) and a shortcut, Today, to `/play?today`: the pond opens and goes to today's garden by itself (ADR 0040). iOS has no shortcuts.
- **Q in the app leads back to the pond,** and so it does in a browser without a network: the website is not there. The game announces that it is leaving (`hirahira-leave`), and the page may say no.
- **Without service workers, or if anything fails,** the game plays as before: nothing waits for the worker.

## How a player learns of it

The website has a page for it, `/app` (issue #213), linked under the Play button, in the contents and among the questions: how to install the game on each device, with the steps for the visitor's own first, what a progressive web app is, and how this one gets its updates.

- **The invitation is on the website, never over the game.**
- **Where the browser lets a page ask** (`beforeinstallprompt`: Chrome and Edge), a button opens the browser's own confirmation. The event comes only after the visitor has been on the site for a while, and never if the app is already installed: until then the button keeps its place, unseen, so nothing moves, and the written steps are there anyway.
- **On iPhone and iPad** Apple gives pages no way to ask: there are the steps.

## The Amiga and MSX players

Each is an app of its own, on its own address, with the same worker, the same script and the same switch.

- **The player gets an address that changes with its content.** `/play` used to frame `/player/`, whose files kept their names from a build to the next: a page could meet the emulator of another one, the more so because the zone keeps `.js` files for four hours, and the Amiga's 6 MB were downloaded again at every visit. The build now copies the player to `/player-build/<fingerprint>/`, cached for a year, and the play page frames that; the MSX's ROM is in the same folder. `/player/` stays, with the MSX's licences and source.
- **The name begins with `/play`** because a worker answers a frame only if the frame's own address is in its scope.
- **The emulators' pages have their SHA-256 in the list like every file** (since 29 December 2026). They had none while Cloudflare Pages added its beacon to every HTML page; Workers serve the file as it is (ADR 0054), and our own deploy adds the script of the visits to other pages only.
- **The player is kept only after somebody has started it,** ten seconds later. It weighs 6 MB, on either site, and who only looks at the page does not download it twice.
- **A page left open** changes version only if the emulator has not been started since it opened.
- **The installed app shows the player alone,** as large as the window, with the controls under it. The Amiga still keeps nothing of a game, and the MSX keeps its scores in the browser as before (ADR 0048): the new address does not touch them.
- `web/smoke/offline-player.mjs` starts the real emulators, in CI in Chromium and by hand in WebKit: first visit, second, with the player of the page no longer published, and with no network.

## How a new version arrives

| The player | Gets the new version |
| --- | --- |
| opens the game online | at once |
| opens it on a network that takes more than five seconds to begin its answer | plays the kept one; the new one is downloaded meanwhile, and opens the next time |
| has no network | plays the last one kept; the new one the first time they open it online |
| is playing while it is published | goes on to the end with the old one, whole; at the next opening, or on looking at the page again after an hour with no game in play |

The one limit is a game left in pause for days in an app never closed: it keeps its version until it ends or the app closes. We chose this over interrupting it.

## The way back

`site/data/offline.toml` has one switch. With `keep = false`, `make site` writes pages that no longer ask for a worker and remove the one they find, and the build publishes `web/worker/removal-worker.js` as `/play-worker.js`: it deletes what was kept and removes itself. It reaches a player at the first opening online, by two ways that do not need each other: the page, which comes from the network, and the browser's own check of the script, which no worker can stop. It interrupts nobody. A page of the version before that asks for its worker in the very moment of the removal can leave in place the one that has emptied itself: it answers nothing, and goes at the next opening. The way through is the usual one, a pull request and the deploy.

- **`/play-worker.js` must never disappear** from the site, nor change its address: a missing script leaves the old worker where it is.
- `web/_headers` serves it with `no-store`.
- Publishing an old deployment again from Cloudflare's dashboard is safe for the versions from this one on. An older one has no script: the page still comes from the network, but the worker stays.

## What it weighs

Eight files and the page, 1.4 MB: 670 KB of code, 104 KB of JavaScript, 590 KB of paintings, and the rest. The Amiga's player is 5.8 MB and the MSX's 6.1, disks and ROM included. Twice that at most, between one version and the next. Most of the first download is already in the browser's cache, because the game has just used it.

We do not ask for persistent storage: Firefox would ask the player a question, and Safari exempts the apps by itself. In Safari's tabs, after a week without a visit, the game has to be downloaded again; so do, as before, the settings and the scores.

## Tests

`web/smoke/offline.mjs`, in CI, in Chromium and WebKit, with four builds and a stand-in for the game that needs no GPU: first visit; start without a network, with a silent one, with a server in error; a new version while a page is open; a version published by halves; a page left open; the removal; no service workers; registration refused; and, in Chromium, no room and Chromium's own check that the app can be installed. Then the game itself, in Chromium: opened offline on today's garden, played, paused, left.

It found one fault: the request given up after five seconds stayed open, and held back the next one for the same page. Now it is cancelled.

**Not tested:** installing on a real phone, and the real game offline in Safari, since Playwright's WebKit has no WebGPU.

## Alternatives

- **The kept page first, the network after,** the usual recipe. It starts sooner, but everybody plays the version before at every update, and an error in the worker lasts for as long as the worker.
- **A worker that waits for every page to close.** An app on a phone is hardly ever closed: the copy for offline would stay behind for weeks.
- **A notice, "a new version is ready".** It asks something of the player, in a game that asks nothing.
- **Workbox.** A dependency and a build step for a worker of a hundred lines.
- **A worker for the whole site.** Every page would start it, for nothing.
