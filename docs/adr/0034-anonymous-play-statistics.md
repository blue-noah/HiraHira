# 34. Anonymous play statistics, without cookies

## Status

Accepted on 20 December 2026. The user asked to record visits, how long games last and the hardware they run on, and approved this plan: Cloudflare Web Analytics for the visits, a small anonymous event per game in the browser, this record with a Statistics section on the site, and an opt-in in the desktop app, off by default. Since 28 December 2026 the endpoint runs in the Worker of the main site instead of a Pages Function, with the same code and datasets, and the deploy adds the Web Analytics script to the pages (ADR 0054).

## Context

HiraHira is published on Cloudflare Pages (ADR 0015): `hirahira.keepcalm.fun`, the `hirahira` project, and `amiga.hirahira.keepcalm.fun`, the `hirahira-amiga` project. Nothing tells us today how long people play, whether the frame rate holds, or which GPUs, browsers and screens the game meets. These answers decide where the work goes: the WebGPU drawing (ADR 0023), the layouts for phones (ADR 0019) and the pace of a calm game.

The game is calm and asks for nothing: no account, no cookie, nothing stored but the settings and the high scores (ADR 0013, ADR 0027). The statistics must keep that promise. They must not need a cookie banner, must not single out a player, and must respect a browser that asks not to be tracked.

The facts below come from Cloudflare's documentation, read on 20 December 2026:

- **Pages Functions.** A `functions` folder next to where `wrangler pages deploy` runs is uploaded with the project; `functions/api/stats.js` answers `/api/stats`, and Pages routes only that path to the Function: the static pages stay free and unlimited. Function requests count towards the Workers Free plan: 100,000 a day, shared with any Worker, reset at midnight UTC. When they run out the project can "fail open", serving the static assets and dropping only the Function (Settings › Runtime › Fail open / closed).
- **Workers Analytics Engine.** A binding writes data points with `writeDataPoint({ indexes, blobs, doubles })`: one index of at most 96 bytes, up to 20 blobs (16 KB in all) and 20 doubles per point, at most 250 points per request. The dataset is created by its first write. The Free plan includes 100,000 points written and 10,000 read queries a day; Paid, 10 million and 1 million a month, then $0.25 and $1.00 per million. Cloudflare says it does not bill Analytics Engine yet. Points are kept for three months. At high volume points are sampled, per index; `_sample_interval` says by how much, and queries weight by it.
- **The binding of a Pages project** is set in the dashboard (Settings › Bindings › Add › Analytics engine, then a new deployment) or in a Wrangler file with `pages_build_output_dir` and `analytics_engine_datasets`. With the file, the file is the source of truth: the dashboard shows those settings but no longer edits them.
- **Reading** is the SQL API: `POST /accounts/{account_id}/analytics_engine/sql`, with a token that has Account › Account Analytics › Read.
- **Rate limiting.** On the Free plan the WAF allows one rate limiting rule, on the path, counted per IP over 10 seconds, blocking for 10 seconds.

## Decision

- **Visits: Cloudflare Web Analytics**, turned on in the dashboard for the two Pages projects. It uses no cookie and no local storage. The user turns it on; nothing in the repository changes for it. Since 1 January 2027 it counts every visit, also with Do Not Track or Global Privacy Control, which stop only the events below (ADR 0054).
- **One event per game, all of it coarse.** The event has exactly these fields, in this order, and nothing else (`hirahira_game::stats::FIELDS`):

  | Field | What it says |
  | --- | --- |
  | `v` | the schema's version, 1 |
  | `platform` | `web`, `desktop`, `amiga-web` or `msx-web` |
  | `version` | the game's version, such as `0.1.0` |
  | `minutes` | time played without pauses, rounded to the nearest minute, at most 600 |
  | `seasons` | seasons reached, the first included, at most 99; 0 on the Amiga and MSX sites, which cannot know |
  | `score` | the game's score as a band: `0`, `1-99`, `100-999`, `1000-9999`, `10000-99999`, `100000+` |
  | `fps` | the median frame rate as a band: `<15`, `15-29`, `30-49`, `50-69`, `70-109`, `110-149`, `150+`; counted only while the game is played, from a histogram of the bands, without storing frames |
  | `gpu_vendor` | one of `apple`, `amd`, `intel`, `nvidia`, `qualcomm`, `arm`, `imagination`, `microsoft`, `google`, `mesa`, `samsung`, `broadcom`, `other`, or empty |
  | `gpu_arch` | in the browser WebGPU's `adapter.info.architecture`, such as `rdna-3`; on the desktop only Apple's generation, such as `m2`; lowercase letters, digits and dashes, at most 24, or empty. Never `description`, `device` or the driver's name |
  | `screen` | the screen's long side in logical pixels, as a band: `<800`, `800-1279`, `1280-1919`, `1920-2559`, `2560-3839`, `3840+` |
  | `browser`, `browser_major` | `chrome`, `edge`, `firefox`, `safari`, `opera`, `samsung`, `other`, or `none` on the desktop, with the major version only |
  | `os`, `os_major` | `macos`, `windows`, `linux`, `android`, `ios`, `chromeos` or `other`, with the major version when it is known: Windows and macOS freeze it in the User-Agent, so in the browser they give 0 |

  The families come from the User-Agent in the page; only these four values leave it.
- **Never collected:** the IP address, the full User-Agent, cookies, any identifier or number that links two games, the initials, the high scores and the settings. The Function does not read the IP or the User-Agent; it writes only the fields above. Cloudflare sees the request, as it sees every request to the site; nothing here asks it to keep it (no Logpush, no Function logs).
- **When.** The game counts the ticks it runs and the seasons it reaches (`Session::played`, `Session::seasons`) and tallies its frames. A game ends when a new one starts from the menu, with Yes to Q, and when the app closes. In the browser the game hands the page its part as a `hirahira-play` event whenever its coarse summary changes, and at the end; the page sends the last one once per game, at the end or when the page is hidden (`visibilitychange`, `pagehide`), with `navigator.sendBeacon`. A game the player comes back to after the page was hidden is not sent again: that is the price of sending while the page can still send. A game never played, the pond alone, sends nothing.
- **Do Not Track and Global Privacy Control.** With `navigator.doNotTrack` (or its old spellings) or `navigator.globalPrivacyControl` set, the page sends nothing and does not even listen. The Function also answers 204 without writing a request that carries `DNT: 1` or `Sec-GPC: 1`.
- **The desktop app asks first.** Its menu has a Statistics row, between Sound and Play, On or Off, off by default, saved in `settings.toml` as `statistics = true`; a file without the key reads as off, so the settings' version stays 1. The browser's menu has no such row: there Do Not Track and GPC decide. When the row is on, the end of a game sends the same event, with the GPU's vendor from its PCI id or its name, Apple's generation, the screen's band from the monitor and macOS's major version from `SystemVersion.plist`. It is sent with the system's `/usr/bin/curl`, HTTPS only, in a process of its own that the game does not wait for: no HTTP crate enters the dependencies (ADR 0006), and the wasm build is untouched. If curl fails, nothing is retried.
- **The Amiga site.** The emulator has no network: the page of `/play` sends only how long it was open, with `platform` `amiga-web`, once, when it is hidden or closed, to the main site's endpoint as plain text, which needs no CORS preflight. **Who comes back** (29 December 2026, issue #243): a phone may never tell the page that it closes, so the note leaves the first time the page is hidden, and the minutes after that were lost. Now the page sends those too, when it is hidden again and they make at least one, with one more field, `more: true`: they are not a new visit, and the note does not say of which visit they are. The endpoint takes the field only from the two emulators' pages and writes it as double6. The time spent elsewhere is not counted. A median visit cannot be read any more, because a visit can be in several rows: the query gives the mean.
- **The MSX site** (28 December 2026, issue #208) does the same, with `platform` `msx-web`. Its emulator runs in a frame, and the page does not look inside it: nothing of the game, its settings or its scores is read.
- **The endpoint is a Pages Function of `hirahira`,** `web/cloudflare/functions/api/stats.js`, on the same origin as the game. It:
  - answers only POST, otherwise 405;
  - accepts no `Origin` (the desktop app) or one of the three sites, otherwise 403;
  - accepts `text/plain` (the beacon) or `application/json` (curl), otherwise 415;
  - refuses a body over 1 KiB with 413;
  - parses the JSON, requires exactly the 14 fields and checks each against its list or range, otherwise 400;
  - writes one data point to the `STATS` binding, dataset `hirahira_plays`: the platform as index and blob1, then version, score, fps, GPU vendor, GPU architecture, screen, browser and system as blob2 to blob9, and minutes, seasons, browser major, system major and the schema's version as double1 to double5;
  - answers 204 without a body, or 503 when the binding is missing.
- **One list, three places.** The lists and limits live in `hirahira_game::stats`. The site generator writes them into the pages' `stats.js`, the same file on every site, and its tests check that the endpoint has the same lines. Node's own test runner checks the page script and the endpoint, with a mock binding (`web/stats`), in the site job of the CI.
- **Rate limiting is Cloudflare's.** The event is a few hundred bytes; the Function keeps no state. Abuse runs into the 100,000 Function requests a day, with the project failing open, and into Analytics Engine's own limits; the optional WAF rule on `/api/stats` blocks a single IP that floods it. The game sends one event per game, so no honest player comes near it.
- **Deployment.** `web/cloudflare/wrangler.toml` names the project, its output folder (`./dist`) and the `STATS` binding. The deploy workflow checks out `web/cloudflare`, downloads the CI's package into `web/cloudflare/dist`, and runs `wrangler pages deploy dist` there: wrangler uploads `functions/` and the binding with the package. The Amiga and MSX deploys are unchanged: they have no Function.
- **Retention:** three months, Analytics Engine's own. Nothing else keeps the events.
- **Reading:** `scripts/stats-query.sh` asks the SQL API for games per day, minutes per platform (median and mean, weighted by `_sample_interval`), GPUs and platforms, or any SQL, with `CLOUDFLARE_API_TOKEN` (Account Analytics Read only) and `CLOUDFLARE_ACCOUNT_ID` from the environment. The token goes to curl on its standard input, never on its command line.
- **The site says it,** in a Statistics section of the landing page, written from `FIELDS`, linked from the footers of the sites and from the Amiga and MSX play pages.

## What the user does in the dashboard

The CI's token deploys Pages and does not change account settings. Once:

1. Workers & Pages › Analytics Engine: if Cloudflare asks to set it up for the account, do it.
2. Web Analytics: turn it on for `hirahira` and `hirahira-amiga` (Workers & Pages › the project › Metrics › Web Analytics).
3. After the first deploy with this change: Workers & Pages › `hirahira` › Settings › Bindings should list `STATS` → Analytics Engine `hirahira_plays`. If it does not, the deploy's token could not set it: add the binding there by hand, with the same name and dataset, and deploy again (the wrangler file then has to go, since the two cannot both own it).
4. Settings › Runtime › Fail open / closed: fail open.
5. Optional: Security › Security rules › Create rule › Rate limiting rules, on the zone `keepcalm.fun`: path equals `/api/stats`, 20 requests per 10 seconds per IP, block for 10 seconds.
6. For `scripts/stats-query.sh`: a separate API token with Account › Account Analytics › Read only.

## Alternatives considered

- **D1** instead of Analytics Engine. A real SQL table, kept as long as we like; but a schema to migrate, writes that cost more, and data that stays forever unless we delete it. Analytics Engine is made for this, and its three months are a fair retention for anonymous statistics.
- **A Worker on its own route** instead of a Pages Function. One more thing to deploy and to route on the zone; the Function travels with the site it serves.
- **A third-party analytics service** (Plausible, PostHog, Google Analytics). Another company sees every player, another script loads, and most of them want an identifier or a cookie.
- **Web Analytics alone.** It counts visits, not games, frame rates or GPUs.
- **Sending from the wasm** with `web-sys`. The page already knows the GPU's `adapter.info` and the browser, and `sendBeacon` from the page survives the page closing; the wasm would need more `web-sys` features for the same result.
- **An HTTP crate in the desktop app** (`ureq` with rustls, or `minreq`). A TLS stack and its certificates for one small POST a game; macOS's curl already has both.
- **Statistics on by default on the desktop.** An app is not a page: it carries no Do Not Track, so it asks.
- **Sending again after the page comes back.** Each piece of a game would count as a game; the median minutes would shrink.

## Consequences

- `hirahira_game` has the `stats` module, the `statistics` setting and the menu's Statistics row (`Sheet::with_statistics`, `Menu::with_statistics`): with it the paper grows by a row of words, like the atlas's row. `Session` counts the ticks played and the seasons reached. `hirahira_render::Renderer::adapter` gives the GPU's name and PCI vendor. The app has its `statistics` tally and, per platform, `report_play`.
- The browser package carries `stats.js`, and `/play` loads it before the game; without it the game plays all the same.
- The `hirahira` project's settings are now in `web/cloudflare/wrangler.toml`, and the dashboard no longer edits them.
- The reference games and the core do not change.
