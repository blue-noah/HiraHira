# Plan: the website

The website is the landing page `/` and the game page `/play`, published at <https://hirahira.keepcalm.fun> by the `deploy` workflow on Cloudflare Pages (ADR 0015). The game is held to a measured standard: 100% coverage, mutation testing, lint at zero warnings, a frame budget. The site should be held to the same kind of standard. This plan writes that standard down as numbered requirements, each with a number or a test that says whether it is met.

**In short.**

- The pages are assembled by [Zola](https://www.getzola.org) from templates and from the game's own data: the blossoms, the seasons, the menu and the keys are written once, in the game's code.
- The site works with the keyboard alone, with reduced motion and on a phone, and it reaches AA contrast.
- The platform does the work instead of JavaScript: popovers, view transitions, scroll-driven animations, container queries.
- A smoke test in real Chromium runs in CI on every change to the site; a check fails CI when the committed pages differ from what Zola writes.
- The Amiga 1200 version has a site of its own, <https://amiga.hirahira.keepcalm.fun>, assembled in the same way and held to the same floor, with the two disks and a player in the browser (section 5).
- The MSX2++ version has its own too, <https://msx.hirahira.keepcalm.fun>, with the ROM (section 6).

## 1. Pages

| Page | Path | Purpose | Indexed |
| --- | --- | --- | --- |
| Landing | `/` (`index.html`) | an atlas in six plates (ADR 0051): the cherry, the year with its 24 flowers, the petal, the seed, the copper, the bytes; then the four versions, what HiraHira is, how to play, the title pond, the seasons, questions | yes |
| The app | `/app` (`app.html`) | how to install the game, what a progressive web app is and how it works (ADR 0052) | yes |
| Statistics | `/statistics` (`statistics.html`) | what the game records, field by field (ADR 0034) | yes |
| Flower | `/flowers/<name>` (24 pages) | a flower's drawing, months and story, its place in the game | yes |
| Game | `/play` (`play.html`) | the game itself; a card when WebGPU is missing | no (`noindex`) |
| Web Platform Status | `/status` (`status.html`) | checks, live in the visitor's browser, what the game needs | no (`noindex`) |
| Not found | any other path (`404.html`) | the empty pond, a koi, a way home, served with status 404 | no (`noindex`) |

Cloudflare Pages serves `404.html` from the root of the deployment with status 404 for every path that matches no file. Without a `404.html` it treats the project as a single-page application and answers every unknown path with `index.html` and status 200, a soft 404 that search engines index as duplicates of the landing page. `/play` and `/status` are served from `play.html` and `status.html` by Pages' pretty URLs.

## 2. Requirements

### 2.1 Performance

Measured with Lighthouse, mobile preset (simulated Moto G Power, slow 4G, 4× CPU slowdown), on the built package served locally: `make lighthouse`, which CI runs on every change to the sites, on `/`, `/app`, `/statistics`, a flower and `/status`, and on the home pages and `/play` of the Amiga and MSX sites, there without the emulator, which is not among the committed pages. A page that misses a limit of speed is measured three times and its median counts, because a busy machine slows it down. INP needs a person who touches the page: P4 stands in for it.

| # | Requirement | Measure |
| --- | --- | --- |
| P1 | Lighthouse Performance on the pages above, in CI, and on `/play` when WebGPU is missing and the page shows its card | ≥ 90 |
| P1b | `/play` when the game starts: the wasm's compilation and the game's first frames are the game's budget, not the page's. Lighthouse reports them as Total Blocking Time; the score is recorded on every change of the site, not gated | recorded |
| P2 | Largest Contentful Paint on `/` | < 2.5 s |
| P3 | Cumulative Layout Shift on every page | < 0.1; < 0.01 on `/`, smoke test |
| P4 | Total Blocking Time on every page | < 200 ms |
| P5 | No render-blocking request: the CSS is inline, the only script on `/` is inline and small | 0 render-blocking resources |
| P6 | HTML of `/`, with its inline CSS and the 24 blossom cards: compressed with brotli, as Pages serves it, and uncompressed | ≤ 28 KB brotli, ≤ 145 KB uncompressed: the drawings of the plates are in the page |
| P6b | First load of `/`, everything it asks for before a scroll: the pictures of the game, and all the rest | ≤ 120 KB of pictures with one pixel per dot, ≤ 100 KB of the rest, at 1440, 800 and 390 px, smoke test |
| P6c | First load of `/` on the Amiga and MSX sites, measured in the same way | ≤ 280 KB of pictures, ≤ 100 KB of the rest |
| P7 | Fonts of the atlas: Newsreader (text, display, italic), Hanken Grotesk, Shippori Mincho, cut to the characters in use, WOFF2; every character of a heading or a name is in them | ≤ 65 KB; smoke test |
| P8 | Blossom images: vector, from the game's rigs | ≤ 8 KB each, ≤ 120 KB for all 24 |
| P9 | The captures of the seasons come in several widths, in AVIF, and the browser picks one (`srcset`, `sizes`) | 800 to 2560 px wide, WebP at 960 where AVIF is missing |
| P10 | Every image below the fold is `loading="lazy"`; the hero image is `fetchpriority="high"` and preloaded | checked by the smoke test |
| P11 | Every `<img>` has `width` and `height` | `web/smoke/pages.test.mjs` |
| P12 | Static files whose content gives their address (`?v=` with a fingerprint) are cached for a year, `immutable`; the pages are revalidated on every visit | `web/_headers` |
| P13 | On `/play` without WebGPU the game's JavaScript and wasm are not downloaded at all | the import is dynamic, after the WebGPU check |
| P14 | The files in a folder named after their version (`/v/`, `/player-build/`) are kept by Cloudflare near the visitor, whatever their type | a cache rule of the zone `keepcalm.fun`, "HiraHira: versioned files of the game and the players", made by hand on 2026-12-28 for the three sites. It obeys `_headers`. A change of header alone leaves the address as it is: purge the cache after it |

### 2.2 Accessibility

| # | Requirement | Measure |
| --- | --- | --- |
| A1 | Lighthouse Accessibility on every page, and Best Practices on the pages of 2.1 | ≥ 95 |
| A2 | Text contrast, every pair of text and background colours | WCAG AA: 4.5:1, 3:1 for text ≥ 24 px or bold ≥ 18.66 px; smoke test on `/`, `/app`, `/statistics`, `/status`, a flower of each season and every page of the Amiga and MSX sites, light and dark |
| A3 | One `<h1>` per page and no skipped heading level | checked by the smoke test |
| A4 | Landmarks: a `<header>` with the `<nav>`, one `<main>`, a `<footer>` | checked by the smoke test |
| A5 | Every image has an `alt`: descriptive for content, empty for decoration | `web/smoke/pages.test.mjs` |
| A6 | Japanese words are marked `lang="ja"`, so that screen readers and fonts treat them as Japanese | in the templates |
| A7 | The game page `/play` keeps a text alternative: the controls in words, and the card when WebGPU is missing | in the template |

### 2.3 Keyboard

| # | Requirement | Measure |
| --- | --- | --- |
| K1 | The first Tab on every page with a navigation shows a skip link; Enter on it moves the focus into `<main>`. `/play` has no navigation to skip: the game's canvas takes the focus as soon as it starts | smoke test |
| K2 | Every interactive element shows a visible focus ring with `:focus-visible`, at least 2 px, contrast ≥ 3:1 with the background | in the stylesheet |
| K3 | The navigation menu on phones opens and closes with the keyboard (Enter, Esc) and returns the focus to its button | native `popover` |
| K4 | Every blossom card opens with Enter or Space and closes with Esc or its close button | native `popover`, smoke test |
| K5 | No keyboard trap: Tab always leaves a popover | native `popover` |

### 2.4 Motion

| # | Requirement | Measure |
| --- | --- | --- |
| M1 | With `prefers-reduced-motion: reduce` nothing animates: no smooth scroll, no entrance animation, no view transition | smoke test |
| M2 | Smooth scrolling only under `prefers-reduced-motion: no-preference` | in the stylesheet |
| M3 | The figures arrive with the page's scroll (`animation-timeline`) only under `no-preference` and where supported, and are whole in the middle of the window; elsewhere they are still and whole. The bars of the months never move, and the line of today is in its place | smoke test |
| M4 | Nothing of the first screen moves | in the stylesheet |

### 2.5 Layout

| # | Requirement | Measure |
| --- | --- | --- |
| L1 | No horizontal scroll and no text cut, code included, from 320 to 5120 px | smoke test, 11 sizes |
| L2 | The navigation stays usable under 1000 px: the plates' numerals leave the bar and the contents stay in their menu | smoke test at 390 |
| L3 | Touch targets of the navigation and of the blossom cards | ≥ 44 × 44 px |
| L4 | Components adapt to their container, not only to the window (container queries) | in the stylesheet |
| L6 | No text stands on another, also with letters twice as big and with a wider font | smoke test, 11 sizes from 320 × 568 to 5120 × 2880 |
| L7 | The menu is a solid band as wide as the window, and an anchor opens its section right under it | smoke test |
| L5 | Printing `/` gives the atlas on A4: plates, controls, menu and the 24 blossoms, without navigation or buttons | print stylesheet |

### 2.6 Search and sharing

| # | Requirement | Measure |
| --- | --- | --- |
| S1 | Lighthouse SEO on `/` | 100 |
| S2 | `/` has a title, a description, a canonical URL, Open Graph and Twitter cards, and schema.org `VideoGame` data | in the template |
| S3 | `/play`, `/status` and `/404` are `noindex` | in the templates |
| S4 | Unknown paths answer with status 404, not with the landing page | `404.html`, smoke test |
| S5 | `sitemap.xml` lists `/`, `/app`, `/statistics` and the 24 flowers with their images; `robots.txt` points to it | `web/smoke/pages.test.mjs` |
| S7 | `/`, `/app`, `/statistics` and the flowers have a Markdown version with the same texts, `noindex`; `/llms.txt` lists them | `web/smoke/pages.test.mjs` |
| S6 | Every page names its icons: `favicon.svg` (the game's sakura, vector), `favicon.ico` (16, 32, 48 px) for browsers without SVG favicons, `apple-touch-icon.png` (180 px on washi); the main site also `site.webmanifest`, with 192 and 512 px icons and a maskable one, screenshots and the Today shortcut: the app opens on `/play` (ADR 0052) | in the templates; the raster icons drawn from the SVGs by `scripts/site-icons.sh` |

### 2.7 Correctness and upkeep

| # | Requirement | Measure |
| --- | --- | --- |
| C1 | The blossoms, their names, species and colours, the seasons, the menu rows, the paces, the title screen's choices and the controls come from the game's code; the site's own words (kanji, flowering months, descriptions) are keyed by the catalogue and must cover it exactly | the templates, which stop the build, and `web/smoke/pages.test.mjs` |
| C2 | The committed pages are exactly what Zola writes | `make site-check`, in CI |
| C3 | No JavaScript error and no console error on any page | smoke test |
| C4 | `play.html` without WebGPU shows the card and links to `/status` | smoke test |
| C5 | `status.html` fills in every check | smoke test |
| C6 | The code that writes the game's data and the blossoms' pictures has 100% coverage of lines, regions and functions, like the rest of the workspace (ADR 0005) | `cargo llvm-cov` in CI |
| C7 | The smoke test runs in CI when the site, the game's data or the smoke test change, and is part of `ci-ok` | `.github/workflows/ci.yml` |
| C9 | The numbers in the plates are those of the code, of the Amiga's painting, sprites, pond and disks, of the data of the MSX's ROM, and of the decisions | `web/smoke/pages.test.mjs` |
| C8 | The smoke test takes less than one minute on a CI runner, browser installation excluded | CI log |

## 3. How it is built

- **The game's data.** `hirahira-assets site` (`crates/hirahira_assets/src/site.rs`) writes `site/data/game.json`: the rules, the seasons with their months and blossoms, the menu, the title screen's choices, the keys of every platform from `hirahira_controls`, the table the games read, and the statistics' lists. It also draws the blossoms' SVGs.
- **Zola.** The project is in `site/`: the site's own words in `data/*.toml`, keyed by the game's names, the pages in `templates`, the stylesheets in `styles`, the Amiga and MSX sites' in their `amiga` and `msx` folders, what these two share in `machine`. `make site` (`scripts/site.sh write`) writes the pages into `web/site`, `web/amiga` and `web/msx`, where they are committed; `make site-check` says which are out of date. The address of every linked file carries the fingerprint of its content. A blossom without its note, a note without its blossom and a menu's row without its words stop the build.
- **Blossom images.** Each blossom is drawn from its rig: every element is the shape's Bézier outline, placed with the same pose the renderer gives the open flower at rest, and filled with the three-colour gradient of the shader (base, body at 45%, tip) and its darker rim, under the season's light. The brush texture of the shader is not reproduced: an SVG filter for it would cost more to paint than the images weigh.
- **Fonts.** Newsreader, Hanken Grotesk and Shippori Mincho on the three sites (ADR 0051, 0053), Shippori Antique on the main site's `/play`, as WOFF2 subsets with the macron vowels of the romanised names, by `scripts/site-fonts.sh`.
- **Platform features.** Cross-document view transitions declared inline in each page's `<head>`; native `popover` with `popovertarget` for the contents and the blossom cards; view timelines for the figures, under `prefers-reduced-motion: no-preference`; MathML for the curve's formula; speculation rules for the flowers' pages; `@layer`, nesting, container queries, `text-wrap: balance` and `pretty`. Each is a progressive enhancement: without it the page still works and shows everything.
- **Smoke test.** `web/smoke/smoke.mjs`, with Playwright pinned in `web/smoke/package-lock.json`, serves `web/site`, `web/amiga` and `web/msx` the way Cloudflare Pages does (pretty URLs, `404.html` with status 404) and checks the pages in Chromium.

### 3.1 The move to Zola

Decided on 21 December 2026 and done on 23 December (issue #98). Before, a Rust program, `hirahira_site`, filled the templates. Zola first assembled the same pages beside it, and a comparison in CI proved them identical, for both sites, but for the fingerprints in the addresses; then the program was removed. Its checks of the pages and of the site's words are now in `web/smoke/pages.test.mjs`, which needs only Node. The MSX site (section 6) started here.

## 4. Out of scope

- Translations: the site is in English, like the game.
- Analytics and cookies: there are none, and none are planned.
- A service worker or offline play.

## 5. The Amiga site

The Amiga 1200 version (ADR 0024) is presented at <https://amiga.hirahira.keepcalm.fun>, on a Cloudflare Pages project of its own, `hirahira-amiga`. The main site links to it from its footer and its questions.

| Page | Path | Purpose | Indexed |
| --- | --- | --- | --- |
| Landing | `/` | what the Amiga version is, three plates (the falling pair, the pond, the disks: ADR 0053), captures of the four seasons, what it needs, the controls, the two disks with their sizes and SHA-256, how to run it on a real A1200, in WinUAE, FS-UAE, Amiberry and Copperline, with Kickstart 3.1 or AROS | yes |
| Player | `/play` | the game in Copperline, in the browser, in a frame, with the controls | no (`noindex`) |
| Not found | any other path | an AmigaOS requester asking for the missing volume, served with status 404 | no (`noindex`) |

**The same project, the same floor.** `scripts/site.sh` writes `web/amiga` too, with the templates in `site/templates/amiga`, on the styles of the atlas: the Amiga and MSX sites are its supplements (ADR 0053), with what they share in `site/templates/machine` and `site/data/machines.toml`. The fonts are copied from `web/site`, so they cannot drift. The icons are the Amiga site's own: the same sakura as the main site's favicon, redrawn as 32 × 32 pixel art (`web/amiga/favicon.svg`). The seasons and their blossoms come from the catalogue, the field and the rules from the core, the keys from `hirahira_controls`. `make site` and `make site-check` cover both sites; the smoke test checks both, with the requirements of section 2 that apply: one `<h1>`, landmarks, skip link, nothing cut or overlapping at the eleven sizes, contrast, the weight of the first load, the phone menu, reduced motion, sized and described images, the 404. The captures are real, taken in Copperline by `scripts/amiga-site-images.sh`.

**The disks are those of the commit published.** The CI's `amiga-site` job downloads our llc (`amiga/tools/llc.sh`), plays the reference game with `make -C amiga game-demo` (the fingerprint must be the Mac's), builds the disks with `make -C amiga adf`, and `scripts/build-amiga-site.sh` writes the site to publish in `web/amiga-dist`: the disks with their `disks/SHA256SUMS`, written by `sha256sum`, the pages again with the disks' sizes and those checksums (`scripts/site.sh amiga`), and the player. The `deploy` workflow publishes that artifact, from the CI run of the same commit, as it does with the browser version: no disk is committed, none is built twice. The committed pages, written without the disks, point to `SHA256SUMS` instead of the checksums.

**The player.** Candidates, checked on 19 December 2026:

| Emulator | AGA and 68020 | Boots without a Kickstart | Licence, hosting | Upkeep | Size | HiraHira |
| --- | --- | --- | --- | --- | --- | --- |
| **Copperline 1.4.0, web player kit** (`tools/publish-web`) | yes: the A1200 profile, 68EC020 and 2 MB of Chip RAM | yes, its bundled AROS ROM; the kit's A1200 is vetted against it | GPL-3.0-or-later; the page names the source and the commit in its About box and carries the licences of Copperline and AROS (APL 1.1) | releases every week or two | one HTML file with everything inside: 5.6 MB with both disks, 4.3 MB compressed | the emulator the game is made and tested in: see below |
| vAmigaWeb 6.0.1 | AGA since August 2026 (Lisa incomplete), A1200 preset with a 68020 | yes, AROS ROMs inside | GPL-3.0, a whole web app to host or link | active | an app of several files | as an A1200 with AGA and AROS, disk 1 loaded: the screen stayed grey for 60 s in headless Chromium; not pursued |
| SAE, Scripted Amiga Emulator | AGA since 0.9.0 (2016) | AROS | GPL | no release since 2019 | JavaScript, slow | not tried: unmaintained |
| PUAE (libretro) in EmulatorJS | yes | built-in AROS | GPL-2.0 core, GPL-3.0 frontend | active | a core of several MB and the frontend | not tried: Copperline does the same with the emulator we already trust |

The choice is Copperline's kit: the emulator of every test of the Amiga game, one self-contained file that needs no server configuration, built in CI from the tagged release the `amiga` job already installs (1.4.0, commit `730b0d0`), with the AROS ROM and both disks inside. The page `/play` frames it, so that the site's header, the controls and the notices stay around it; the frame is the kit's own page, so the emulator stays a separate program, as ADR 0024 requires, and the CI checks it with Copperline's `tools/check-web-kit.mjs`.

**The domain.** The deploy creates the project on its first run, like `hirahira`, and then runs `scripts/cloudflare-pages-domain.sh`, which attaches `amiga.hirahira.keepcalm.fun` to the project and adds its proxied CNAME to `hirahira-amiga.pages.dev`, once. Without the permissions (Pages edit, Zone read, DNS edit), it emits a warning with the step to do by hand and the deploy stays green.

## 6. The MSX site

The MSX2++ version (ADR 0038) is presented at <https://msx.hirahira.keepcalm.fun>, on a Cloudflare Worker of its own, `hirahira-msx` (issue #110, ADR 0054). The three sites link to one another.

| Page | Path | Purpose | Indexed |
| --- | --- | --- | --- |
| Landing | `/` | what the MSX version is, three plates (the palettes, a sprite, the cartridge: ADR 0053), captures of the four seasons, what it needs, the controls, the ROM with its size and SHA-256, how to run it in the openMSX that emulates the V9968 and on a real MSX | yes |
| Player | `/play` | the game in webBlueMSX+, in the browser, in a frame, with the controls | no (`noindex`) |
| Not found | any other path | the screen of MSX BASIC, "File not found", served with status 404 | no (`noindex`) |

- **The pages** are in `site/templates/msx`, the words in `site/data/msx.toml`. The styles, the header, the cover and the seasons are shared with the Amiga site (ADR 0053).
- **The captures** are real: `scripts/msx-site-images.sh` plays the reference game in openMSX and keeps each season at its fullest, every dot doubled, without loss.
- **The ROM is that of the commit published.** The CI's `msx-site` job builds it, and `scripts/build-msx-site.sh` writes the site to publish in `web/msx-dist`, with `rom/SHA256SUMS` and the page with that checksum. The `msx` job plays the reference game with a ROM built from the same source; `deploy` publishes only after a green run.
- **The player** (27 December 2026, issue #95) is webBlueMSX+ 0.1.1, blueMSX+ compiled to WebAssembly by fuujii256, GPL-2.0-or-later: the only emulator of the V9968 for the browser that was found. It starts a turbo R with the free C-BIOS and the V9968 on a cartridge in slot 2, runs in one thread and needs no special headers.
  - **Built from source.** `scripts/build-msx-player.sh` builds commit `7466d1f` with Emscripten 7.0.3, in 20 s on the Mac, 5 MB to download. The CI keeps the result in its cache.
  - **Our page around it,** `msx/player/index.html`, loads the ROM and gives touch screens a joystick. It is part of the player and under the same licence. `/play` frames it, so the emulator stays a separate program, as ADR 0024 requires. The licences and the complete source (`player-source.tar.xz`, 6 MB) are beside it.
  - **Checked at every build** (`web/smoke/msx-player.mjs`): the core's ROM must write the Mac's fingerprint on the screen, and the game's ROM must show its painting and answer to a touch button.
  - **Not checked against it:** the game's timing and its music, which are tested in openMSX.
  - **Statistics** as on the Amiga's page: only how long the page was open, as `msx-web` (ADR 0034).
  - **Without a network,** and as an app of its own, like the Amiga's: `/play` frames the copy in `/player-build/<fingerprint>/` (ADR 0052).
- **Not tried on hardware.** The page says so.
