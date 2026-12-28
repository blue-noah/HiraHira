# 0053. The Amiga and MSX sites are supplements of the atlas

## Status

Accepted on 28 December 2026. Extends ADR 0051, which left these two sites as they were. The user saw that they no longer matched the main site, and chose the supplements (issue #218).

## Context

The atlas gave the main site a new look: its own fonts, palette, bar and way of telling. The Amiga and MSX sites kept the dress of the site before it, with stylesheets that nothing else used. Whoever followed a link from the atlas arrived somewhere that looked like another project.

One site for all three was possible, but the addresses are published, the players are kept offline by address (ADR 0052), and each site carries the disks or the ROM of its own commit. A theme per machine, blue and orange or blue and white, would have been a costume.

## Decision

- **Two supplements of the same book.** The Amiga and MSX sites use the atlas's styles, fonts, palettes, bar and footer. What makes each one its own is the content: the machine's real picture on the cover, its words, its empty screen.
- **One source.** `atlas/tokens` and `atlas/site` are on every page of the three sites but `/play` of the main one. `atlas/parts` has what the home page and the supplements share; `atlas/machine`, `atlas/player` and `atlas/machine-404` have what only the supplements need. Their header, cover and seasons are one template each, in `site/templates/machine`, and read the machine from `site/data/machines.toml`.
- **The cover is the machine's screen in today's season,** by the rule of the main site. It begins at the painting, without the border around the picture, which on the MSX is a saturated brown that would weigh more than the garden. The dots stay sharp when they are shown larger than they are.
- **The three sites are in every bar and in every menu.** On a phone, in the menu.
- **The practical part keeps its words, its order and its anchors:** what it needs, the controls, the files with their checksums, how to run it. The table of the controls is closed on the landing page, as on the atlas, and open under the player. Printing the page gives the sheet to keep with the disks or the cartridge.
- **The installed app is still the player alone** (ADR 0052).
- **The old styles and EB Garamond's web cut are deleted.** EB Garamond remains the font of the game (ADR 0021).

- **Each has its own plates,** numbered from I, drawn from its port's data by a script. They take the place of the rows that said the same; the other technical cards stay as rows.

### The Amiga's plates

- **Two flowers on one line.** The cherry and the wisteria from the game's own sprites, the colours of their banks, and the point where the copper changes bank in each row, computed as the game does (`scripts/amiga-plates.py`).
- **A pond in layers.** The water with the copper's shading, the koi with their shadows at one moment of their swim, and what is in front, taken from `pond.hhw` with the numbers in `pond.rs` (`scripts/site-pond.py`). The browser lays the same three files one over the other for the whole picture. It looks the same as a capture of the game in Copperline.
- **Two disks, block by block.** The 1,760 blocks of each floppy, read from the disk images: the script follows AmigaDOS's own lists, checks them against its bitmap, and finds every asset byte by byte. The published page draws the disks it carries. The committed one draws those of `site/data/amiga-disks.json`, because the pages are built without the disks.

### The MSX's plates

All three come from `data.bin`, the data of the ROM, which `make site` makes again from the paintings and the flowers with the tool that makes it for the ROM, in about five seconds (`scripts/msx-plates.py`). Nothing is recorded in the repository. When the page is published the script compares the data with those of its ROM.

- **A palette for each season.** The 256 entries of each, the painting's and the sprites', beside the fixed colours of SCREEN 8 on an MSX2.
- **One flower, 128 bytes.** The cherry among the sprites, dot by dot, with one of its lines as the bytes of the cartridge.
- **A megabyte, bank by bank.** The 64 banks, a square a KB. The program counts as whole banks, since the page is built without it.

A file that cannot be read stops the build: nothing is drawn by hand.

## Consequences

- A change to the atlas's styles changes the three sites, and `make site-check` shows it in the committed pages of each.
- The two sites carry five files of fonts, 62 KB, where they had one. Their first load stays within the budget of the atlas: 100 KB without the pictures. For the pictures the limit is 280 KB, not 120: these captures keep the machine's dots, and on a page this short the browser asks for those of the seasons at once.
- The smoke test measures the two sites as it does the main one: eleven sizes, letters twice as big, a wider font, contrast by day and by night, the fonts of the headings.
- Comments in the stylesheets no longer reach the pages.
- When the pond changes, the test asks for `scripts/site-pond.py`; when an asset on the disks changes size, for `scripts/amiga-plates.py --disks`.
