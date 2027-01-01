# Architecture decisions

| # | Decision |
| --- | --- |
| [0001](0001-rust-wgpu-winit-macos.md) | Rust, wgpu and winit; MVP on macOS only |
| [0002](0002-clean-architecture.md) | Layered clean architecture |
| [0003](0003-deterministic-core.md) | Deterministic core, without std and without allocations |
| [0004](0004-parametric-rules.md) | Parametric rules |
| [0005](0005-tests-and-quality-gate.md) | Tests and quality gate |
| [0006](0006-licence-and-dependencies.md) | Proprietary licence and dependencies |
| [0007](0007-asset-pipeline.md) | Backgrounds prepared in advance, in QOI |
| [0008](0008-synthesised-audio.md) | Audio synthesised in code |
| [0009](0009-browser-version.md) | Browser version in WebAssembly |
| [0010](0010-vector-blossoms.md) | Animated vector blossoms, with brush strokes in the shader |
| [0011](0011-abstract-slots.md) | The core knows slots, not blossoms |
| [0012](0012-catalogue-in-code.md) | The blossom catalogue is code |
| [0013](0013-settings.md) | Settings and saving |
| [0014](0014-seasonal-sounds.md) | Each season has its own sounds |
| [0015](0015-web-publishing.md) | Web publishing on Cloudflare Pages |
| [0016](0016-kakejiku-and-ema.md) | Field and panel as kakejiku and ema |
| [0017](0017-backgrounds-downloaded-separately.md) | In the browser the backgrounds are downloaded separately |
| [0018](0018-season-change-wave.md) | The season change is a wave of wind |
| [0019](0019-touch-gestures.md) | Touch gestures and portrait layout |
| [0020](0020-touch-menu.md) | The menu by touch and with the mouse |
| [0021](0021-in-game-text.md) | Text in the game: vector letters from EB Garamond |
| [0022](0022-arenas-and-real-season.md) | The arenas, and the season the game starts with |
| [0023](0023-webgpu-only.md) | WebGPU only in the browser |
| [0024](0024-amiga.md) | Amiga 1200: Rust with system calls, 640×512 interlaced at 64 colours with the copper, Copperline |
| [0025](0025-shared-choreography.md) | A shared choreography, without floating point, and the reference games |
| [0026](0026-quit-key.md) | Q asks before quitting |
| [0027](0027-arcade-high-scores.md) | High scores, as on the old arcade cabinets |
| [0028](0028-title-screen-pond.md) | The title screen: the pond |
| [0029](0029-pond-sounds.md) | The sounds of the pond |
| [0030](0030-amiga-bare-machine.md) | The bare machine on the Amiga |
| [0031](0031-amiga-sound.md) | The sound of the Amiga: the desktop's music on Paula, with looped instruments |
| [0032](0032-petal-cascade.md) | The blossoms of a gust burst one after the other |
| [0033](0033-amiga-loading-card.md) | The Amiga shows a washi card while it loads and changes season |
| [0034](0034-anonymous-play-statistics.md) | Anonymous play statistics, without cookies |
| [0035](0035-amiga-service-ema.md) | The Amiga shows its measures on a washi service ema |
| [0036](0036-amiga-hana-fubuki.md) | Hana-fubuki: the Amiga's loader, with its own theme from the first disk |
| [0037](0037-amiga-living-colours.md) | The Amiga's painting breathes: living colours from the vertical blank |
| [0038](0038-msx-port.md) | HiraHira on the MSX2++, the V9968 on SCREEN 8, sprites of mode 3, game and assets in Rust |
| [0039](0039-amiga-pond.md) | The Amiga opens on the koi pond, and keeps the settings and the best seasons |
| [0040](0040-todays-garden.md) | Today's garden: the same 100 pairs for everyone, a new one every day |
| [0041](0041-growing-garden.md) | A garden that grows with every blossom, and wind in the paintings |
| [0042](0042-pollination.md) | Pollination: a group beside almost a group of another kind leaves a rare blossom |
| [0043](0043-openings.md) | The game's page says, anonymously, whether the browser can play |
| [0044](0044-todays-garden-on-the-msx.md) | Today's garden on the MSX: the clock proposes the date and the player confirms it |
| [0045](0045-amiga-start-in-two-parts.md) | The Amiga starts with the loader alone, and measures its start |
| [0046](0046-phones.md) | iOS and Android from the same crate as the Mac and the browser |
| [0047](0047-site-year.md) | Superseded by 0051. The website is a year: 24 flowers at their dates, a page for each, Markdown for agents, 50 KB |
| [0048](0048-msx-scores-in-the-cartridges-flash.md) | The MSX's scores and settings stay in the cartridge's own flash |
| [0049](0049-mac-app.md) | A Mac app without a Developer ID: one script, not published |
| [0050](0050-webp-inside-the-program.md) | The backgrounds inside the program are WebP, 1920 × 1080, decoded in Rust |
| [0051](0051-site-atlas.md) | The website is an atlas in six plates, drawn from the game's own data |
| [0052](0052-offline.md) | The browser game, and the Amiga and MSX players, without a network and as apps: the page from the network, a build kept whole or not at all |
| [0053](0053-site-supplements.md) | The Amiga and MSX sites are supplements of the atlas: one source of styles, the machine's own content |
| [0054](0054-workers.md) | The sites move from Cloudflare Pages to Workers: files without code, a 404 that nobody keeps, the domains one at a time |
| [0055](0055-content-security-policy.md) | A Content-Security-Policy on the three sites: only the pages' own scripts run |
| [0056](0056-msx-site-in-japanese.md) | The MSX site in Japanese too: pages of their own under `/ja/`, in the system's Japanese fonts |
