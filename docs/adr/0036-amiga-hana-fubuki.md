# 36. Hana-fubuki: the Amiga's loader, with its own theme from the first disk

## Status

Accepted on 20 December 2026, for the Amiga 1200. Supersedes the washi card of ADR 0033 and its plucked notes; the crunched executable, the honest estimate, the fades to the washi and the cascade of ADR 0033 stay. Extends ADR 0031. Amended on 22 December 2026: the season change shows the loader whenever it takes more than 3 s, so on the stock A1200 too ("The season change, amended"). Checked in Copperline on the stock A1200 and on the A1200 with 030, each with Kickstart 3.1 and with AROS; not on a real machine.

Amended on 27 December 2026 by ADR 0044: the loader is in a small first part of the program and comes before everything else; the sounds are in `HiraHira.gme`, no longer in `HiraHira.snd`; the start's pictures are in the program, those of the season changes in `HiraHira.dat`.

## Context

The washi card of ADR 0033 covered the wait for the first season, about 25 s from the floppies, with a branch and eleven blossoms on 3 planes, in silence but for a plucked note per blossom: the sound was on disk 2, and without it the game was silent. Since the executable is crunched, disk 1 has 122 KiB free. The player asked for a loading screen worthy of the AGA chipset, Hana-fubuki, a storm of the season's petals that paints an ensō as the work goes on, with music from the first second: a theme of its own while the game loads, handing over to the season's music.

## Decision

- **The sound on disk 1.** `sounds.hha` is written on disk 1 as `HiraHira.snd`, right after the executable, and the game reads it before anything else, 8 KB; Paula starts at once with the loader's theme. Disk 2 holds only the sway frames: without it the game is no longer silent, and the pair falls straight. The kind 2 section of `extras.hhx` is retired.
- **The theme** (`hirahira_audio::export::theme`), generated with the desktop's pipeline like the seasons' music (ADR 0031): in D major's pentatonic, slow, a pad of suspended chords (A, B, A, E), a breathy flute and the wind under them; a fūrin-like bell at every tenth of the ensō, rising on the scale; each phrase ends on a suspended chord, and the season's music takes over at the theme's next chord change once the game is ready (`paula::begin`). It is a fifth record in `sounds.hha`, after the four seasons (version 2).
- **The loader** (`fubuki.rs`, `fubuki/screen.rs`), in place of the card: a screen of its own in front of the game's, lores 320 × 256 in AGA dual playfield, 7 planes. In front, 4 planes: "HiraHira" in EB Garamond, ひらひら under it, the vertical 花吹雪 on the right above a red seal, the line of the time left ("about N seconds", then "a moment"), and the ensō, which the landing petals paint stamp by stamp as the honest estimate of ADR 0033 grows. Behind, 3 planes, double-buffered: a storm of 100 petals turning around the middle and coming towards the viewer, drawn by the blitter; the nearest are 32-pixel sprites. The depth is in the colours: the copper writes the paper's gradient in 24 bits on every line and, every 8 lines, the fog of each depth class mixed with that band's paper. The blitter is taken with `OwnBlitter`, waited for with `WaitBlit` after it (the previous owner's blit may still run), and given back with `DisownBlitter` after each batch, so that trackdisk, which decodes the MFM with the blitter on Kickstart 3.1, gets it between batches. At the end the storm fades into the paper and the rest of the ensō is stamped (24 fields, no blits), then everything fades to the washi from which the game appears (12 fields).
- **The season change** has its own variant of the loader, with the season's kanji and name (春 Spring, 夏 Summer, 秋 Autumn, 冬 Winter) and its own inscription (花吹雪, 紫陽花, 紅葉, 吹雪), which leaves without the storm's fade, to the paper in 6 fields, as the card did. It is shown when the game has to wait for the disk, or when the work is 3 s or more on a 68030; otherwise the change is the plain fade to the washi. On the stock A1200, where the work is about 5 s, the loader made the change 1.9 s longer than main's with the card (10.72 s against 8.80, the reference game with the Kickstart): opening it takes 0.7 s, and the painting and the closing 1.1 s more. The change must be no longer than main's, so there the washi alone covers the work, as on the 68030, where the work is under 3 s. On the four machines measured, the season has always arrived before the change, and the variant is not seen.
- **The text** is drawn at build time. The Latin text, "HiraHira", the seasons' names and the status line, is EB Garamond from `assets/fonts/EBGaramond-wght.ttf`, through the fonts' rasteriser (`font::render_text`, ADR 0026) at the weight of its size, semibold at 14 pixels and regular at 28, in the loader's 8 tones: the same legibility as the rest of the Amiga's text. The Japanese is Shippori Mincho (SIL OFL 1.1), which is not in the repository: `scripts/loader-glyphs.py` downloads it at a pinned commit, checks its SHA-256 and writes only the 16 characters the loader needs into `assets/fonts/loader-glyphs.txt` (26 KB of text), which `outline.rs` rasterises with true coverage, the same [1, 6, 1]/8 filter and 8 tones. `hirahira-assets amiga` writes `loader.hhl`, 25 KB, which goes into the executable. No new Rust dependency.
- **Memory with AROS.** On the AROS ROM a failing `AllocMem` under low Chip RAM ends in "Memory freed twice": the loader, and from now on the extras, allocate only after checking `AvailMem` (`exec::alloc_if_free`), the loader checks all it needs before opening (about 184 KB of Chip RAM), and the extras' blocks are allocated only once the loader has closed. If the room is not there, the game loads with the plain washi, as with `PLAIN`.
- **Cuts**, from the spec, in order, as far as the stock A1200 needed them: 100 petals instead of 136; the bobs one word wide whenever they fit in 16 pixels with their shift (a general form of merging the two smallest classes); the bobs every other step while the game waits for the disk, the sprites at every step; while the game paints, the storm calmed to 20 petals on the 68030 and, on the 68020, stopped: it fades into the paper in 16 fields, without a blit, and the ensō is stamped as the work goes on. PF2 with 2 planes was not possible: with 4 planes in front, AGA's dual playfield has 3 behind or none, and with 5 planes in all the ensō and the seal would lose their colours.
- **`HiraHira PLAIN`** leaves the loader out, as it left the card.

## The season change, amended

On 22 December 2026 the player asked to see Hana-fubuki at the season change too, whenever the change takes more than 3 s; the loader makes the change longer. What the Decision says of the stock A1200 at the season change no longer holds:

- **When.** The loader is shown when the season has not arrived from the disk, or when the whole change, fades included, is expected to take more than 3 s, whatever the processor: always on the stock A1200 (4.7 s with the washi alone), not on the 68030 (2.1 s). Without the memory for it the washi alone covers the change, as before.
- **The petals on the 68020.** The storm would have settled at once, since the painting begins at once, and no petal would have been seen. When no bob has been drawn yet, 16 near petals drift instead: they are sprites and need no blit. They leave two fields to the game between two steps, and each step moves them by the fields passed. The ensō is stamped as the work goes on, with no petal flying to it.
- **The time.** The front planes are unpacked once instead of twice while the loader opens, and the back planes cleared once; the colours fade in and out in 4 steps instead of 8 and 6, as each costs 30 ms on the stock A1200. Most of the 0.65 s that remain to open it are Intuition's screen and window.
- **The estimate** of the painting and of the work after it, from which come the time left and the ensō, was twice the real one since the game became faster: measured again.

Measured in Copperline, the reference game with `DEMO` from a folder of the Mac, main `5db4bc7` → this change, all with the fingerprint `8007f19c`:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| season change, average of 20 | 4.74 → 6.92 s | 4.81 → 6.96 s | 2.13 → 2.13 s | 2.13 → 2.13 s |
| the longest | 4.94 → 7.11 s | 4.98 → 7.15 s | 2.16 → 2.16 s | 2.16 → 2.16 s |
| Hana-fubuki shown | 0 → 20 of 20 | 0 → 20 of 20 | 0 | 0 |

## Closer to the MSX's

On 23 December 2026, because the player prefers the MSX's Hana-fubuki, for a start slightly longer on the stock A1200:

- **Petals to the end, also at the start.** On the 68020 the storm no longer settles into the paper when the painting begins: the far petals, the bobs, go eight at a step, and 20 near ones, sprites, drift until the end. Up to four of them at a time fly to where the ensō is about to grow, at the start and at the season change. They are only seen to land there: the stamping still follows the work.
- **An even, light paper**, in place of the gradient: `EEEEDD` in spring, `EEEEEE` in summer, `FFEEDD` in autumn, `EEEEFF` in winter, where the snow is now blue instead of white.
- **The borders.** In Copperline the border always has the high nibbles alone of colour 0, doubled, even under the game's plain washi: the bands seen beside the gradient were that, in the emulator, and not the game's list, which writes both halves. On a real AGA machine it has not been checked. With two equal nibbles in each channel the border has the paper's colour in either case; it still differs a little during the fades to and from the washi.
- **The dots at the top left** were the sprites' dummy row, in which Copperline shows the control words that follow it: it is now past the right edge.
- The fades reuse the words of equal colours: a step costs 13 ms instead of 30 on the stock A1200, which pays for the petals at the season change.

| #144 → this change | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| the game shown, from a folder of the Mac | 7.83 → 8.13 s | 9.81 → 10.11 s | 3.51 → 3.51 s | 3.80 → 3.80 s |
| the game shown, from the floppy | 29.17 → 29.65 s | 32.14 → 32.15 s | 23.53 → 23.31 s | 24.39 → 24.11 s |
| season change, average of 20 | 6.92 → 6.94 s | 6.96 → 6.98 s | 2.13 → 2.13 s | 2.13 → 2.13 s |

## Measures

The figures of 20 December 2026.

In Copperline, from `amiga/a1200-stock.toml` and `amiga/a1200.toml` (AROS) and the same machines with Kickstart 3.1 (whose path is not in the repository). "main" is `1600a67`, this branch's base. The start is from the two floppies at their true speed, in seconds of emulated time from power-on, from the times the game writes on the console (EClock).

| From the floppies | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| the code starts | 12.61 | 15.71 | 10.98 | 12.36 |
| the theme starts (main: silent until the game, a plucked note per blossom of the card) | 13.69 | 16.22 | 11.77 | 12.73 |
| the card → the loader on screen | 12.36 → 15.11 | 15.09 → 17.77 | 10.20 → 12.49 | 11.33 → 13.45 |
| the season's 141 KB read, from the card or the loader | 12.11 → 12.15 | 12.14 → 14.31 | 11.17 → 11.26 | 11.18 → 11.15 |
| painted, from the end of the read | 5.49 → 6.42 | 5.68 → 6.39 | 1.80 → 2.05 | 1.85 → 2.01 |
| the game's screen shown | 30.18 → 34.31 | 33.17 → 39.09 | 23.35 → 26.40 | 24.52 → 27.21 |

| The loader, from the floppies | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| a step: average, at most, of which the blitter | 20.0, 163, 6.6 ms | 21.6, 121, 7.6 ms | 5.2, 14.8, 2.4 ms | 5.5, 27.1, 2.5 ms |
| steps in the fields it was shown | 377 in 949 | 429 in 1 055 | 532 in 675 | 528 in 669 |
| Chip RAM it takes, open | 183 072 | 190 376 | 142 056 | 146 368 |
| Chip RAM left free while it is open | 255 296 | 34 016 | 1 119 856 | 1 127 416 |
| the fades at the end | 8 fields, 0.32 s of colours | 8 fields, 0.30 s | 24 fields, 0.11 s | 24 fields, 0.11 s |

On the 68030 the storm steps in about 87 % of the fields while the disk is read, and every other field while the game paints. On the 68020 it steps about every 2.5 fields while the disk is read (the sprites at about 20 steps a second, the bobs at 10) and settles while the game paints; with the storm going on, the first painting took 7.5 s from a hard disk instead of 6.6, and 5.7 without the loader (`PLAIN`).

From a hard disk, which reads at once, the start shows where the time goes on the stock A1200 with the Kickstart: the screen alone, opened and not moved, costs the painting 0.3 s, as the card did; the storm going on while the game paints 1.6 s, which is why it settles.

The reference game, from a hard disk with `DEMO` (the game in a folder of the Mac), main `1600a67` → this branch. main's figures are those of the plan ("the assembler for the 68020"); the same runs of `33f932f` give, to the field, the figures before it there.

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields, pair late | 338, 0 → 326, 0 | 364, 0 → 321, 1 | 0, 0 → 0, 0 | 0, 0 → 0, 0 |
| bloom, skipped fields | 638 → 637 | 639 → 641 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 368 → 371 | 370 → 370 | 0 → 0 | 0 → 0 |
| season change, skipped fields, pair late | 1 048, 0 → 1 046, 0 | 1 078, 0 → 1 073, 6 | 371, 0 → 379, 0 | 327, 0 → 336, 0 |
| season change, from the fade out to the end of the fade in, average of 20 | 8.80 → 8.05 s | 8.90 → 8.11 s | 2.89 → 2.89 s | 2.84 → 2.86 s |

With the loader at the season change, the stock A1200 with the Kickstart took 10.72 s: opening the loader 0.74 s instead of the card's 0.34, the work 6.52 s instead of 5.71, the closing 0.52 s instead of 0.23 (against `33f932f`). The late pairs of the change with AROS on the stock A1200 vary between runs of the same path: 2 in one, 6 in the other, both with the washi alone.

## Consequences

- The music comes first: 1.1 s after the code with the Kickstart on the stock A1200, 0.5 s with AROS, 0.4 to 0.8 s on the 68030, and it plays until the game's season takes over at a chord. Without disk 2 the game is no longer silent.
- The loader appears 2.1 to 2.8 s later than main's card, and the game's picture 2.7 to 3.1 s later on the 68030, 4.1 s later on the stock A1200 with the Kickstart and 5.9 s with AROS. On the stock A1200 the executable is 33 KB larger crunched (155 KB, the loader's 25 KB of pictures and its code: about 1.5 s more from the floppy), the sound file is read first (8 KB), the loader takes 0.7 s to open (unpacking, the bobs, the copper list, the screen) and its painting and fades cost about 1.4 s more than the card's.
- **With AROS on the stock A1200 the season's read takes 2.2 s more** (14.3 s instead of 12.1); with the Kickstart and on the 68030 it is as in main. It is not the blitter (the same with no bobs while reading), nor the task's priority (the same at −1), nor the theme (the same without `HiraHira.snd`). While the loader is open only 34 KB of Chip RAM remain, all the memory that machine has, against 120 KB with the card: the filesystem may be reading with fewer buffers. Not verified.
- The stock A1200 does not reach 50 fps: a step of the storm takes 20 ms on average, so the sprites move at about 20 steps a second and the bobs at 10 while the disk is read. The 68030 does.
- The season change is the plain fade to the washi on all four machines, shorter than main's (above): the loader's variant for it is there for a season not yet arrived, and for a 68030 with more than 3 s of work. With AROS on the stock A1200 it would not fit anyway, while the extras hold their memory.
- Chip RAM: 13 KB more taken for the whole game by the sound bank (in main it was taken only with disk 2), and on the stock A1200 about 47 KB more by the larger executable; 183 to 190 KB while the loader is open, given back when it closes.
- Disk 1 keeps 82 KiB free (122.5 in main); disk 2 no longer needs to be there for the sound.
- In Copperline's captures the border outside the loader's 320 × 256 window shows bands of other colours at the left and right edges, where main's card had the washi: to be looked at, with a real display.
