# 35. The Amiga shows its measures on a washi service ema

## Status

Accepted on 20 December 2026, for the Amiga 1200. Extends ADR 0024 and 0030; replaces the debug panel and the colour bar of the plan's "debug layer" (`docs/plans/amiga-port.md`, 15 December 2026). Checked in Copperline on the stock A1200 and on the A1200 with 030, each with Kickstart 3.1 and with AROS; not on a real machine.

Amended on 21 December 2026: on the stock A1200 from the floppy the tablet opened only when the game gave the machine back at the season change. The words are now read once after the first painting, and a band of rows that does not fit is forgotten while it waits ("The stock A1200 from the floppy", below).

## Context

Since 15 December the key D showed a panel of 160 × 64 pixels below the ema, in a pixel font, with a colour bar in `COLOR00`. It was for us, while optimising, and it read like it: capitals on a grey ground, numbers without units, a bar only an emulator could make sense of. Some of its numbers were also wrong:

- the "fields per second" counted the fields that passed, not the loops that drew them;
- the skipped fields came from `Frames::passed`, which stops at 3 and which the question before quitting sets to 0;
- the parts did not start from the same point and did not add up to the work: at the season change "the rest" was 34 ms out of 82, and nothing told what it was;
- the stack read 0 whenever the game had taken the machine (ADR 0030), because the measure asked the system for the task's limits.

The player asked for the panel to become something that belongs on the screen: elegant, well placed, legible, and right.

## Decision

- **A washi tablet below the quit card.** D cycles off, page 1, page 2, off. The tablet is 192 × 136 pixels, at (432, 372), 4 pixels below the card of the question and aligned with its left edge, over painting only: the field, the ema and the pair's sprites never pass over it. Paper, ink and faded ink are colours 2, 0 and 1, the same in every season, with a rim of 2 pixels, one row per field.
- **Page 1, the field.** The loops per second, out of 50, large; the moment in a word (calma, fioritura, petali, stagione); a gauge of the milliseconds per field from 0 to 40, with the average as a bar, the worst as a tick and a notch at 20, the budget of a field; and the fields skipped in the last 10 s.
- **Page 2, the parts.** The cost of each part in ms, stacked on one bar: gioco (the core's ticks), disegno (the drawing, its waits for the buffer and the blitter, and at the season change the new painting), sprite (the chains, the banks, the next field's chains and the sway frames), colori, suono (Paula's registers and the engine) and altro, what is left, with a legend; the sprite channels, the chains copied per loop and the late ones; the petals in flight out of 16; Paula's voices; the free Chip RAM; the stack; and the machine, its processor from `AttnFlags`, its ROM from exec's version.
- **The words in Italian**, as the player reads them, drawn at build time from the variable EB Garamond (`assets/fonts/EBGaramond-wght.ttf`) at its `wght` instance into `service.hhe`: 8 × 8 samples per pixel, a 15/16 squeeze, the [1, 6, 1]/8 vertical filter and the nearest colour in linear light (since the legible fonts, the ink tones of the fonts, below), weight 600 up to 14 pixels, 500 at 16–18, 400 from 24, nothing below 14 pixels in hires. The 11 KB (8 KB since the legible fonts) are not in the executable: `make game` puts them at the end of `HiraHira.dat`, after the four seasons, and the game read them when D opened the tablet; since the amendment it reads them once, after the first painting, and keeps them.
- **A warning in dark ice, colour 23.** A value past its budget, fewer than 50 loops, an average over 20 ms, a worst tick or a part past the notch, is written in colour 23, the darkest of the three ice colours that stay the same in every season. A copper trick that would change one colour register only inside the tablet was the first choice, to write the warning in vermilion: it was dropped because the tablet's rows already carry the copper's band reloads every 16 field rows and the flower banks from field row 248, about 230 instructions inside the tablet, against a list of at most 1 100; because the fades rewrite every colour of the program; because the pair's reloads are timed to their cut points; and because the living colours of another branch hook into the same lists. No free blossom colour is taken from the seasons.
- **The measures are redefined.** The loops per second are counted over each half second. The skipped fields are the vertical blanks between two loops' starts, by the EClock, minus one, without a ceiling. The parts are taken from five more EClock stamps, only while the tablet is open, and with the stamps the loop already takes they cover the loop without gaps, so they add up to the work and "altro" is only the part between them, the bookkeeping of the loop. The stack is measured from limits kept when it is marked at the start, a long word at a time, from the deepest point found before. The report on the console at the end keeps its old parts, to compare with the measures of before.
- **The cost.** Closed, the tablet costs a test of one flag at each stamp and a counter of the chains copied, and no memory: what it does while open is in a function of its own outside the loop's code (`World::serve`, cold and compiled for size), and so is the key. D takes about 42 KB from the system, with `AllocMem` after the game has given the machine back for a moment (ADR 0030): 19.6 KB for the painting under the tablet in both buffers, kept from the buffer on screen; 9.9 KB for the image of 3 planes; 11 KB for the words (8 KB since the legible fonts), read from `HiraHira.dat` with a second handle of the file, so that a season on its way goes on arriving; and 1.5 KB for where each word is in them, read there and not on the game's stack. Since the amendment the words are the loader's, read once after the first painting, and D takes about 31 KB. Closing gives it all back, after the painting has been copied back into both buffers; a painting drawn while the tablet is open is kept in that memory too. Open, the tablet draws its page, and then twice a second the values that changed, a band of 4 rows at a time and only in the time the loop leaves: a band starts only if, at the cost of the dearest band of late, it ends 18 ms after the start of the loop at the latest; that cost is forgotten by an eighth at each band drawn and, since the amendment, at each loop in which a band waits and does not fit. When a page or a value is whole it is copied into planes 0 and 1 of each buffer, and 2 and 4 where a warning comes or goes, so the page appears at once and never half drawn.

## Measures

In Copperline from a hard disk with both disks' files, the reference game with `DEMO`; main is `1600a67`. Closed, main → this branch:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields | 338 → 347 | 359 → 350 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 638 → 646 | 639 → 647 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 368 → 372 | 370 → 373 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 1 048 → 1 053 | 1 078 → 1 078 | 371 → 86 | 327 → 82 |
| calm, round that draws, above 19 ms | 6.7 → 7.3 % | 7.1 → 7.4 % | 0 → 0 % | 0 → 0 % |
| free Chip RAM with the screen | 493 760 → 496 888 | 303 424 → 306 552 | 1 291 272 → 1 291 272 | 1 288 248 → 1 288 248 |
| stack used | 12 048 → 12 120 | 12 140 → 12 324 | 12 048 → 12 120 | 12 140 → 12 324 |

On the stock A1200 these differences are of the size of the code's layout alone. Main built again with 12 and with 284 bytes more code before the loop, in a function that runs once at the start, skips 343 and 345 fields in the calm with the Kickstart and 344 and 348 with AROS, 642 and 641, 641 and 640 in the bloom; this branch with the same 12 bytes skips 350 and 353 in the calm, 643 and 647 in the bloom. So, over the two layouts of each, the calm skips about 6 fields more with the Kickstart and 2 more with AROS, the bloom about 5 and 7 more, the petals and the change at most 4: about 0.4 % of their fields, as the closed loop does no more work than main's, which tested the bar's flag six times where this tests the tablet's five. The free Chip RAM is 3 128 bytes higher: the executable grows by 18 056 bytes unpacked, 281 264 → 299 320, all code, and the canvas is 20 480 bytes smaller without the panel's pixels and the painting under them. The words, 11 186 bytes, are at the end of `HiraHira.dat`, 637 791 → 648 977 bytes.

**The season change of the 68030.** It skips about 290 fields fewer because main computed, at every rewrite of the copper's lists that was not of colours alone, which rows load colours into another bank (`Program::banked_lines`, about 1 100 instructions read), so that the debug bar would not write `COLOR00` there: always, with the bar off too, and so in every loop of a fade, where the lists change. Main built without that line skips 84 fields with the Kickstart and 82 with AROS at the change, as this branch, with the same fingerprint. Nothing stopped being drawn: in clips of the change recorded on both, every frame of main's fade has one of this branch's within 0.29 levels of 255 on average, 2.6 at most, where the step of the fade falls between two frames; the fade is only shorter, 341 ms against 481 for the fade out with the Kickstart, as the same steps come in fewer fields.

Open from the 15th second to the end, page 1 → page 2, measured on `95e29ae` with the build before the words moved to `HiraHira.dat`, whose open path differs only in where the words come from. Closed, that build skipped on the stock A1200, Kickstart and AROS, 375 and 396 fields in the calm, 645 and 653 in the bloom, 375 and 373 in the petals, 1 049 and 1 086 at the change; on the 68030 84 and 82 at the change. Open::

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` | `8007f19c` | `8007f19c` | `8007f19c` |
| calm, skipped fields | 785, 937 | 1 030, 827 | 0, 0 | 0, 0 |
| bloom, skipped fields | 735, 738 | 761, 726 | 0, 0 | 0, 0 |
| petals, skipped fields | 433, 440 | 451, 435 | 0, 0 | 1, 1 |
| season change, skipped fields | 1 124, 1 125 | 1 177, 1 151 | 91, 87 | 89, 89 |
| opening, ms | 43.0 | 46.4 | 14.8 | 16.0 |
| a band, average and worst, ms | 3.9 and 11.6, 6.2 and 13.1 | 4.2 and 13.8, 6.2 and 12.2 | 1.0 and 2.7, 1.4 and 3.1 | 1.0 and 2.7, 1.4 and 2.9 |

On the 68030 the tablet costs nothing that shows. On the stock A1200 it costs about 400 to 650 fields more in the calm, about 4 % of them, about 90 in the bloom and 60 in the petals: a band starts when the estimate says it fits, and a band that costs more than the estimate, or a loop that grows after it, makes the next field late. At the season change the loops of the stock A1200 leave no time, and the tablet waits: it shows the change's values when the painting is back. Opening costs one field or two on the 68030 and two or three on the stock A1200, at the press of D. With the words read from the hard disk, opening costs 51 ms on the stock A1200 with the Kickstart and 13 ms on the 68030, and page 1 makes the stock A1200 skip 806 fields in the calm.

## The stock A1200 from the floppy

Amended on 21 December 2026, found on `c4471d8` and measured again on `bbfdf73`, after the loader's pictures moved into `HiraHira.dat` (#72) and llc's code was fitted to the 68020 (#73). On the stock A1200 booted from the floppies, D opened the tablet only when the game gave the machine back at the season change. There were two causes, one behind the other.

- **The words waited for the next season.** D read the 7 958 bytes of `service.hhe` with a second handle of `HiraHira.dat`. The file's handler serves one packet at a time: the second handle's seek queued behind the `ACTION_READ` already in flight, the rest of the next season, about 117 KB, which from a floppy takes about 12 s. Meanwhile the game stood in `Loader::read_at`, with the system running and the field still. With temporary prints on `0301d68`, D was pressed at 38.9 s and the words came at 50.9 s. From a hard disk the season is read in a moment and nothing showed.
- **A band that never fitted again.** A band of 4 rows starts only if the dearest band of late fits in what is left of the 18 ms. That cost was forgotten only when a band was drawn. On the stock A1200 the calm's loop leaves 4 to 10 ms, and one band of 10.6 ms was enough: 8.4 to 14 ms had passed in every loop that followed, the cost was never forgotten, and the page, copied to the screen only when whole, never came. From the hard disk with the Kickstart, after D in the calm, 20 bands were drawn and then 160 loops in a row did not start one. In the reference game with the tablet open, main drew 1 297 bands in all on the stock A1200 with the Kickstart, and its values stopped changing early.

**The fix.** The words are no longer read at D. The loader reads them once into memory of their own and keeps them (`Loader::want_words`, `Loader::words`): asked for once the first season has arrived, if 32 KB of Chip RAM stay free in the largest block after them, and otherwise once the loader of ADR 0036 has closed. With AROS on the stock A1200 about 137 KB are left with the loader open since #72, 45 KB before. They are allocated from the top of the free memory (`MEMF_REVERSE`), so that they do not split the loader's memory when it is given back. They are read when the next season starts, after the first painting, or after the packet in flight, between two pieces of the next season, which then goes on from where it was. Asked for only after the loader had closed, they came behind the first pieces of the next season and the sway frames of the second disk, up to 5 s after the game appeared. D reads nothing: if the words are on their way, which happens only in the first seconds, it waits for them, and if they could not be read the tablet does not open. The cost of a band is now also forgotten by an eighth at each loop in which a band waits and does not fit (`service::Band`), so a band that does not fit waits a few loops and not for ever.

From the two floppies at their true speed, D pressed in the calm, until the page is on the screen:

| | main `bbfdf73` | this fix |
| --- | --- | --- |
| stock, Kickstart, D at 44 s | 11.8 s (10.7 s waiting for the words) | 0.62 s |
| stock, Kickstart, D at 59 s | | 0.73 s |
| stock, Kickstart, D as the game appears | | 2.15 s, 0.87 s of them waiting for the words |
| stock, AROS, D at 44 s | 12.6 s (11.9 s waiting for the words) | 0.53 s |
| stock, AROS, D at 59 s | | 0.48 s |
| stock, AROS, D 0.13 s after the game appears | | 3.08 s, 1.87 s of them waiting for the words |
| 68030, Kickstart, D at 45 s | 6.0 s (5.9 s waiting for the words) | 0.08 s |
| 68030, Kickstart, D at 60 s and 1.1 s after the game appears | | 0.06 s and 0.08 s |

With llc's code of #73 the calm leaves more time, and main's bands no longer stopped in these runs. On `09e3b5e` they did: D at 44 s took 28.7 s with the Kickstart, 16.4 s of them for the bands, 35.9 s with AROS and 6.2 s on the 68030; the fix, 0.75, 0.76 and 0.06 s. On `c4471d8`, 23.8, 34.5 and 6.0 s; the fix, 0.77, 0.78 and 0.08 s. The loader opens from the floppies with both ROMs since #72, here as in main. The words are asked for only once the first season has arrived and are read after the first painting, so the theme starts at the same moment as in main: 12.49 s with the Kickstart, 15.29 s with AROS, 10.78 s on the 68030. The game appears at 35.25 → 35.21 s with the Kickstart, 36.81 s with AROS and 28.14 s on the 68030 in both.

Closed, from the hard disk, with `DEMO`, main `bbfdf73` → this fix, both built with the llc of #73:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields | 123 → 121 | 123 → 128 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 509 → 506 | 508 → 510 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 223 → 229 | 229 → 230 | 0 → 0 | 0 → 0 |
| season change, skipped fields, pair late | 950, 0 → 946, 0 | 973, 3 → 964, 2 | 82 → 82 | 82 → 82 |
| free Chip RAM with the screen and the loader | 359 616 → 351 000 | 162 360 → 153 744 | 1 135 520 → 1 135 520 | 1 128 176 → 1 128 176 |
| free Chip RAM in play, largest block | 412 400, 405 120 → 403 784, 396 256 | 222 304, 161 984 → 213 688, 153 320 | 1 213 392 → 1 213 392 | 1 210 296 → 1 210 296 |
| stack used | 13 488 → 13 480 | 13 792 → 13 784 | 13 488 → 13 480 | 13 792 → 13 784 |

From the floppies, with the loader open: 363 144 → 354 560 bytes with the Kickstart, 142 456 → 133 872 with AROS. The 8 616 bytes are the words, 7 958, and their code. On `09e3b5e`, without `MEMF_REVERSE`, the words split the loader's memory with the Kickstart, and the largest block in play was 62 KB smaller instead of 8.7 KB.

On `09e3b5e` the same comparison gave 363 → 359, 635 → 635, 372 → 374 and 1 056 → 1 053 with the Kickstart, and 382 → 387, 638 → 634, 373 → 373 and 1 068 → 1 069 with AROS. On `c4471d8` it gave 382 → 378, 643 → 641, 375 → 375 and 1 049 → 1 051 with the Kickstart, and 390 → 396, 645 → 643, 373 → 374 and 1 066 → 1 067 with AROS.

Each run gives the same numbers when repeated. Three measures move by more than 3 fields: the petals with the Kickstart, 6 more, the calm with AROS, 5 more, and the change with AROS, 9 fewer. On `09e3b5e` and `c4471d8` it was the calm with AROS, 5 and 6 more, while the same executable skipped 4 fewer with the Kickstart. The measures past ±3 change from one base to the next and go both ways. This is the code's layout: on `c4471d8` the loop's functions moved by 94 to 648 bytes, and the 68EC020's instruction cache is 256 bytes. On `c4471d8`, this fix built with 134 bytes more code in `today`, which runs once at the start, puts `World::draw` and `World::run_fields` at main's places modulo 256. With AROS on the stock A1200 it skips 400 fields in the calm, 654 in the bloom, 373 in the petals and 1 081 at the change, with the same fingerprint. That is 4, 11, 1 and 14 more than the same fix without those bytes.

The closed loop does the same work as main's. The loader tests the state of the words once per packet that comes back, and the tablet's code runs only while it is open. The words take 7 958 bytes from the first painting to the end, in Chip RAM on the stock A1200 and in Fast RAM on the 68030.

Open from the 15th second to the end, page 1, measured on `c4471d8`, main → this fix:

| | stock, Kickstart | stock, AROS |
| --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields | 896 → 1 708 | 1 105 → 1 752 |
| bloom, skipped fields | 735 → 857 | 751 → 861 |
| petals, skipped fields | 441 → 540 | 468 → 524 |
| season change, skipped fields | 1 127 → 1 174 | 1 166 → 1 208 |
| bands drawn | 1 297 → 8 589 | 4 537 → 8 225 |
| opening, ms | 51.6 → 43.2 | 65.4 → 48.4 |

The open tablet costs more on the stock A1200 because it now draws: main's stopped changing its values when a band no longer fitted. A band that waits is tried again after a few loops at a cost it may exceed, and then the next field is late. Opening is quicker, as nothing is read from the disk at D.

## Consequences

- The measures on the screen and in the report are not the same parts any more: the report keeps the old ones for comparisons with the plan, the tablet has those that add up.
- Closed, the tablet costs no Chip RAM: 3 128 bytes more are free than in main. Open, it takes about 42 KB, in Chip RAM on the stock A1200, for as long as it is open. Since the amendment the words, 7 958 bytes, stay in memory from the first painting to the end, and D takes about 31 KB.
- On the stock A1200 the open tablet doubles the skipped fields of the calm or more, and since the amendment, as it keeps drawing, it skips about 4.5 times the fields of the closed calm: it is a tool for looking, and the measures it shows are those of the game with the tablet open. The report at the end says how many bands were drawn and what they cost.
- The pre-rendering was local to `crates/hirahira_assets/src/amiga/service.rs`, which read the font with `skrifa`, since `ttf-parser` is no longer maintained (RUSTSEC-2026-0192). With the legible fonts it draws with `font.rs`, the rasteriser of the fonts: the full ink from 3/4 of coverage and the ink at 2/3 from 1/4, and the faded and dark ice words wherever the ink would draw. With the nearest colour in linear light a word of one colour was drawn only from 1/2: at 14 pixels the bar of the e and the foot of the 2 were lost, and "copie" read "copic" and the 2 nearly a question mark.
- The warning is not vermilion. If the copper's lists are rearranged one day, the trick can be tried again.
