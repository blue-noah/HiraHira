# HiraHira

An arcade falling-block puzzle game with matching blossoms and chain combos.

The design is in the design document; the architectural decisions in [`docs/adr`](docs/adr/README.md).

## Structure

| Path | Content |
| --- | --- |
| `crates/hirahira_core` | the rules: deterministic, `no_std`, without dependencies or allocations |
| `crates/hirahira_garden` | the flower catalogue: arenas, seasons, flowers and their rigs, with the legibility rules as tests; `no_std` |
| `crates/hirahira_controls` | the keys: one table for every platform, read by the games and by the website; `no_std`, without dependencies |
| `crates/hirahira_game` | the application: session at 60 ticks per second, scene, animations and touch gesture recognition |
| `crates/hirahira_render` | drawing with wgpu: layout, petal poses and rig ghosts, tessellator, brushstrokes, backgrounds that arrive later and WebP decoding for macOS |
| `crates/hirahira_audio` | the audio: generative music and synthesised effects, output with cpal |
| `crates/hirahira` | the app for macOS and the browser with winit: composition root, keyboard, mouse, touches, platforms |
| `crates/hirahira_assets` | the tool that prepares the backgrounds, and the assets of the Amiga and of the MSX proof of concept |
| `site/` | the websites as a Zola project: templates, stylesheets, the sites' own words and the game's data |
| `web/site` | the website: the generated pages, fonts and images (plan `docs/plans/site.md`) |
| `web/smoke` | the website's smoke test in Chromium, with Playwright |
| `web/worker` | the service worker that keeps the game for when there is no network, and the one that removes it (ADR 0052) |
| `web/cloudflare` | the three sites on Cloudflare (ADR 0054): the configuration and the code of the Workers, and the endpoint of the anonymous statistics (ADR 0034) |
| `web/stats` | the tests of the statistics' page script and endpoint, with Node's own test runner |
| `assets/art` | source backgrounds and concept sheet, with the brief to regenerate them |
| `assets/build` | backgrounds ready for the game: WebP for macOS, and smaller ones for the browser in `web/` |
| `amiga` | the version for the Amiga 1200 AGA, in Rust: the game on an ADF disk, the fixes to LLVM's m68k backend, the Rust probe and "hello AGA" (ADR 0024) |
| `msx` | the version for the MSX2++ with the V9968: the game in Rust (`hirahira-msx`), and the proof of concept, a MegaROM in C and assembler (plan `docs/plans/msx-port.md`, ADR 0038) |
| `docs/adr` | architectural decisions |

You can play in the browser at <https://hirahira.keepcalm.fun/play>, with WebGPU: Chrome or Edge, Safari 26 or later, Firefox where WebGPU is enabled. Without WebGPU the page explains it instead of opening the game (ADR 0023). The home page <https://hirahira.keepcalm.fun> presents the game in English. The site updates itself at every merge into `main` (ADR 0015).

## Commands

```sh
cargo run --release -p hirahira              # play on macOS
./scripts/build-web.sh && python3 -m http.server -d web/dist 8080   # play in the browser, locally
cargo run --release -p hirahira_render --example snapshot -- /tmp/frames   # frames as PNG; then width, height, season, blossoms and one tick
cargo run --release -p hirahira_render --example gallery -- /tmp/board.png   # all the vector images, large
cargo run --release -p hirahira_render --example catalogue -- /tmp/catalogue  # the flowers of every season, in the field and enlarged
cargo run --release -p hirahira_render --example menu -- /tmp/menu       # the menu in every season, and with two test arenas
cargo run --release -p hirahira_render --example season -- /tmp/seasons    # the wave of the season changes, eight frames per change
cargo run --release -p hirahira_render --example scores -- /tmp/scores     # the high scores: the Scores petal, the tables, the HI, the initials
cargo run --release -p hirahira_audio --example listen -- /tmp/sounds       # 45 s per season as WAV
cargo test                                   # tests
cargo llvm-cov --workspace --exclude hirahira --ignore-filename-regex '(gpu\.rs|speaker\.rs|/examples/)'   # coverage (100%)
cargo mutants --package hirahira_core        # mutation testing of the core
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
./scripts/build-backgrounds.sh                # regenerates the backgrounds for macOS and the browser (needs magick)
uv run scripts/glyphs.py                      # regenerates the menu letters from EB Garamond (ADR 0021)
make site                                     # needs Zola: rewrites the website's pages and blossom pictures in web/site, and the Amiga and MSX sites in web/amiga and web/msx
make site-check                               # fails if web/site, web/amiga or web/msx is not what Zola writes, as in CI
npm ci --prefix web/smoke && node web/smoke/smoke.mjs   # the smoke test of the three websites in Chromium
make lighthouse                               # Lighthouse and the Core Web Vitals of the three websites, as in CI; URL="https://hirahira.keepcalm.fun/" for a page online, DESKTOP=1 for a computer
scripts/mac-app.sh                             # HiraHira.app for Macs with Apple silicon, and its zip, in target/mac
scripts/ios-simulator.sh                       # the game in the iPhone simulator, with a picture and its telemetry
node web/smoke/keys.mjs                        # every key pressed in the browser game, after scripts/build-web.sh
node web/smoke/gestures.mjs                    # every touch gesture in the browser game, at the pixel density of an iPhone
node web/smoke/offline.mjs                     # the game without a network and its updates (ADR 0052), in Chromium and WebKit, after scripts/build-web.sh
node web/smoke/offline-player.mjs web/msx-dist # the MSX or the Amiga player without a network, after the scripts that build their sites
node --test web/smoke/pages.test.mjs           # the checks of the pages that need no browser
node web/smoke/reference.mjs                   # the reference game of the rules in WebAssembly: the fingerprint must be the Mac's
node --test web/stats/client.test.mjs web/stats/endpoint.test.mjs   # the statistics' script and endpoint (ADR 0034)
scripts/stats-query.sh days                   # the anonymous statistics: days, minutes, gpus, platforms, openings, screens, languages or SQL (token in the environment)
./scripts/site-fonts.sh                       # the website's font subsets (needs uv and the network)
./scripts/site-images.sh                      # the website's season captures, social picture and pond, from the game (needs magick and the GPU)
uv run --no-project --with pillow==11.3.0 scripts/site-pixels.py   # the ports' blossom in the atlas, as SVG
uv run --no-project --with pillow==11.3.0 scripts/site-pond.py     # the layers of the Amiga's pond, for its site
python3 scripts/amiga-plates.py --disks . <folder of the disks> > site/data/amiga-disks.json   # the maps of its floppies
./scripts/amiga-site-images.sh                # the Amiga site's captures, from the game in Copperline (needs magick)
./scripts/msx-site-images.sh                  # the MSX site's captures, from the game in openMSX (needs magick)
scripts/build-amiga-site.sh amiga/build <Copperline checkout>   # the Amiga site to publish, with the disks and the player
scripts/build-msx-player.sh <folder>       # the MSX player for the browser, from its pinned source (needs Emscripten 7.0.3)
scripts/build-msx-site.sh msx/build/hirahira-game.rom <folder of the player>   # the MSX site to publish
```

## In the browser

`./scripts/build-web.sh` prepares the game for the browser in `web/dist` (ADR 0009). It needs:

- the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`);
- `wasm-bindgen-cli` 0.2.131, the same version as in `Cargo.lock` (`cargo install wasm-bindgen-cli --version 0.2.131`);
- optionally, binaryen's `wasm-opt` (`brew install binaryen`), which takes about 0.45 MB off the wasm. If it is missing, the script warns and the package works all the same, only heavier. With `HIRAHIRA_WASM_OPT=required`, as in CI, its absence is an error.

The `web` profile optimises for size (`opt-level = "z"`). The wasm weighs about 0.55 MB, 0.21 MB with brotli: in the browser there is only WebGPU, without the WebGL 2 fallback (ADR 0023). The menu is written in EB Garamond, under the SIL Open Font License: the licence is in `assets/fonts/OFL.txt` and the package publishes it in `licenses/EBGaramond-OFL.txt` (ADR 0021). The backgrounds are not in the wasm: they are WebP files in `web/dist/backgrounds`, and the game downloads them after it has started, the one of the initial season first (ADR 0017).

## Why the site is built this way

The website in `web/site` is plain HTML and CSS, with a few lines of script, and no JavaScript framework or bundler. The plan with its measurable requirements is in [`docs/plans/site.md`](docs/plans/site.md).

- **Written from the game's data.** The blossoms, their names, species and colours, the seasons, the menu and the title screen come from the same crates the game uses, and the blossom pictures are drawn as SVG from their rigs. [Zola](https://www.getzola.org) assembles the pages from the project in `site/`, and `make site-check` fails in CI when the committed pages differ from what it writes, so the site cannot drift away from the game. The site's own words, kanji, flowering months and descriptions, are keyed by the catalogue and its tests check that they cover it exactly; the keys come from `crates/hirahira_controls`, the table the games read.
- **The platform instead of libraries.** The phone menu and the blossom cards are native popovers; pages change with cross-document view transitions; the plates of the home page are SVG and MathML written from the game's data, and arrive with the scroll without a script (ADR 0051); layout uses cascade layers, nesting and container queries. Each is a progressive enhancement, and nothing moves when the system asks for reduced motion.
- **Accessible first.** A skip link, a visible focus ring, landmarks, one heading per level, AA contrast with colours defined in oklch, and every control reachable with the keyboard.
- **Light.** Before the pictures of the game, the home page loads in 100 KB, 62 of them for five self-hosted fonts cut to the characters the pages use; images in AVIF, WebP and SVG, sized for phones and screens; files whose address carries their fingerprint are cached for a year. Without WebGPU, `/play` downloads none of the game's code.
- **Easy to read for machines.** Every flower has its page; the texts are also in Markdown, listed in `/llms.txt`; the pages carry schema.org data and `sitemap.xml` comes from the same data.
- **Honest answers.** `/status` checks live what the game needs from the browser and says what to do when something is missing; an unknown address answers 404 with its own page, instead of the landing page with 200; printing the home page gives the atlas on A4.
- **Tested in a browser.** `web/smoke/smoke.mjs` serves the site the way Cloudflare does and checks every page in Chromium, in CI.

## Amiga

The version for the Amiga 1200 AGA with 030 is in `amiga/` (ADR 0024, plan `docs/plans/amiga-port.md`), all in Rust. There is the first playable version, `amiga/hirahira-amiga`, on an ADF disk: the field on the season's painting, with kakejiku and ema, score and next pairs, and the season change, with the desktop's music, effects and ambience played by Paula (ADR 0031). It opens on the koi pond (ADR 0039): the arrows or the joystick choose a petal, Return or fire confirms; Play opens a card with the endless game and today's garden, whose date the player gives if the machine has no clock (ADR 0040); Settings has the sound and the pace, Scores the five best seasons and, with left or right, the best of today's garden, all kept in `HiraHira.sav` on the game's disk, or until the game quits if the disk is write-protected. You play with the keyboard, as below but with only the arrows to move, or with the joystick, where fire rotates; M turns the sound off and on, D opens the service ema, a washi tablet with what each field costs, then its second page, then closes it (ADR 0035), P pauses, with a card that says how to resume, Q asks before quitting, on a washi card below the ema (Y or Return go back to the pond, N or Esc to the game), and Esc, or the joystick's two buttons pressed together, opens a menu to resume, to switch the sound or to quit, which the joystick can answer too (ADR 0026); Quit on the pond leaves the game. While you play, the game stops the rest of the system and drives the chipset itself, giving the machine back at every season change and when it quits (ADR 0030); `HiraHira SYSTEM` from the CLI keeps the system running all the time, as before. While it loads, the game shows Hana-fubuki: a storm of the season's petals swirling on a dual playfield, which paints an ensō as the work goes on, with the time left, while the loading theme plays; at a season change, the washi (ADR 0036); the petals of a bloom burst one after the other, as on the desktop (ADR 0032). The painting breathes: a very faint wave of light, ±3 %, runs down it every ten seconds or so, warmer in summer and in autumn, cooler in winter, written by the copper at every field; the water of its pond or stream ripples, and every twelve seconds a gust bends the blossoms at the top of the columns and carries something of the season across the air (ADR 0037). `HiraHira PLAIN` leaves the loader out. The program on the disk is crunched and unpacks itself. `HiraHira LOG` sends the timeline of the start to the serial port, at 9600 baud: a line `HH <milliseconds> <phase> [key=value ...]` for every phase, with the bytes read and the memory in use, free and at its lowest; in the emulator the lines go to its console, and `make -C amiga timeline` prints them. "hello AGA" from step 2, in C, is still there.

The Amiga version has its own site, <https://amiga.hirahira.keepcalm.fun>, with both disks, their checksums, how to run them and a player in the browser, Copperline compiled to WebAssembly; the CI builds the disks and the deploy publishes them (plan `docs/plans/site.md`, section 5).

The game comes on two disks. **Disk 1**, `hirahira.adf`, boots and plays alone. The program is in two parts (ADR 0045): `HiraHira`, 51 KB, is only what it takes to show the loader, so that a picture is there 7 s after the machine is turned on; while the petals fly it reads `HiraHira.gme`, with the sounds, whose theme starts at once, the game itself and the title screen's pictures (ADR 0036 and 0039). `HiraHira.dat` holds the seasons. **Disk 2**, `hirahira-extra.adf` (volume `HiraHiraExtra`), is optional and holds extra animation frames: today the sway and the lean of the falling pair, as on the desktop. The game looks for it once the first season has arrived, next to the executable and then in any drive, without asking for it; if it is not there, the game plays as with disk 1 alone, and the pair falls straight. Disk 1 stays in its drive, because the game reads the seasons from it while you play, and the game never asks to swap disks: on an A1200 with only the internal drive, disk 2 can be used only by copying the game to the hard disk, `HiraHira`, `HiraHira.snd`, `HiraHira.dat` and `HiraHira.ext` (the file of disk 2) in the same drawer. With an external drive, disk 2 goes in DF1:. It needs:

- docker or podman: GNU binutils' ld for m68k is in an image of our own, vlink and bebbo's amiga-gcc in an amd64 image pinned by digest;
- our llc, with the fixes to LLVM's m68k backend: `amiga/tools/llc.sh` downloads it from the releases of [blue-noah/llvm-m68k-builds](https://github.com/blue-noah/llvm-m68k-builds), which has the patches. To try a new patch, `LLC=` takes an llc built there;
- Rust nightly, the one in `amiga/hirahira-amiga/rust-toolchain.toml`, with `rust-src`; uv for the disk's amitools;
- [Copperline](https://github.com/CopperlineHQ/Copperline) to try it: `brew tap copperlinehq/copperline https://github.com/CopperlineHQ/Copperline`, `brew trust copperlinehq/copperline` and `brew install copperline`, or the release's `.dmg`. It starts with the included AROS ROM; for a real Kickstart, `rom` in `amiga/a1200.toml`.

```sh
make -C amiga amiga        # builds amiga/build/hello, a Hunk executable
make -C amiga run          # starts it in Copperline, on the A1200 with 030 at 50 MHz
make -C amiga check        # windowless: screen equal to the painting, pixel by pixel, and exit with 0
make -C amiga rust-probe   # the Rust probe on m68k: it fails today, because of LLVM's backend
make -C amiga rust-probe-patched  # the same probe with our llc (amiga/tools/llc.sh): it passes
make -C amiga game         # the game, amiga/build/game/HiraHira, crunched, with its data files, and what is in the part that shows the loader; EXTRAS=0 leaves out the file of disk 2
make -C amiga game-run     # starts it in Copperline; GAME_ARGS=DEMO makes it play by itself, GAME_ARGS=SYSTEM keeps the system
make -C amiga game-demo    # windowless: the game plays the reference game, exits with 0 if the fingerprint matches
make -C amiga adf          # the bootable disk amiga/build/hirahira.adf and the optional amiga/build/hirahira-extra.adf
make -C amiga keys         # presses every key of the keymap, and the joystick, in the game, and checks what each did
make -C amiga timeline     # the start from the floppy, phase by phase: time and memory; MACHINE=a1200-stock.toml, KICKSTART=...
copperline --config amiga/a1200.toml --floppy-speed 0 amiga/build/hirahira.adf   # starts it from disk 1 alone
copperline --config amiga/a1200.toml --floppy-speed 0 --floppy-drives 2 \
    --insert-disk-after 0 DF1 amiga/build/hirahira-extra.adf amiga/build/hirahira.adf   # with disk 2 in DF1:
uv run amiga/tools/background.py assets/art/backgrounds/garden-spring.jpeg \
    amiga/hello/garden-spring.bin amiga/hello/garden-spring.png   # regenerates the 192-colour painting
```

## MSX

The version for HRA!'s MSX2++, with the V9968 VDP, is in `msx/`, with the plan `docs/plans/msx-port.md` and ADR 0038. The game is in Rust, compiled for the Z80 by rust-z80; it can be played, with the four seasons, today's garden, a menu with the settings, the best scores of the session, and the music on the OPLL or on the PSG. The arrows or A and D move, up, space or X rotate, Z rotates the other way, down or S drop, P pauses and resumes, M switches the sound, Esc or Q ask whether to leave; the joystick in port 1 plays too. The V9968 may be built in (98h) or on a cartridge (88h). A second ROM plays the core's reference game, whose fingerprint must be the Mac's. The proof of concept is a 128 KB MegaROM in C and assembler, on SCREEN 8 with the V9968's extended palette. It shows the spring painting, the blossoms converted from the Amiga's cells, and the falling pair and the petals as sprites of mode 3, and plays a tune on the PSG. On a V9958 it shows a message instead.

It needs SDCC (`brew install sdcc`) and buppu3's fork of openMSX, which emulates the V9968. The script builds the fork and makes C-BIOS machines with the V9968; no system ROM of a real MSX is used:

```sh
msx/tools/openmsx-v9968.sh ~/openmsx-v9968   # prints OPENMSX=… OPENMSX_HOME=… to export
msx/tools/rust-z80.sh                        # the Rust compiler for the Z80, in ~/.cache/hirahira/rust-z80
make -C msx play         # the game, in openMSX (MACHINE=C-BIOS_MSX2+_EU_V9968 for 50 Hz)
make -C msx game-check   # the reference game through its controls: score, field and screen
make -C msx keys-check   # every key of the keymap and every contact of the joystick, pressed in the ROM
make -C msx timeline     # when each phase of the start and of a game comes, the memory, the frames skipped
make -C msx sound-check  # the notes and the tempo of the music, recorded from openMSX (needs numpy)
make -C msx core-check   # the ROM in Rust: the fingerprint, and the time of the ticks
make -C msx poc      # msx/build/hirahira-poc.rom
make -C msx run      # at 60 Hz (MACHINE=C-BIOS_MSX2+_EU_V9968 for 50 Hz)
make -C msx check    # screenshots, tune and times; the screen compared with the converter's
```

## Game controls

| Action | Keys |
| --- | --- |
| Move | ← → or A D |
| Rotate clockwise | ↑ or X |
| Rotate anticlockwise | Z |
| Drop faster | ↓ or S |
| Open the menu, pausing | Esc |
| Mute or unmute the audio | M |
| Pause or resume | P |
| Quit, after a question | Q |

## The title screen

The game opens on the title screen, a koi pond seen from above at dusk (ADR 0028). The choices are five large petals floating on the water: Play starts the game, Today opens today's garden (ADR 0040: 100 pairs, the same for everyone, new every day at midnight UTC, with a table of its own), Settings opens the menu in front of the pond, Scores shows the high scores, and Quit asks before quitting, like Q. The chosen petal is brighter, in slow ripple rings, and a koi swims to it and nudges it.

| On the title screen | Keys |
| --- | --- |
| Choose the petal | ↑ ↓ or W S, or ← → |
| Confirm it | Enter or space, or a click or a tap on the petal |
| In the scores, the table for fewer or more blossoms | ← → or A D, or a click or a tap on ‹ ›, or a swipe sideways |
| Back from the settings or the scores | Esc |
| Mute or unmute the audio | M |
| Quit, after a question | Q |

## The menu

Settings on the title screen opens the menu, a hanging scroll, and during the game Esc opens it too. The game starts in today's real season at the arena's location: in December the Japanese garden is in winter (ADR 0022). Each row has its name and value written in English, and an image below. The chosen row has full-strength words, the little flower in the margin and the ‹ › marks around the value; the others are faded.

| Row | Values | What it shows |
| --- | --- | --- |
| Blossoms: the flowers in play | from 2 to 6 | the season's six flowers: those in play open, the others closed as buds |
| Pace: the speed | Breeze, Gentle, Steady, Brisk, Storm | a petal falling down a column, more or less quickly, and from 1 to 5 leaves |
| Garden: the arena, only when there is more than one | the name of the place | a dotted atlas: the continents in small dots, one point per arena, a little flower on the chosen one |
| Ambience: the ambient sounds | On, Off | a little bird on the branch, which falls asleep when they are off |
| Sound: all the audio, like M | On, Off | |
| Statistics: anonymous statistics, only in the macOS app | On, Off; Off until you turn it on | |
| Play | | a pair of flowers coming down |

| In the menu | Keys |
| --- | --- |
| Choose the row | ↑ ↓ or W S |
| Change the choice | ← → or A D; on Garden, the nearest arena to the west or to the east |
| Play, from the Play row | Enter or space |
| Turn on or off, on the Ambience, Sound and Statistics rows | Enter or space |
| Go back to the game, or to the pond | Esc |
| Mute or unmute the audio | M |
| Quit, after a question | Q |

Q asks "Quit HiraHira?" during the game, in the menu and on the title screen alike, on a small scroll with the rows Yes and No (ADR 0026). Y, Q again or Enter quit; N or Esc go back to where you were. On macOS the app closes, as when the window is closed; in the browser a page cannot close itself, so the landing page comes back. The arrows move the marker, and the mouse and a tap work as in the menu.

With the mouse, on macOS and in the browser, hovering over a row chooses it and a click does what a touch at the same point does, as below. During play the mouse does nothing.

The choices are remembered at once and come back in the next game (ADR 0013). If the flowers, the speed or the arena change, a new game starts when leaving the menu; otherwise the game resumes. Today's garden always resumes: the new choices are for the game after it.

On a touch screen, like an iPhone, you play with relative gestures over the whole screen, without drawn buttons (ADR 0019):

| Action | Gesture |
| --- | --- |
| Move | drag horizontally: one column for each cell the finger travels |
| Rotate clockwise | tap anywhere |
| Rotate anticlockwise | tap with two fingers |
| Drop faster | drag down and hold, until the finger lifts |
| Pause | automatic when the page goes to the background; a tap removes it |
| Open the menu, pausing | hold a finger still for a moment |

In the menu you touch the choice directly (ADR 0020): the ‹ › marks change the value, the value of Ambience or Sound turns them on or off, a flower becomes the last one in play, a leaf gives its speed, the little bird wakes up or falls asleep, a point on the atlas chooses its arena, Play or its pair start the game.

With the phone upright the tablet sits above the field, and the scroll hangs from it.

## High scores

As on the old arcade cabinets, the ten best seasons are kept with three initials, one table for each number of blossoms, from 2 to 6 (ADR 0027). A season runs from an empty field to a full one: the tablet shows its points, and "HI" below them is the best of the table for the blossoms in play. When the field fills and the season enters its table, the game pauses before the sweep and a scroll unrolls with the table, the season's row already in its place, for the initials. Once they are written, the row stays lit until Enter, and then the sweep goes on. A score equal to one already there goes below it. On the title screen the Scores petal shows the tables.

| Typing the initials | Keys | Touch |
| --- | --- | --- |
| Change the letter: A–Z, full stop, space | ↑ ↓ or W S | swipe up or down |
| Next letter; on the third, write them | → or Enter | tap |
| Previous letter | ← or Esc | |
| Play on, after writing them | Enter or Esc | tap |

Q during the initials asks before quitting, as everywhere; yes keeps the season with the initials as they are. The tables are saved beside the settings: in `~/Library/Application Support/HiraHira/scores.toml` on macOS, in the page's local storage in the browser. A damaged file never stops the game: what can be read is kept. On the Amiga there are the five best seasons, without initials, in `HiraHira.sav`.

## Statistics

The game counts, anonymously, how long games last and what plays them (ADR 0034). At the end of a game, or when the page is hidden, the browser page sends one small event to `/api/stats`, an endpoint of the `hirahira` Worker that writes it to Workers Analytics Engine: minutes played, seasons reached, a band of the score and of the median frame rate, the GPU's vendor and architecture, a band of the screen size, browser and system families with their major version, the game's version. When it opens, the page also says whether the browser has WebGPU, with the same families, the size of the screen and the browser's language (ADR 0043). No cookie, no identifier, no IP address, no User-Agent. With Do Not Track or Global Privacy Control no event is sent. The macOS app sends the same event only when Statistics is turned on in its menu, off by default; the Amiga site sends only how long its play page was open. The site's Statistics section says the same to the players. Visits, all of them, are counted by Cloudflare Web Analytics, without cookies.

`scripts/stats-query.sh` reads the events with the Analytics Engine SQL API: games per day, minutes, GPUs, platforms, or any SQL. It needs `CLOUDFLARE_API_TOKEN`, with Account Analytics Read only, and `CLOUDFLARE_ACCOUNT_ID` in the environment.

## Telemetry

For whoever works on the game, not for the players: when each phase of the start and of the play happens, and the memory in use. It is off unless asked for, and it goes nowhere but to the terminal or the browser's console; the anonymous statistics above are another thing.

- **macOS:** `HIRAHIRA_TELEMETRY=1 cargo run --release`, on the terminal. The milliseconds are counted from the start of the program.
- **Browser:** `/play?telemetry`, in the console. The milliseconds are counted from when the page was asked for, so the download counts.

Every version writes the same lines, `HH <milliseconds> <phase> [key=value ...]`, with the memory in bytes: `ram=` is the process's, `wasm=` the game's in the browser, `gpu=` the textures and buffers the drawing has asked for. While a game is played, `frames` says every ten seconds the frame rate, the frames over 25 ms and the longest one. `buttons`, `pause`, `sound`, `menu`, `question` and the like say what the keys have changed: the tests of the keys read them.

## License

Proprietary. All rights reserved. See [LICENSE](LICENSE).
