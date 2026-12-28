# 0051. The website is an atlas

## Status

Accepted on 28 December 2026. Supersedes ADR 0047. The user did not like the year, asked for a complete rethink, and chose the atlas among three proposals (issue #206). The Amiga and MSX sites, left out here, follow it since ADR 0053.

## Context

The user asked for a site that is technically faultless and uses the newest W3C features; vector but for the captures; of a high level when it speaks of flowers and of programming, ports included; right from a phone to a 5K monitor; calm, with a relaxing palette and readable type.

The game has the material for it. Each of its 24 flowers was drawn from a real one, then drawn again for a graphics card, an Amiga and an MSX. "The year" showed the first half of this story and none of the second.

## Decision

- **The home page is an illustrated book.** A cover, then six numbered plates, each with a short text and a figure: the cherry taken apart, the year, one petal in triangles, one seed on three processors, the copper of the Amiga, the Z80's bytes. After them, everything the old page told: the four versions, the rules, the pond, the seasons, the questions. The tables of the controls are in `<details>`, closed until someone looks for them; the browser's own search opens them. What the statistics record has a page of its own, `/statistics`.
- **The figures are the game's data, not illustrations.** `hirahira-assets site` writes the outline of every flower with its knots and handles; `scripts/site-plates.py` cuts the petal in the same triangles as the renderer and reads the colours the copper loads from the Amiga's own painting. `web/smoke/pages.test.mjs` compares the numbers in the texts, and the order of the petal's coats, with the code, the painting and the decisions they come from. `web/smoke/reference.mjs` plays the reference game with the rules compiled to WebAssembly: the hash of the fourth plate is measured there too, as it already was on the Amiga and on the MSX.
- **What cannot be verified is not written.** The botanical statements have their sources in `docs/flower-sources.md`.
- **Vector but for the captures.** Drawings are SVG inside the page, the formula is MathML. The captures of the game are AVIF, up to 2560 pixels wide.
- **The page is whole and still without the newest features.** The coats of the petal arrive and the beam goes down the Amiga's picture on the timeline of the scroll, only under `@supports` and with no request for reduced motion. The bars of the year never move: they say months, and half a bar would say the wrong ones. The contents and the cards are native popovers. The scripts are for what only they can know: the slider of the cherry, which stays hidden without them, and today's date.
- **The cover is the garden of today's season,** by the rule of the game, and the page closes on the opposite one. A line of script writes the picture where it stands, so only that one is downloaded and nothing moves; without a script the cover is spring.
- **Plain colours.** The two palettes are hexadecimal, chosen by `prefers-color-scheme`. `light-dark()` in a custom property leaves a browser that does not know it without the bar, the buttons and part of the drawings.
- **Each bar of the year has its flower's colour,** made darker by day and lighter by night until it stands out by 3 to 1 (`scripts/site-plates.py`).
- **Nothing is under the bar.** It is solid, and anchors stop right below it.
- **Long lines of code wrap,** they are not cut and do not scroll.
- **Five fonts cut to the pages' characters:** Newsreader for the texts, in a text and a display cut and an italic; Hanken Grotesk for labels and controls; Shippori Mincho for the Japanese. All under the SIL Open Font License. `/play` keeps Shippori Antique, and the ports EB Garamond.
- **A new budget.** The first load of the home page, without the pictures of the game: 100 KB, against 50 before. The page is now set in its own fonts, texts included, and these weigh 62 KB; HTML and CSS weigh 27 KB with brotli, 4 more than before, with the plates inside. The cover is a capture, so there are now pictures in the first load too: at most 120 KB on a window of one pixel per dot and on a phone; a laptop with two pixels per dot takes one of 121 to 166 KB, by the season. The smoke test measures both.

The addresses do not change, and `/#statistics` still leads to the statistics, through a question of the home page: the flowers' pages, `/status`, the Markdown versions, `/llms.txt`, the sitemap and the anchors of the home page are where they were.

## Consequences

- The styles are in `site/styles/atlas`; `/play` has its colours in `play-tokens.css`. The Amiga and MSX sites do not change.
- Changing the petal's outline, the renderer's rings or the Amiga's painting changes the plates at the next `make site`, and `make site-check` says so in CI. A number in the text that no longer holds makes a test fail.
- A new character in a page may need `scripts/site-fonts.sh` again. The smoke test finds the missing ones in headings and names.
- Text and drawings are measured at eleven sizes from 320 × 568 to 5120 × 2880, with letters twice as big and with a wider font.
