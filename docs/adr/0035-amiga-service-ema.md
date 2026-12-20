# 34. The Amiga shows its measures on a washi service ema

## Status

Accepted on 20 December 2026, for the Amiga 1200. Extends ADR 0024 and 0030; replaces the debug panel and the colour bar of the plan's "debug layer" (`docs/plans/amiga-port.md`, 15 December 2026). Checked in Copperline on the stock A1200 and on the A1200 with 030, each with Kickstart 3.1 and with AROS; not on a real machine.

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
- **The words in Italian**, as the player reads them, drawn at build time from the variable EB Garamond (`assets/fonts/EBGaramond-wght.ttf`) at its `wght` instance into `service.hhe`: 8 × 8 samples per pixel, a 15/16 squeeze, the [1, 6, 1]/8 vertical filter and the nearest colour in linear light, weight 600 up to 14 pixels, 500 at 16–18, 400 from 24, nothing below 14 pixels in hires. The game carries the 11 KB in its executable.
- **A warning in dark ice, colour 23.** A value past its budget, fewer than 50 loops, an average over 20 ms, a worst tick or a part past the notch, is written in colour 23, the darkest of the three ice colours that stay the same in every season. A copper trick that would change one colour register only inside the tablet was the first choice, to write the warning in vermilion: it was dropped because the tablet's rows already carry the copper's band reloads every 16 field rows and the flower banks from field row 248, about 230 instructions inside the tablet, against a list of at most 1 100; because the fades rewrite every colour of the program; because the pair's reloads are timed to their cut points; and because the living colours of another branch hook into the same lists. No free blossom colour is taken from the seasons.
- **The measures are redefined.** The loops per second are counted over each half second. The skipped fields are the vertical blanks between two loops' starts, by the EClock, minus one, without a ceiling. The parts are taken from five more EClock stamps, only while the tablet is open, and with the stamps the loop already takes they cover the loop without gaps, so they add up to the work and "altro" is only the part between them, the bookkeeping of the loop. The stack is measured from limits kept when it is marked at the start, a long word at a time, from the deepest point found before. The report on the console at the end keeps its old parts, to compare with the measures of before.
- **The cost.** Closed, the tablet costs a test of one flag at each stamp and a counter of the chains copied, and no memory. D takes about 31 KB from the system (19.6 KB of painting, 9.9 KB of image, 1.5 KB of pieces), with `AllocMem` after the game has given the machine back for a moment (ADR 0030): the image of 3 planes, the painting under the tablet in both buffers, kept from the buffer on screen, and where each word is in `service.hhe`, read there and not on the game's stack. Closing gives it all back, after the painting has been copied back into both buffers; a painting drawn while the tablet is open is kept in that memory too. Open, the tablet draws its page, and then twice a second the values that changed, a band of 4 rows at a time and only in the time the loop leaves: a band starts only if, at the cost of the dearest band of late, it ends 18 ms after the start of the loop at the latest. When a page or a value is whole it is copied into planes 0 and 1 of each buffer, and 2 and 4 where a warning comes or goes, so the page appears at once and never half drawn.

## Measures

In Copperline from a hard disk with both disks' files, the reference game with `DEMO`; main is `95e29ae`. Closed, main → this branch:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields | 360 → 375 | 382 → 396 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 647 → 645 | 650 → 653 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 371 → 375 | 369 → 373 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 1 056 → 1 049 | 1 074 → 1 086 | 379 → 84 | 343 → 82 |
| calm, round that draws, above 19 ms | 7.3 → 7.3 % | 7.6 → 7.8 % | 0 → 0 % | 0 → 0 % |
| free Chip RAM with the screen | 493 872 → 483 792 | 303 536 → 293 456 | 1 291 272 → 1 291 272 | 1 288 248 → 1 288 248 |
| stack used | 12 048 → 12 120 | 12 140 → 12 324 | 12 048 → 12 120 | 12 140 → 12 324 |

The season change of the 68030 skips about 300 fields fewer, probably because the fades no longer work out, at every rebuild of the copper's lists, the lines where the bar had to wait (`Program::banked_lines`, removed with the bar); not checked further. The executable grows by 30 912 bytes unpacked, 281 168 → 312 080: 11 186 of words and 19 726 of code, most of it inlined in the loop; the canvas is 20 480 bytes smaller without the panel's pixels and the painting under them, so the free Chip RAM of the stock A1200 is 10 080 bytes lower with the tablet closed.

Open from the 15th second to the end, page 1 → page 2, against the closed tablet above:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` | `8007f19c` | `8007f19c` | `8007f19c` |
| calm, skipped fields | 785, 937 | 1 030, 827 | 0, 0 | 0, 0 |
| bloom, skipped fields | 735, 738 | 761, 726 | 0, 0 | 0, 0 |
| petals, skipped fields | 433, 440 | 451, 435 | 0, 0 | 1, 1 |
| season change, skipped fields | 1 124, 1 125 | 1 177, 1 151 | 91, 87 | 89, 89 |
| opening, ms | 43.0 | 46.4 | 14.8 | 16.0 |
| a band, average and worst, ms | 3.9 and 11.6, 6.2 and 13.1 | 4.2 and 13.8, 6.2 and 12.2 | 1.0 and 2.7, 1.4 and 3.1 | 1.0 and 2.7, 1.4 and 2.9 |

On the 68030 the tablet costs nothing that shows. On the stock A1200 it costs about 400 to 650 fields more in the calm, about 4 % of them, about 90 in the bloom and 60 in the petals: a band starts when the estimate says it fits, and a band that costs more than the estimate, or a loop that grows after it, makes the next field late. At the season change the loops of the stock A1200 leave no time, and the tablet waits: it shows the change's values when the painting is back. Opening costs one field or two on the 68030 and two or three on the stock A1200, at the press of D.

## Consequences

- The measures on the screen and in the report are not the same parts any more: the report keeps the old ones for comparisons with the plan, the tablet has those that add up.
- The tablet costs Chip RAM on the stock A1200, where everything is in Chip RAM: 10 080 bytes more than the old panel while it is closed, for its words and its code in the executable, and about 31 KB more while it is open. Keeping the words in `HiraHira.dat` and reading them at D would save 11 KB; it is not done.
- On the stock A1200 the open tablet doubles the skipped fields of the calm or more: it is a tool for looking, and the measures it shows are those of the game with the tablet open. The report at the end says how many bands were drawn and what they cost.
- The pre-rendering is local to `crates/hirahira_assets/src/amiga/service.rs`, which reads the font with `skrifa`, since `ttf-parser` is no longer maintained (RUSTSEC-2026-0192); when the font's legibility fix lands with a shared function in `font.rs`, the tablet will use it.
- The warning is not vermilion. If the copper's lists are rearranged one day, the trick can be tried again.
