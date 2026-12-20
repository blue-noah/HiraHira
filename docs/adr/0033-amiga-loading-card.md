# 33. The Amiga shows a washi card while it loads and changes season

## Status

Accepted on 20 December 2026, for the Amiga 1200. Extends ADR 0024, 0030, 0031 and 0032. The card and its plucked notes are superseded by ADR 0036, Hana-fubuki; the crunched executable, the estimate, the fades to the washi and the cascade stay. Checked in Copperline on the stock A1200 and on the A1200 with 030, each with Kickstart 3.1 and with AROS; not on a real machine, and the start from the Workbench was not tried.

## Context

From the floppies the game showed a black screen for about half a minute before its first picture: 36.5 s with Kickstart 3.1 and 40 s with AROS on the stock A1200, both drives at their true speed. At every season change the screen went black for 6 s on the stock A1200 and about 2 s on the 68030, while the new season was read and painted. Nothing told the player that the machine was working, or for how long.

The player asked for a gentle animation in place of the black screen, at the start and at the season change, with an estimate of the time left and a small sound, and for the petals of a bloom to burst one after the other (ADR 0032) on the Amiga too, to reduce the objects in motion. Disk 1 had 1.5 KiB free, three blocks: nothing more fitted on it.

## Decision

- **The executable is crunched.** `hirahira-assets crunch` packs every hunk of the executable with the LZ of the paintings; a stub of 944 bytes in assembler (`stub.s`) allocates each hunk with its memory type and the eight bytes of a segment's head, as `LoadSeg` writes them, unpacks it with the game's `hirahira_unpack` (now in `unpack.s`), applies the relocations, calls the game and frees the hunks when it returns. `make game` writes the crunched `HiraHira`, `CRUNCH=0` the plain one. It starts from the CLI and from the Startup-Sequence with both ROMs; with AROS three runs in a row leave the free memory as they found it.
- **The card.** While the game reads and paints a season it shows, on a screen of its own in front of the game's, a kakejiku of washi: 320 × 256 lores with 3 planes and 8 colours, the season's washi and sumi ink, the title in EB Garamond ("HiraHira" at the start, the season's name at the change) with a red seal, and a branch that grows from left to right as the work goes on. Eleven blossoms of the season's flower open along it one after the other, in four steps, and three petals drift across the paper. The letters are drawn at compile time from `font-18` and `font-14` of `assets/build/amiga` (`font-12` until the fonts were made legible, ADR 0026), in 2 bits per pixel. The card draws itself with the processor, a few columns of branch per field, the words of a line in memory and then a byte at a time; it takes about 35 KB of Chip RAM with the Kickstart and 43 KB with AROS while it is open, given back when it closes. Its screen opens behind the others with every colour the paper's, the pointer's too, and comes to the front only when the frame and the title are drawn, so the card appears whole, in one go, and the pointer is never seen. Before the card the game's screen shows the washi alone.
- **The time left is told honestly.** The season is read in three packets: 8 KB, 16 KB and the rest. The second piece gives the disk's speed without the wait for the first bytes; from it the card guesses the bytes arrived and says "about N seconds", once a second, until it says "a moment". The painting is counted by its rows, measured once 32 are done, and by the work after them (the flowers and their colours), guessed per processor: 2.9 s and 3 s on the 68020, 1.2 s and 0.7 s on the 68030. While the game paints, the card moves on every two fields counted by CIA-A's time-of-day counter, between one row and the next and between the steps of the flowers' colours. Until the speed is known the card says nothing.
- **A small sound.** At the start each blossom, as it opens, plucks one note on one channel taken from `audio.device`: a wave of 32 samples synthesised in Chip RAM, a plucked string's fundamental with its second and third harmonics, at volume 40 and fading by a sixteenth each field. The notes climb the pentatonic scale of D major, from D5 to D6 (Paula periods 189, 168, 150, 126, 112, 94). The channel is given back before the game takes Paula. At the season change the card is silent: the change already has its chord (ADR 0031).
- **The season change fades to the paper, and is no longer than before.** The game's colours fade out towards the new season's washi instead of black, in 8 steps instead of 12, with one multiplication per channel as the fade to black had (`card::Veil`). The card appears in the same washi only if the work is long: 3 s or more of painting by the estimate, or a season not yet arrived; on the 68030, where the season is painted in under 2 s, the washi alone covers it. When the painting is ready the card fades to the paper in 6 fields, as it is, without finishing its branch, and closes; the game's colours come back from the washi. With AROS every `LoadRGB32` remakes the system's copper lists and for a field the screen shows a single colour: in a fade only the copper changes the colours, and the system palette follows at the ends; the ROM is told by exec's version, 51 with AROS and at most 47 with a Kickstart. With AROS the card opens after the game's screen, because AROS sets up the chips for the screen opened last: at the start the game's screen therefore opens first, behind, before the season is read.
- **The cascade of ADR 0032 on the Amiga.** The Amiga compiles `hirahira_game/src/cascade.rs` as it is, with its tests, through `#[path]`. Each cell of a gust has its own light: it rests until the wind reaches it, charges, holds and fades towards the veil; at its turn it lets go of its petals, at most 16 in flight on sprite channel 6, two per cell of the kind with most cells, one with many cells. The origin of a clear is the cell where a blossom landed last, as on the desktop. The library's sort in `cascade.rs` became an insertion sort, the same order, 9 KB less on the Amiga.
- **`HiraHira PLAIN`** leaves the card out, to measure what it costs.

## Measures

In Copperline, from `amiga/a1200-stock.toml` and `amiga/a1200.toml` and the same machines with Kickstart 3.1 (whose path is not in the repository). The first picture is from the two floppies at their true speed: the time from power-on to the first frame that stays the game's painting, with at least 200 colours, for 3 s. The rest is the reference game played by itself from a hard disk; main is commit c723370.

| From the floppies, stock A1200 | main | this branch | `PLAIN`, an earlier build |
| --- | --- | --- | --- |
| Kickstart 3.1: the washi, then the whole card | — | 13.0 s, 13.6 s | — |
| Kickstart 3.1: the game's picture | 36.5 s | 33.8 s | 33.4 s |
| AROS: the washi, then the whole card | — | 15.6 s, 16.2 s | — |
| AROS: the game's picture | 40.0 s | 35.1 s | 35.2 s |

Skipped fields / late pairs in the reference game, from a hard disk; the fingerprint is `8007f19c` on all four machines, before and after.

| | Calm | Bloom | Petals | Season change |
| --- | --- | --- | --- | --- |
| Stock A1200, Kickstart 3.1 | 282/0 → 357/0 | 631/0 → 642/0 | 347/0 → 374/0 | 1 399/0 → 1 057/0 |
| Stock A1200, AROS | 298/0 → 381/0 | 632/0 → 642/0 | 349/0 → 371/0 | 1 449/4 → 1 072/1 |
| A1200 with 030, Kickstart 3.1 | 0/0 → 0/0 | 0/0 → 0/0 | 0/0 → 0/0 | 359/0 → 379/0 |
| A1200 with 030, AROS | 0/0 → 0/0 | 0/0 → 0/0 | 0/0 → 0/0 | 496/0 → 343/0 |

The game is the same, but the demo lasts 900 s of emulated time: the season changes now take 835 fields instead of 1 156, and those fields go to the calm, which on the stock A1200 counts 10 266 fields instead of 9 627 with the Kickstart, and reaches further into the game.

The season change, from the start of the fade-out to the end of the fade-in, in seconds, from the times the game writes on the console:

| | main | this branch | of which the fades, main → this branch | the work, main → this branch |
| --- | --- | --- | --- | --- |
| Stock A1200, Kickstart 3.1 | 9.30 | 9.28 | 3.52 → 2.44 | 5.78 → 6.84, with the card |
| Stock A1200, AROS | 9.51 | 9.35 | 3.68 → 2.44 | 5.83 → 6.91, with the card |
| A1200 with 030, Kickstart 3.1 | 3.20 | 2.96 | 1.24 → 1.00 | 1.96 → 1.96, the washi alone |
| A1200 with 030, AROS | 3.34 | 2.98 | 1.38 → 1.02 | 1.96 → 1.96, the washi alone |

| | main | this branch |
| --- | --- | --- |
| Most petals in flight, all four machines | not counted | 16, the most sprite channel 6 holds |
| Season change, stock A1200 with Kickstart 3.1, from the first dimming to the whole picture, in a GIF | 9.9 s | 9.7 s, the card among them |
| Free Chip RAM with the screen and the extras, stock A1200, Kickstart 3.1 / AROS | 410 592 / 220 152 | 338 528 / 138 456 with the card open, about 35 KB / 43 KB more once it is closed |
| Free Chip RAM, A1200 with 030, Kickstart 3.1 / AROS | 1 226 760 / 1 223 736 | 1 196 736 / 1 190 888 with the card open |
| The executable | 244 300 bytes | 122 192 bytes crunched, 281 220 unpacked |
| Free on disk 1 | 1.5 KiB | 122.5 KiB |

The calm, the bloom and the petals of the stock A1200 skip up to 83 fields more in the demo than main: the cascade's own work, a light per cell and the petals spread over the gust, and a calm that is 600 fields longer. In the first version of the cascade the calm skipped 480 fields: the winds of the cells were compared at every round, and are now only when a gust is on.

## Consequences

- From the floppies the washi appears 13 s after power-on with the Kickstart, 15.6 s with AROS, and the whole card 0.6 s later, instead of half a minute of black; the game's picture comes 2.7 s earlier than in main with the Kickstart and 4.9 s with AROS: the crunched executable loads faster. Most of the wait is still the floppy: the season's 141 KB take about 12 s.
- The season change is no longer than in main: 9.28 s against 9.30 on the stock A1200 with the Kickstart, 2.96 s against 3.20 on the 68030. The card costs about a second of work on the stock A1200, opening and drawing itself and moving while the game paints; the shorter fades give it back. On the 68030 the card is left out, and the change is the washi alone.
- With AROS the screen still shows a single colour for one field when the card's screen opens, AROS's own while it remakes its lists; in a fade the border keeps its colour until the end, where the palette is loaded once.
- The executable is larger by 36 KB unpacked, the cascade and above all the card: on the stock A1200, where it is in Chip RAM, 36 KB less stays free with the screen; while the card is open 35 to 43 KB more are taken.
- Disk 1 keeps 122.5 KiB free: the sound could now move there from disk 2, which is not done here.
- The estimate is a little pessimistic: the 8 KB and 16 KB pieces cost about 0.7 s of reading from the floppy.
