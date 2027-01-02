# 37. The Amiga's painting breathes: living colours from the vertical blank

## Status

Accepted on 20 December 2026, for the Amiga 1200. Extends ADR 0024, 0030, 0031, 0033 and 0036. Checked in Copperline on the stock A1200 and on the A1200 with 030, each with Kickstart 3.1 and with AROS; not on a real machine. Extended on 28 December 2026 with the water, the gusts and what crosses the air (below).

## Context

On the Amiga the garden is still: the painting does not move between two season changes, unlike the desktop's, where the light and the wind are drawn by the shader. The player asked for a garden that is less static, with copper colour animation, on the condition that it stays smooth at all times: no step in the colours, no tearing, and no cost the game can feel.

The painting is 640 × 512 interlaced with 64 colours (ADR 0024): colours 32–63 are the painting's, two sets of 16 that the copper reloads band by band, 17 sets in all, one every 32 rows of the frame (16 rows of the field), with the set that comes next loaded over the one that is over. A 24-bit colour is two copper words, the high and the low four bits of each channel (`BPLCON3` `LOCT`). The game keeps two copper lists in Chip RAM, one shown and one being rewritten, and rewrites a whole list only for the fades of the season change and when the system remakes its own. On the stock A1200 everything is in Chip RAM, code included, and the 68020's instruction cache is 256 bytes: every instruction outside a tight loop is a Chip RAM read the blitter and the display compete for.

Two ways to animate with the copper:

- **modulate** the colours that are there, all of them a little, by rewriting the values of the instructions the copper already has: no new instruction, no change to the converter, nothing taken from the painting;
- **cycle** a few colours reserved for a ramp, as in the old colour-cycling pictures: water that flows, a light that runs, but only where the painting is redrawn with the ramp, and with fewer colours left for everything else.

## Decision

- **The painting breathes, first.** A very faint wave of light, ±3 %, runs down the bands like the shadow of a cloud passing: each set has its own light, a level from 0 to 16 around the middle, the colours as the converter made them. One level moves each channel by 1/256 of its value, at most one unit of 8 bits, so the wave never shows a step; the light of set k at field t is a sine of the wave's step `t / 2` and of `8 k`, a period of 512 fields, 10.24 s, and a wavelength of 32 sets, two screens. Two neighbouring sets share a band, and never differ by more than two levels, 0.8 %: the band boundaries do not show.
- **The season colours the light.** Each channel swings by its own sixteenths: in spring 16, 15 and 13 for red, green and blue, in summer 16, 13, 9, in autumn 16, 12, 9, warmer as the light grows and cooler in the shade; in winter 11, 13, 16, the other way round.
- **The phase comes from the vertical blanks counted**, never from the game's loop: a skipped field neither slows the wave nor makes it jump.
- **The heavy work is done at the season change.** For every set, level and colour, the two copper words, in a table of 17 × 17 × 16 longs, 18.5 KB, prepared with the painting, with two multiplications per channel and the rest additions (`Breath::prepare_set`). The integer maths is pure and tested on the Mac (`living.rs`). **The table has memory of its own, only while the game plays:** it is allocated once the loader of ADR 0036 has closed and freed before it opens again, at the season change (`living::prepare`, `living::release`), because while the loader is open the stock A1200 with AROS has little Chip RAM left. Without the memory the wave does not run and the painting stays still. The places of the words in the lists, 1 KB, stay with the rest of the shared state.
- **Only the words that change, into both lists.** In play a set that changes level costs its 32 words read and, of those that change, about 14 written, each into both copper lists; at most two sets a field, one level at a time, starting from the set after the last one written so that none waits behind the others (`Breath::step`). At each step of the wave only the sets it moves are looked at, about two, from a table made when the game is compiled (`CHANGES`): a field with nothing left to do costs nothing. The 16 colours of a set are written by `hirahira_living_set` in `call.s`, a loop of about 60 bytes that stays in the 68020's cache.
- **Who writes: the game's loop, in time it would spend waiting.** As it starts waiting for the vertical blank, the loop serves the field that comes next (`living::ahead`), unless the beam is already past line 296: the copper reads the sets below the beam a field early, a level of 1/256 apart. The vertical blank interrupt that drives Paula (ADR 0031), our level 3 on the bare machine (ADR 0030) and an exec server at priority −60 with the system, counts the fields, and serves them itself only when the loop has not done so for 10 fields. When the game skips fields the wave falls behind, still a level at a time, and catches up when the loop has time again: it slows down for a moment, and never jumps. The first version wrote from the interrupt, or from the loop right after its sprite chains, as Paula's registers are: on the stock A1200 that took 0.4–0.5 ms a field and about 150 skipped fields more in the calm. The time does not come from the writes: on the 68030 a build that wrote nothing took the same, about 0.1 ms. Most likely the first accesses to the chips wait for the blitter, which the loop has just started; while the loop waits for the blank, that time costs the drawing nothing (Measures).
- **Without tearing.** A colour is two words, and the copper reads a set's words once a field, at the start of its band: a set is written only while the beam is not within the set's reload rows or the 4 lines before them, otherwise it waits for the next field (`safe`). Right after the blank the beam is above the screen, and everything is safe. While the game rewrites a whole list, the interrupt leaves both lists alone (`living::hold`), and right after it the game puts the living colours back into that list (`living::restore`).
- **The fades multiply the animated value.** During the fades of the season change the wave stands still: the game computes every colour of the painting from the table at the levels shown, through the fade's veil (`fubuki::Veil`), and the wave starts again only once the list at full light is on screen. While the loader is open there is no table and no wave; the new season's table is prepared once the loader has closed, while the screen is still all washi.
- **The gleam, since 28 December 2026.** When a rare blossom is gathered (ADR 0042) a light crosses the painting once, from the top to the bottom, in 6.4 s, like the sun between two clouds: each set rises from the wave's level to +12.5 % and comes back, a level at a time. It has 8 levels of its own above the wave's 17, each worth three of them, and at most three sets change in a field instead of two. The table grows by half, to 27.2 KB.

- **The water ripples, since 28 December 2026.** No colour is reserved and the paintings are not converted again: of the colours they already have, some are, in their bands, almost only in the ellipse of water of the desktop's shader, from 3 to 11 a season in two or three sets (`water.rs`, checked against the paintings by a test). Each of them takes 16 steps in 2.56 s, from −4 % to +12.5 %, neighbouring tones at different points, so the light seems to run over the pond. The wave leaves those colours alone. At most one set a field takes a step, in turn, in the same spare time of the loop.

### The gusts and the air, since 28 December 2026

- **A gust crosses the garden every twelve seconds**, from the left, as on the desktop (`gusts.rs`). The blossom at the top of each column bends, one column 0.16 s after the other, in four steps, up to 4 pixels; the plant under it bends by half. The blitter draws a bent flower in strips, each shifted a pixel more than the one below: no new image, no Chip RAM for one. Bent cells count as those where only a stem grew: one a draw, after everything else.
- **Something of the season crosses the air:** a petal, a speck of light, a leaf or a flake of snow, three with each gust and one in the calm between two, on the sprite channel of the petals, from one edge to the other or until it is beside the ema. It moves only in the loops that draw nothing, 25 times a second. A bloom's petals take it along.
- **Reduced, for the stock A1200:** on the desktop every blossom bends, continuously; here only the ones at the top. The code of the gust is out of the paths every frame takes: the first version, with it inside and with the air moving at every field, skipped 783 fields in the calm of the reference game instead of 351.
- **Left out: the light that follows the gust.** The copper loads colours band by band, from the top to the bottom, and the gust goes sideways: a light that follows it would have to be drawn. The wave of light goes on as before.

## Measures

In Copperline, the reference game played by itself from a hard disk on `amiga/a1200-stock.toml` and `amiga/a1200.toml`, and on the same machines with Kickstart 3.1 (whose path is not in the repository); main is commit 0301d68. The fingerprint is `8007f19c` on all four machines, before and after.

Skipped fields / late pairs:

| | Calm | Bloom | Petals | Season change |
| --- | --- | --- | --- | --- |
| Stock A1200, Kickstart 3.1 | 354/0 → 382/0 | 649/0 → 643/0 | 369/0 → 375/0 | 1 054/0 → 1 049/0 |
| Stock A1200, AROS | 368/0 → 398/0 | 648/0 → 646/0 | 373/0 → 372/0 | 1 071/0 → 1 069/1 |
| A1200 with 030, Kickstart 3.1 | 0/0 → 0/0 | 0/0 → 0/0 | 0/0 → 0/0 | 82/0 → 86/0 |
| A1200 with 030, AROS | 0/0 → 0/0 | 0/0 → 0/0 | 0/0 → 0/0 | 82/0 → 86/0 |

The calm counts about 10 250 fields on the stock A1200. Between two builds that differed only in the last beam line at which the loop serves (296 and 280), the calm of the stock A1200 moved by 3 and 15 fields: differences of that size are within what the game's own timing moves.

The work of the living colours, from the beam, per field served and per field of the game:

| | Fields | Served by the loop, on average and at most | By the interrupt | On average per field |
| --- | --- | --- | --- | --- |
| Stock A1200, Kickstart 3.1 | 23 377 | 12 922, 0.39 ms, 0.86 ms | 11, 0.70 ms | 0.22 ms |
| Stock A1200, AROS | 23 420 | 12 869, 0.39 ms, 0.98 ms | 7, 0.72 ms | 0.22 ms |
| A1200 with 030, Kickstart 3.1 | 18 569 | 15 805, 0.15 ms | 0 | 0.13 ms |
| A1200 with 030, AROS | 18 565 | 15 804, 0.11 ms | 1, 0.15 ms | 0.10 ms |

The 68030's times in this table are too long. The most a field served by the loop took there was 20 ms, a whole field, and it was the measure: in the first two colour clocks of a line the beam's registers still have the line before, so a short work that ended there seemed to end before it began, and a field was added. Since 2 January 2027 `chipset::beam` knows it. Measured again with AROS and llc 23.1.7-r2: 0.06 ms a field on average on the 68030, 0.07 a field served, 0.18 at most; on the stock A1200 0.27, 0.41 and 0.94 ms.

The builds on the way, before main had the loader, on the stock A1200 with AROS, calm skipped fields against 381 in the main of then (33f932f): the first, from the interrupt or after the chains and in Rust, 609, about 0.5 ms a field served; with the 16 colours in assembler 574; looking only at the sets a step moves 533, 0.36 ms by the interrupt; serving the next field before the wait 394. On the 68030 a build of the third whose assembler wrote nothing took 0.10 ms by the interrupt instead of 0.16: most of the time is not the writes.

| | main | this branch |
| --- | --- | --- |
| Season change, stock A1200, Kickstart 3.1 / AROS, from the fade-out to the end of the fade-in | 7.70 s / 7.76 s | 8.02 s / 8.08 s |
| of which preparing the table, after the painting, stock A1200 with Kickstart 3.1 | — | 0.11 s |
| Season change, A1200 with 030, Kickstart 3.1 / AROS | 2.60 s / 2.60 s | 2.64 s / 2.63 s |
| Free Chip RAM with the screen and the loader open, stock A1200, Kickstart 3.1 / AROS | 253 352 / 56 096 | 242 600 / 45 344 |
| Free Chip RAM with the screen, before the loader, stock A1200, Kickstart 3.1 / AROS | 436 312 / 246 360 | 425 560 / 235 608, and 19.6 KB less while the game plays |
| The executable | 163 508 bytes crunched, 345 980 unpacked | 167 944 bytes crunched, 355 852 unpacked, 1 146 bytes of BSS |

The wave, measured on the frames of the stock A1200 with Kickstart 3.1, before the rebase on main's loader (13 s of the reference game in spring, the painting on the right of the field, in bands of 34 rows): each band swings by about −3.5 % to +2.4 % of its mean light at the top and −2.9 % to +2.9 % lower down, up to ±4 % in the lowest band, where petals cross; the peak of the light moves down the screen, at 1.3 s at the top of the strip and at 3.5 s at its bottom.

**The rare blossom's light and the gleam**, 28 December 2026, with Kickstart 3.1. The reference game has no rare blossoms: it measures what they cost when they are not there. The garden is `DEMO GARDEN`, the same moves with the rules of the game: 14 rare blossoms in under six minutes. Skipped fields on the stock A1200, before → after:

| | Calm | Bloom | Petals | Season change |
| --- | --- | --- | --- | --- |
| Reference game | 220 → 233 | 244 → 255 | 197 → 196 | 823 → 819 |
| Garden | 190 → 212 | 281 → 328 | 576 → 639 | 55 → 61 |

Two runs of the same program differed by 17 fields in the calm, so the reference game is as before. The garden skips about 140 fields more out of 17 300, 0.8 %, around the rare blossoms. Without the gleam it skips as many: the gleam costs nothing that shows. The season change lasts 7.4 s, as before. On the 68030 both games skip nothing in play; the reference game skips 80 fields in its season changes, as before.

**The water, the gusts and the air**, 28 December 2026, with Kickstart 3.1, against main at ca7141af. Skipped fields on the stock A1200, before → after:

| | Calm | Bloom | Petals | Season change |
| --- | --- | --- | --- | --- |
| Reference game | 227 → 351 | 252 → 296 | 198 → 241 | 820 → 836 |
| Garden | 214 → 395 | 329 → 395 | 646 → 789 | 61 → 61 |

It is 1.5 % of the fields more in the reference game and 2.4 % in the garden. No pair is late. On the 68030 both games skip nothing in play, and 80 and 4 fields in the season changes. The fingerprints are the same, `8007f19c` and, for the garden, `c26d1659`. The game takes 5 KB more of disk 1, where 10 blocks stay free, and 9.3 KB more of Chip RAM.

**Winning time back**, 29 December 2026 (issue #244), stock A1200, reference game. Without the bending, the air and the water the game would skip 152 fields fewer in play: none of the three is worth taking away. In the calm loops that ran past the field the dearest part was the pair's sprites, 9 ms, of which 3.2 to put its bank changes into the copper lists and 1.8 to work them out. Now the blocks of the two lists are worked out once, the count of the copper's time is left to the tests, and the point between two flowers is found without a list of candidates.

| Skipped fields | Calm | Bloom | Petals | Season change |
| --- | --- | --- | --- | --- |
| Before → after | 380 → 307 | 311 → 307 | 243 → 214 | 860 → 822 |

Keeping the changes of two fields before, moved down with the pair, was tried and left out: the flowers sway, so they are seldom the same, and it gained nothing.

## Consequences

- The garden is no longer still: the light comes and goes over the painting, slowly, like a cloud passing over the sun, a little warmer in summer and in autumn, a little cooler in winter. The flowers, the field, the kakejiku, the ema and the service ema's tablet (ADR 0035, colours 0–2 and 23) do not change: only the painting's colours 32–63 breathe. At ±3 % the effect is meant to be felt more than seen; side by side with a still frame it shows, in an amplified capture it is plain.
- The calm of the stock A1200 skips 28 fields more in the game with Kickstart 3.1 and 30 with AROS, out of about 10 250, 0.3 % of its fields; the bloom, the petals and the season change as many as in main, and in the season change with AROS one pair is late, against none. The 68030 skips nothing in play, and its season change 4 fields more.
- The season change is 0.32 s longer on the stock A1200: 0.11 s preparing the table once the painting is done, the rest in the painting and in the fades. On the 68030 it is 0.03–0.04 s longer.
- The work is not within the 0.1 ms a field that was aimed at: 0.22 ms a field on average on the stock A1200 and 0.10–0.13 on the 68030, but almost all of it is in the time the loop spends waiting for the blank, where it costs the drawing little; that is why the cost is measured in skipped fields. Bringing it down further would mean finding where the time goes in the first accesses to the chips, on a real machine too.
- When the game is busy the wave slows down: in the bloom of the stock A1200, which skips more than a third of its fields, the sets can fall behind the wave, and catch up a level at a time. A set is never written while the copper reads it, but the check is made before each set: if the bus were taken for longer than four lines in the middle of a set, one colour of that set could show for one field the new high bits with the old low ones, 1/16 of a channel at most. It was not seen in the captures.
- While the loader is open the living colours take only their code, 10.7 KB of Chip RAM on the stock A1200: with AROS 45 344 bytes stay free, against 56 096. The table, 19.6 KB, comes after the loader has closed, and goes before it opens.
- The fades are the same as before and multiply the colours of the wave as they are shown; the wave stands still during them and during the loader, and starts again from the levels it had, or, after a season change, from the levels of the moment.
- A real machine, WinUAE, and the start from the Workbench were not tried.

## Not chosen: a ramp reserved for the water

The water was first tried as colour cycling with colours of its own. Only a mock-up was made, outside the repository, on the converted paintings as the game shows them (the 4:3 crop of 640 × 512): in every band with water, each of the two sets the band sees gives up 2 of its 16 colours, so that the band keeps 28 colours for the painting and 4 reserved ones, an ordered ramp; even sets carry positions 0 and 1 of the ramp, odd sets 2 and 3, so that every band has all four. Each reserved register holds a smooth periodic ramp between a darker and a lighter tone of the band's own water, interpolated in 24 bits at every field, at 50 Hz; each water pixel takes the position nearest to its phase, its tone along the ramp plus its distance along the flow, with ordered dithering. The pixels of the painting that used a reserved colour take the nearest of the colours left on their row.

| Water | Where, in the 4:3 crop | Bands | Water pixels, of which cycling | Painting pixels remapped |
| --- | --- | --- | --- | --- |
| Summer: the tsukubai's spout, and the pond | the spout at x 127–170, y 295–352, at the field's left edge and partly under its veil; the pond on the right, x 430–640, y 262–392, and behind the field | 8–12 | 6 258, 5 511 | 5 315 |
| Autumn: the stream | on the right, x 440–640, y 342–452 | 10–14 | 8 922, 7 097 | 4 886 |
| Spring: the brook | the bottom right corner, x 578–640, y 431–512, small | 13–15 | 3 757, 2 500 | 1 455 |
| Winter: the pond | on the right, x 455–640, y 305–372, partly ice | 9–11 | 6 406, 4 355 | 1 184 |

The mock-up shows that it can work and what it costs. The water moves, the spout falls, the stream runs; but with only four positions the ripples are regular bands, which the dithering softens and does not hide, and the reflections and the lily pads must be kept out of the ramp, or they flicker. The remapping takes from the rest of the band: in summer 5 315 pixels of the painting lose their colour for the nearest one left. At 50 Hz the copper words of the reserved colours change in every field, 8 to 12 colours in two lists, about the same as the breathing light. It needs the converter to reserve the colours and draw the water with the ramp, a mask of the water per season, and its own decision: speeds and directions, the bands of the spout and the pond, whether the breathing light also moves the ramp.
