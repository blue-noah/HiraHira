# Plan: HiraHira on an expanded Amiga 1200

The user's goal: bring HiraHira to an expanded Amiga 1200, with the same games as the other platforms. The plan was approved on 15 December 2026 and then corrected on three points, decided with the user the same day: Copperline as the main emulator, operating system calls only, and a Rust probe on m68k. After the probe the user chose option (c), everything in Rust (section 8). The technical choices are in ADR 0024.

**In short.**

- **The machine:** A1200 PAL AGA, Kickstart 3.1 or 3.2, 2 MB of Chip RAM, a 68030 accelerator at 50 MHz with 16 MB of Fast RAM, no FPU.
- **The code:** everything in Rust, `no_std`, for `m68k-unknown-none-elf`, compiled by our llc with the fixes to the m68k backend. It uses only the calls of AmigaOS, Intuition and graphics.library, without taking over the system, with hand-written bindings.
- **The screen:** 640×512 PAL hires interlaced, 50 fields per second, 64 AGA colours with the copper reloading the painting's colours in bands. The painting fills the screen: of the 16:9 the centre is kept in 4:3. The field is 240×480 pixels, with 40×40 cells, inside the kakejiku; the ema is on the right. Kakejiku, ema and the veil under the field are painted into the painting. The earlier 320×256 with 256 colours stays on the `feat/amiga-bloom` branch and is no longer a goal (section 2).
- **The games:** the core runs at 60 ticks per second and the screen at 50 frames: 6 ticks are advanced every 5 frames.
- **The tests:** Copperline, on the Mac and in CI, with the AROS ROM; since 16 December 2026 the measurements with a real Kickstart 3.1, which does not go into the repository; WinUAE as the second reference; a real A1200 at the end.
- **Rust:** the probe of step 2 compiled the core for the 68030, but LLVM's m68k backend generated wrong code. With four fixes of our own to the backend the core plays the same game as the Mac, and the user chose everything in Rust. The game found two more (section 8).
- **The status:** the first playable version, on an ADF disk, is in `amiga/hirahira-amiga` (section 10).

## 1. Decisions taken

All from 15 December 2026.

| Topic | Decision |
| --- | --- |
| Reference machine | A1200 PAL AGA, Kickstart 3.1 or 3.2, 2 MB of Chip RAM, 68030 at 50 MHz with 16 MB of Fast RAM, FPU not required |
| Language | Rust, `no_std`, for `m68k-unknown-none-elf` with our llc: option (c) of section 8, chosen by the user after the probe. C, with bebbo's `m68k-amigaos-gcc`, remains the way out if the backend were wrong in a way that cannot be worked around |
| System | system calls only (section 4); no system takeover and no WHDLoad |
| Screen | **640×512 PAL hires interlaced, 6 bitplanes, 64 colours with the copper; 40×40 cells, a 240×480 field from (128, 16)**, the user's choice on the `feat/amiga-hires` branch (section 2, "The hires screen"). Before: 320×256 PAL lowres, 50 Hz, 8 bitplanes, double buffer; the painting full screen, cropped to 4:3; 20×20 pixel cells, a 120×240 field with 8 rows above and below (corrected twice the same day: for a few hours 16×16 cells with the whole 16:9 painting between two black bands, then 20×20 full screen again, the user's choice) |
| Palette | **64 colours: 0–2 ink and paper, 3–23 the season's flowers, 24–31 the bloom, 32–63 two groups of the painting reloaded by the copper every 32 rows; the sprites in 224–255** (section 2). Before: 64 fixed colours for flowers and interface at indices 0–63, 160 for the season's painting in 64–223, 16 for the game in 224–239 (the bloom, the petals, the pointer) and 16 for the pair on the sprites in 240–255 (corrected twice: the painting had 192, then 176 with the sprites, 160 with the bloom) |
| What moves | the falling pair and the bloom's petals are on the hardware sprites, 64 pixels wide; the settled flowers and, since 16 December 2026, the squares of where the pair will land stay in the field, drawn by the blitter, and the bloom is done by the palette (section 4, "The hardware sprites" and "The bloom") |
| Emulators | Copperline for every day and for CI, WinUAE as the second reference, then a real A1200 |
| Rust | probe done at step 2, failed because of LLVM's m68k backend; succeeded with our corrected llc (section 8). Everything in Rust chosen: the core is not rewritten |
| Excluded | the portrait layout and touch |

## 2. The machine and the screen

### The machine

- **A1200 PAL with the AGA chipset.** The PAL screen runs at 50 Hz.
- **Kickstart 3.1 or 3.2.** For the tests there is also the AROS ROM included in Copperline: with it "hello AGA" already works.
- **2 MB of Chip RAM**, the memory the chipset and Paula see.
- **A 68030 accelerator at 50 MHz with 16 MB of Fast RAM**, like a Blizzard 1230. The 68030 is needed by the game, not by the core: the core in Rust, even when badly compiled, plays 20 000 ticks in less than one emulated second (section 8). The FPU is not needed: everything works with integers and fixed point only.

### The screen

- **320×256 PAL lowres with 8 bitplanes**, that is 256 colours from a 24-bit palette.
- **The painting fills the screen.** A PAL lowres pixel is `(4/3) / (320/256) = 16/15` of its height wide: 320×256 pixels fill a 4:3 monitor. Of the 16:9 painting the central part in 4:3 is kept, the full height; the crop can be moved painting by painting, or a painting already in 4:3 can be given (`assets/build/amiga/README.md`). Correction of 15 December 2026: before, the whole 16:9 fitted in 320×192, between two black bands of 32 rows.
- **The cells are 20×20 pixels:** the field of 6×12 visible cells measures 120×240 pixels, from x = 64, on a word, and from row 8 to 247. Around it is the kakejiku, on the right the ema with the niches of the next pairs and the score. The layout is in a single file, `crates/hirahira_assets/src/amiga/layout.rs`, which the asset tool and the game share.
- **Kakejiku, ema and veil are in the painting.** `hirahira-assets` paints them in the fixed colours: the herringbone silk in the season's three tones with the gold trim, the lacquered rods with the knobs, the grained wooden ema with its roof, the carved niches and the washi paper; under the field the desktop's veil, darkened and dampened with the same formula, before the painting is reduced to 160 colours. They cost the game nothing: only the four colours of the season, silk and cord, come from the painting, and the game blends them at the season change.
- **The flowers** have a one-pixel outline in the darkest tone of their colour family, taken from the fixed palette, only on the right and below, like a shadow: with the veil under the field that is enough, and the flower stays lighter. The three variants, all around, right and below, none, are compared in the images of 15 December; it is changed with `Outline::CHOSEN`. The flowers with fine shapes have simplified masters for the Amiga only.
- **Double buffer** with `AllocScreenBuffer` and `ChangeScreenBuffer`, which exist since AmigaOS 3.0. The vertical blank is awaited with `WaitTOF`.
- **The palette:**
  - the first 64, from 0 to 63, are fixed: the colour families of the 6 places (yellow, blue, crimson, white, pink, violet) with their shades, plus black, ink, paper, wood, lacquer and gold; only the four of the season, silk and cord, change with the painting;
  - the 160 from 64 to 223 belong to the painting of the season shown;
  - the 16 from 224 to 239 belong to the game, the even sprite bank: the seven reserved colours of the bloom, the three of the pointer and the three of each of the two petal channels;
  - the last 16, from 240 to 255, are the odd sprite bank: colour 240 is the transparent one, the other 15 are the colours of the falling pair, chosen from the fixed ones at every new pair. The painting leaves all 32 black. The indices are in `assets/build/amiga/README.md`.
- **The paintings** are cropped to 4:3, reduced to 320×256 and brought to 160 colours with error diffusion. Corrections: before they were 192, up to 255, then 176 with the sprites; the 16 taken away for the bloom cost little, because the paintings have large areas of similar colour and error diffusion recomposes them. The previews of the four seasons of the garden are to be approved (section 11).

### The hires screen

The user's choice of 15 December 2026, on the `feat/amiga-hires` branch, born from `feat/amiga-bloom`. The 320×256 lowres with 256 colours described above **is no longer a goal**: it stays on the `feat/amiga-bloom` branch, with its measurements (section 10).

- **640×512 PAL hires interlaced, 6 bitplanes.** The pixel is 16/15 of its height wide as in lowres: the painting still fills the screen, cropped to 4:3. The screen is opened with `PAL_MONITOR_ID | HIRESLACE_KEY` (`0x00029004`).
- **Cells 48 wide and 40 high, flowers of 40×40** (before, cells of 40×40, until 16 December 2026): the field of 6×12 cells is 288×480 pixels from (128, 16), the flower 4 pixels inside the cell, the ema 140×188 from x = 442. All in `layout.rs`.
- **The flowers' outline** is 2 pixels, on the shadow side, right and below.
- **The colours are 64**, with the copper:
  - 0–2 ink, two-thirds ink and paper; 3–20 the 18 colours of the season's flowers; 21–23 the three ice tones of the frost, the same in every season; 24–31 the bloom;
  - 32–47 group A and 48–63 group B of the painting. The screen is divided into 16 bands of 32 rows; the painting has 17 sets of 16 colours. At the top A ← set 1 and B ← set 0 are loaded; at the start of band *b*, from 1 to 15, the copper reloads the group of *b* with set *b* + 1, in 4 rows in which that group is not used. Each set lives for two bands, and each band sees 32 colours of the painting;
  - the 24-bit colours go through `BPLCON3`: first the bank and the high 4 bits of each colour, then `LOCT` and the low 4;
  - the sprites read the banks from 224 and from 240 (`BPLCON4` = `0x00EF`): their 32 colours do not touch the screen.
- **The converter** (`crates/hirahira_assets/src/amiga/copper.rs`) chooses the sets with a grouped k-means, each for the two bands in which it lives, and dithers with Floyd and Steinberg at half strength in Oklab, among the colours valid row by row. Kakejiku, ema and veil are not dithered.
- **The copper program** is 723 instructions: a `WAIT` and the pointers and the dummy row of the 7 sprite channels; `BPLCON4`; the first two sets, the bloom colours and those of the sprites; then, for 15 bands, a `WAIT` and the 16 colours of the group to reload, in two passes. With the AROS ROM the `UCopList` cannot hold it: AROS copies it into the tail of the BitMap's copper list, which has room for fewer than 570 instructions counting those of the bitplanes, and overruns it (in Copperline the memory got corrupted). The `UCopList` therefore holds only a jump, `COP2LC` and `COPJMP2`, to one of the game's two copper lists, in Chip RAM, which end with the end of the frame. The system rewrites `COP2LC` at every vertical blank, so the jump starts again at every frame.
- **Two lists, for colours without tearing.** When the colours change, for a fade or the bloom, the game writes the list that is not shown and changes the value of the jump in the `UCopList`; the system reads it again at every `ChangeScreenBuffer`, and the new colours arrive all together with the new buffer. So the fade acts on all 64 colours and on all bands, and no band is left halfway. At startup the game compares the list with the program, word by word: 0 differences.
- **The paintings are chunky**, one byte per pixel, compressed with an LZ of our own (section 5); at the season change they are decompressed row by row into a 64 KB ring, each row is converted to planes in the hidden buffer with a merge c2p (`planar.rs`), and the blitter copies the screen into the other buffer, with the screen off.

## 3. Time

- The core advances at **60 ticks per second**, the screen at **50 frames per second**. To keep the games identical to the other platforms, **6 ticks are advanced every 5 frames**: one per frame and two in the fifth. That makes 60 ticks in 50 frames.
- The buttons are read once per frame and count for all the ticks of that frame, as on the other platforms when a frame carries more ticks.
- The presenter's animations follow the frames, not the ticks, with springs and gravity in 16.16 fixed point.

## 4. Architecture

Clean architecture as in the Rust game (ADR 0002). Correction after the choice of Rust: no core in C. The game is the `amiga/hirahira-amiga` crate, outside the workspace, which uses `hirahira_core` and `hirahira_garden` as they are:

| Module | What it does | Where it is tested |
| --- | --- | --- |
| `controls` | raw keys and joystick become the core's `Buttons`; 6 ticks every 5 frames; the frames passed, from the EClock | on the Mac, `cargo test` |
| `look` | what to draw: positions and frames of the flowers, ghosts, previews, the decorations of kakejiku and ema | on the Mac, also with the reference game |
| `motion` | the pair to the pixel, frame by frame: falling, sliding and rotating with the desktop's springs, in fixed point | on the Mac |
| `sprites` | the hardware sprites without calls: the bank's 15 colours, the flowers in its places, the 64-wide images and the data chains the DMA reads | on the Mac |
| `field` | the field's cells, composed by the CPU in chunky over the painting | on the Mac |
| `formats` | the `.hhp` paintings, the `.hhs` sheets, the `.hhc` flower cells and the font metrics (since the `feat/amiga-hires` branch; before, ILBM and `.planes`) | on the Mac |
| `unpack` | the LZ decoder of the paintings and the sheets, `no_std` and without `unsafe` | on the Mac, also from the encoder's tests in `hirahira_assets` |
| `question` | the question before quitting (ADR 0026): Q, the answers, and the washi card below the ema, written by the assets (`question.hhq`) | on the Mac |
| `planar` | the c2p: 16 chunky pixels into 8 words, one per plane, with merges | on the Mac, against the bit-by-bit loop |
| `copper` | the copper program: the bands, the 24-bit colours, the sprites | on the Mac |
| `sys` | the hand-written bindings: exec, graphics, intuition, dos, lowlevel and timer.device, with the library base and the LVO | only on the Amiga |
| `display`, `app`, `assets` | screen and double buffer, the game loop, the assets in the executable | only on the Amiga |

The calls go through `src/call.s`: a GNU assembler function that loads d0–d7 and a0–a5 from a structure, puts the base in a6 and jumps to the LVO. `_start` is there, without libnix. Audio, menu and settings, which will come, will have their own modules.

### System calls only

The game uses the operating system instead of programming the chipset directly:

- **The screen:** a 320×256 Intuition screen with 256 colours, opened with `OpenScreenTags`.
- **The double buffer:** `AllocScreenBuffer` and `ChangeScreenBuffer`, with `WaitTOF`.
- **The drawing:** `BltBitMap` to redraw the whole screen from the painting after the season change. The field's cells and the parts of the ema that change were composed by the CPU (correction of step 4, below); on the hires screen with 6 interleaved planes the blitter does them again, with a queue of `QBlit` in parallel with the CPU (section 10, "The blitter").
- **The palette:** season blends and the pause grey with `LoadRGB32` and `SetRGB32`.
- **The copper gradients**, if they are needed, only with a system `UCopList` (`CWAIT`, `CMOVE`), without touching the registers.
- **The hardware sprites:** `GetSprite`, the 64-wide `pointerclass` pointer and a `UCopList`; the data chains are written by the game in Chip RAM, because `ChangeExtSpriteA` does not hold up with the AROS ROM (below, "The hardware sprites").
- **The input:** keyboard and mouse from IDCMP, joystick and CD32 pad with `ReadJoyPort` of lowlevel.library. The library is on the Workbench 3.1 disk, not in the ROM: if it is missing, the fire button is read from CIA-A, without writing.
- **The AGA chipset:** if it is not on, `SetChipRev(SETCHIPREV_BEST)` is called, as C:SetPatch does at startup. With the AROS ROM without a system disk it is needed: without it, a screen with 6 to 8 bitplanes appears black.

**Advantages.**

- It also runs on the A4000, on AmigaOS 3.2, in the emulators with the AROS ROM and with modern accelerators.
- One day it could open a screen on an RTG graphics card, with Picasso96 or CyberGraphX, with paintings in more colours. Not now, but `gfx/` must allow it: it asks the display database for the video mode, instead of taking the chipset for granted.
- Multitasking stays active, the exit is clean by construction and WHDLoad is not needed.
- Much less assembler, perhaps none.

**Risks.**

- System calls cost more than direct access. It is measured at step 4, on the 030 profile at 50 MHz, with the worst case: a burst with many flowers and particles.
- If the 50 frames per second do not hold there, direct access is used only in the hot spots, always in a clean way: for example the blits with `OwnBlitter` and `QBlit`.

**Measured at step 4.** With 8 bitplanes in lowres the chipset leaves little of the Chip RAM bus to the blitter and the CPU. In Copperline, on the 68030 at 50 MHz with the AROS ROM:

- restoring the field and the ema from the painting every frame with `BltBitMap` cost 16 ms, and 16 flowers with `BltMaskBitMapRastPort` another 24 ms: 48 ms per frame, against the 20 of the budget;
- now the CPU keeps the composed field in Fast RAM, in planes, and composes in it only the changed cells, from the painting and from the flowers cut out there; then it writes to Chip RAM the cells changed since the last time that buffer was drawn. The cells are 20 pixels: a cell's row always fits in a long word that starts on a word, shifted by 0, 4, 8 or 12 bits, and is written with a single 32-bit write per row and plane. In the same way the niches and the paper of the ema are recomposed when previews or score change, and only the changed rows are written: `BltMaskBitMapRastPort` is no longer used. No direct access to the chipset.
- what is in a cell stays abstract, a stack of sprites (`field.rs`): with the hardware sprites, below, only the settled flowers stay in the composed field.

### The hardware sprites

Since 15 December 2026 the falling pair and the squares of where it will land no longer go through the composed field: they are on the AGA sprites, 64 pixels wide. So the pair falls smoothly, one pixel at a time, slides sideways and rotates as on the desktop, without recomposing cells. With the bloom the petals are on the sprites too.

| Channel | Bank | What |
| --- | --- | --- |
| 0 | even, 225–227 | Intuition's pointer, empty |
| 1 | odd | free: on its own it would read three colours of the pair |
| 2 and 3, attached | odd, 241–255 | the falling pair: one image of 64 × 40 rows with the two flowers, the pivot above the other |
| 4 | even, 233–235 | the petals of the kind of flower with the most cells in the bloom |
| 5 | odd, 249–251 | the landing squares: one piece if they are close, two if not, reusing the channel lower down |
| 6 | even, 237–239 | the petals of the second kind |
| 7 | odd | free, like 1 |

**The colours.** `BPLCON4` gives each half of the sprites its own bank: the even channels read the one from 224, the odd ones and the attached ones the one from 240. A sprite on its own uses three colours of its bank, channel *n* the colours 4 × (*n* / 2) + 1, + 2 and + 3. In the pair's bank 240 is the transparent one. At every new pair 15 colours are chosen among the 64 fixed ones: all those of the seven frames of the two places, and if there are more than 15 the least used is merged with the nearest, weighting green more, until 15 remain. The distances between the 64 fixed colours are computed once per painting: choosing costs a fifth. The two flowers of the pair therefore always come from their own colour families, with the outline and the leaves. The light tone of each of the two flowers is then put in places 9 and 10 of the bank, the ones channel 5 reads on its own: so the landing squares take the colour of their flower without one more bank, and the pair does not change, because its pixels follow the place. The bank of the pair that comes next is prepared two flowers per frame while the other falls, and is shown as soon as there is no pair: on the 68020 all together they cost 80 ms. Only the bank's 16 colours are loaded, with `LoadRGB32`, twice, once per buffer; the same for the game's bank, from 224, when the colours of the bloom or of the petals change.

**The landing squares** are an outline with the corners removed, as big as an open flower, in the light tone of the family of the flower that lands: they read well on the veil. They took the place of the checkered ghosts, which the user did not want. On the hires screen, since 16 December 2026, they are no longer on the sprites: the blitter draws them in the field (below, "The sprites on the hires screen").

**The bloom.** The cells of a group that blooms are redrawn once, in the seven reserved colours of the game's bank (224, 228–232, 236: those no even sprite reads); then the animation is palette only. The seven colours are chosen as for the pair, among those of the group's open flowers; the seven go first towards the light, the warm white of the paper tinted a quarter with the season's light silk, for 10/36 of the burst, stronger at every link of the chain, and then towards the middle tone of the veil under the field, up to 35/36. When the core removes the flowers, each cell is recomposed once with the painting. Only one group at a time has the colours: if another arrives while the cells of the earlier one have not yet gone back to the painting, it waits, and its cells stay open flowers. Preparing it costs about 27 ms on the 68030: it is done over three or four frames, and the flash shrinks into the time that remains. The changed cells are recomposed at most 4 per frame, first those of the game, from the bottom, then those that go back to the painting, then those that enter the bloom, from the top, like a wave: the core does not wait, only the drawing is delayed.

**The petals.** When the bloom's charge ends, the two kinds of flower with the most cells take a channel each, 4 and 6, with their three tones, body, light and shadow, in the game's colours; the frost uses the greys. One or two petals leave per cell, at most 16 in all, of 7 × 5 pixels in five drawings that turn. They go with the wind to the right, sway and fall slowly, as on the desktop, for a little over 2 s. Each channel is reused vertically: the petals sorted by row become pieces of the chain, and a petal that does not fit in the piece, at most 64 pixels wide, skips that frame.

**What the system does and what it does not.** Tested in Copperline with the AROS ROM:

- `GetSprite` reserves channels 2–6, as the system asks, and `FreeSprite` gives them back at exit;
- the 64-pixel width is set by the system: the empty pointer is a `pointerclass` object 64 wide (`POINTERA_WordWidth` 4), and from there Intuition writes the sprite bits in `FMODE` for the whole screen. Without `pointerclass` it goes back to the `SetPointer` pointer, and the pair to the composed field. Not with Kickstart 3.1: there `FMODE` stays `$3`, and the sprite bits are written by our copper list (section 10, "The blitter squares");
- `VideoControl` with `VTAG_SPEVEN_BASE_SET` at 224 and `VTAG_SPODD_BASE_SET` at 240 is called, for the real Kickstarts; the AROS ROM records it but does not apply it, and the bank is also set by the `UCopList` with a `CMOVE` of `BPLCON4`;
- the sprite data no: with the AROS ROM `AllocSpriteDataA` gives an `ExtSprite` without data and does not accept `SPRITEA_Attached`, and `ChangeExtSpriteA` with that sprite hangs the machine a few frames later. The data chains, with the control words, are written by the game in its own Chip RAM, 4 KB per channel;
- the channel pointers are set by a `UCopList` on the screen's ViewPort, which the system merges into the copper lists of both buffers: at the start of the screen `CMOVE` of `SPRxPT` to the chain and of `SPRxPOS` and `SPRxCTL` for a dummy row, row 2. The dummy row is needed: the DMA reads the control words in the vertical blank, before the copper reaches the ViewPort, and only this way does it read new ones. After that, the DMA follows the chain on its own;
- the chains are prepared in Fast RAM with the frame, and copied to Chip RAM, only the changed words, right after the buffer swap, together with the field that goes on the screen. If the beam, read with `VBeamPos`, is already inside the field, the next vertical blank is awaited. On the 68030 it never happens; on the stock A1200 about once every 12 frames.

The screen's `HSTART` and `VSTART`, 128 and 44, are measured in Copperline: the `DxOffset` and `DyOffset` words of the ViewPort and of the View are zero with the AROS ROM. With a real Kickstart they have to be checked again.

**The sprites on the hires screen** (`feat/amiga-hires` branch). The sprites are hires (`SPRES` in the copper list), 64 screen pixels wide, and the screen is interlaced: a field shows only the even rows or only the odd ones. Each chain is therefore prepared for the coming field, with the rows of its parity, and the parity is read from `VPOSR` (the `LOF` bit) right after `WaitTOF`; if the field is not the expected one, the chains are redone. The pair is 80 pixels wide when it is sideways: two pairs of attached channels, a strip of 128 pixels.

| Channel | Bank | What |
| --- | --- | --- |
| 0 | even, 225–227 | Intuition's pointer, empty |
| 2 and 3, 4 and 5, attached | odd: the flower's bank, 64–175, or 241–255 | the falling pair: the 15 colours of each flower's bank, or of the merged bank |
| 6 | even, 237–239 | the bloom's petals, with the three tones of the kind of flower with the most cells |
| 1 and 7 | odd | free, for one more layer |

The choice: the two attached pairs are needed by the pair 80 pixels wide; channel 6 remains for the petals, one only instead of two as in lowres. Until 16 December 2026 channels 1 and 7 carried the two landing squares: on their own they read places 1–3 and 13–15 of the pair's bank, so the light tones were there and the pair had 13 colours. Now the squares are in the field, drawn by the blitter, and the pair has all 15 colours of its bank.

**The squares in the field.** The landing cell is always empty: under it there is only the painting, already in planes in Chip RAM. The square is one more content of the empty cell, in the logic of the changed cells and of the double buffer (`blitter::Square`, `Field::cell`). On the cell's two whole words a single cookie-cut blit, D = A·B + ¬A·C, writes square and painting together, all 6 planes: A is the mask, B the solid colour, C the painting in Chip RAM, not the screen. The third word is shared with the neighbouring cell: there C must be the screen, to leave the neighbour's pixels, and the cell is put back from the painting with the usual masked copy, then the square on top, with a one-word blit. Three blits in all, 3600 blitter cycles per cell against the 4560 of a flower. It is erased with the copy of the cell from the painting, like an empty cell. The mask is there twice, for the even and for the odd columns, shifted by 8 pixels; the colour is a solid block per place, in the light tone of the flower taken from the colours of the field's flowers (3–23): the mask gives the shape, so one block serves both columns. In Chip RAM they are 8.6 KB; the two chains of channels 1 and 7 that are no longer needed were 8 KB.

The shape is the one from before: horizontal sides of 2 rows, one per field, so that they do not flicker with interlace, and vertical sides of 2 hires pixels. Two hires pixels are as wide as one lowres pixel, that is as two interlaced rows are high (an interlaced PAL hires pixel is 16/15 of its height wide): the outline has the same thickness on all sides. A single pixel, 35 ns, frays into the colour of the nearby painting on an RGB monitor or a television and almost disappears in the light areas of the veil; three would make it heavier than the horizontal sides.

The square is updated with the field, at 25 Hz. The cells where a square appears or goes away are composed first, before the other changed cells and within the same limit of 6 per frame (`field::advance`): so the square appears in the first frame drawn after the tick in which the pair changes column or lands. The bloom uses the screen's colours 24–31, no longer those of the sprites. The core always runs at 60 ticks per second, 6 ticks every 5 fields; the composed field is redrawn at 25 Hz, every other field, and the sprites move at every field.

### The settings

The settings are written in the same TOML format, version 1, as the Rust game (ADR 0013). Correction to the approved plan: as system programs do, they are read from `ENV:HiraHira.prefs`, the copy in RAM that AmigaDOS makes at startup, and saved in `ENV:` and in `ENVARC:HiraHira.prefs`, which survives a reboot.

## 5. Assets and memory

The assets are generated from the existing Rust, with a new binary in `hirahira_assets` (step 3):

- **The flowers:** 6 places for each season, 7 frames each of 20×20 pixels, with the outline, in 8 bitplanes with the mask.
- **The backgrounds:** cropped to 4:3, reduced to 320×256, with kakejiku, ema and veil painted on top, and brought to 160 colours with error diffusion, after the 64 fixed colours; the last 32 are left to the game and to the sprites.
- **The score digits:** seven brush strokes as on the desktop, 14 pixels high.
- **The font:** EB Garamond as a bitmap. With the SIL Open Font License, the licence goes with the disk (ADR 0021).
- **The audio:** 8-bit samples, at about 16 kHz; the music rearranged for 4 channels.

The provisional converter of step 2, `amiga/tools/background.py`, already makes the backgrounds: 768 bytes of palette and 8 bitplanes of 40×256 bytes, 82 688 bytes in all.

**The memory.** In Chip RAM there is only the data the chipset must read:

| What | How much |
| --- | --- |
| two 320×256 screens with 8 bitplanes | 160 KB |
| the painting of the season shown, to redraw the background after the season change | 80 KB |
| the flowers of the season shown: 6 × 16 frames, 2 bytes × 16 rows × 8 bitplanes plus the mask | about 27 KB |
| during the wave of the season change, also the flowers of the incoming season | about 27 KB |
| the audio samples, which Paula reads from Chip RAM | 12 424 bytes, the whole `sounds.hha` unpacked, since step 6 (ADR 0031) |

Everything else is in Fast RAM: the code, the other paintings and the flowers of the other seasons, compressed or not. They are copied to Chip RAM at the season change.

**In the game, inside the executable.** The assets of `assets/build/amiga` go into the executable with `include_bytes!`, in a section of their own: the four garden paintings in compressed ILBM, with kakejiku and ema already painted, the four flower sheets and the score digits with their metrics. They are 377 KB, and the executable weighs 435. The choice, against loading them from disk:

- **pro:** a single file, which starts the same from the CLI, from the Workbench and from the ADF disk, with no paths or assigns; no dos.library code to read and check files; AmigaOS loads it all at startup, in Fast RAM if there is any; the season change does not wait for the floppy, which reads about 20 KB per second;
- **con:** the paintings of all the seasons are in memory even though one is seen. They are 296 KB: little on 16 MB of Fast RAM, an eighth of the 2 MB of a stock A1200;
- **when to change:** with the other arenas, or with paintings for RTG, the paintings will go on disk and be read at the season change, while the screen is off.

The memory today: in Chip RAM the two screen buffers, the painting with kakejiku and ema and the chains of the five sprite channels, about 260 KB. In Fast RAM, besides the executable, about 195 KB (estimate: they were 160 before the bloom): the painting under the field and under the parts of the ema that change, the composed field and ema, the flowers of the season shown and the digits, cut out row by row, the open flowers in the bloom's colours, the squares, the table of the distances between the 64 fixed colours (16 KB), and for the sprites the same flowers colour by colour, those of two pairs in the places of their bank, the petals and the chains to copy.

**On the hires screen** (`feat/amiga-hires` branch) the assets change format:

- **the paintings** are `.hhp`: 640×512, one byte per pixel, compressed with an LZ of our own on bytes and nibbles, with the 24 fixed colours and the copper's 17 sets of 16 in the header. The encoder is `crates/hirahira_assets/src/amiga/pack.rs`, with optimal parsing over the matches found; the decoder is `amiga/hirahira-amiga/src/unpack.rs`, `no_std`, without `unsafe` and without allocations, tested by the encoder's tests through `#[path]`. Since 2 January 2027 their tokens and literals are in Huffman codes (`coded.rs`, `coded.s`; "the paintings in Huffman codes", below). The four of the garden weigh from 77 to 106 KB, from 3.1 to 4.3 times less than the 320 KB in chunky;
- **the flower sheets** are `.hhs`, compressed chunky: 7 columns × 6 rows of cells of 40 (the side of a flower), the six frames of the six places and the frost, about 10 KB per season; the digits too, 620 bytes;
- **the frost** is redrawn from the desktop's `FROST` rig, reduced to 40 pixels, in the three ice tones, 21–23, the same in every season, with the outline in the shadow; since 27 December 2026 the lines between its petals come from the rig itself and the tones meet in a halftone, chosen by the user among three (#90): before, the lines were lost among the brush strokes;
- the executable weighs 678 KB and the ADF disk uses 675 KiB of 880 for it: 204 KiB remain.

At the season change the game decompresses the painting row by row into a ring of 103 rows, inside the composed field, and converts each row to planes in the hidden buffer; the blitter then copies the screen into the other buffer. In chunky only the parts of the painting under the field, the ema that changes and the question's card remain, about 131 KB (141 KB with the debug panel's 10 KB until 20 December 2026: the service ema of ADR 0035 keeps the painting under it only while it is open); there is no longer a planar background. In Chip RAM: two 640×512 buffers with 6 planes, 480 KB, plus the sprite chains, two per channel, and the two copper lists. On the stock A1200 everything is in Chip RAM, executable included: after the screen about 20 KB remain (correction of 15 December 2026: before, the planar background and the whole painting in chunky, 566 KB, and there the screen did not open).

**From disk, since 16 December 2026.** The season assets are no longer in the executable: `make game` lines up in `HiraHira.dat`, season by season, the `.hhp` painting, the `.hhs` flower sheet and the `.hhb` banks (since 20 December 2026, after the four seasons, the words of the service ema, `service.hhe`, read only when D opened it, and since the fix for the stock A1200 once after the first painting, ADR 0035); in the executable remain the digits and their metrics, and the sizes of the pieces to find them in the file. The game keeps a single season, in a buffer as big as the biggest one, and of the painting shown it keeps the header with the colours apart. The first season is read before opening the screen; the next one is read while playing, with asynchronous dos.library packets (`ACTION_SEEK` and `ACTION_READ` on the file's port, one step per field), and at the season change the game waits for it only if it has not arrived yet. From the floppy at true speed, in Copperline: the first season in 7.2 s with Kickstart 3.1 and 7.8 s with AROS, about 22 KB/s; the others always arrived before the change, wait 0. The painting is decompressed in assembler (`hirahira_unpack`, then in `call.s`, in `unpack.s` since 20 December 2026) into a sliding buffer, the screen buffer that is not shown while the screen is off: the LZ window is 64 KB, and when the buffer is full only the last 64 KB are kept. The executable weighs 168 KB and `HiraHira.dat` 638 KB; the ADF disk holds them. On the stock A1200, with the screen open, 628 KB of Chip RAM remain with Kickstart 3.1 and 438 KB with AROS.

**Two disks, since 19 December 2026.** Disk 1, `hirahira.adf`, holds what the game needs and plays alone. Disk 2, `hirahira-extra.adf`, volume `HiraHiraExtra`, is optional and holds `HiraHira.ext`, the extras: a container with a table of contents by season and kind of section, today the sway frames of the falling pair, one section per season, which the game reads one season at a time, like the seasons of disk 1, and only if it finds the file (`PROGDIR:` first, then `HiraHiraExtra:`, without requesters). The second drive is needed because disk 1 stays in DF0: during play: on an A1200 with the internal drive only, disk 2 can be used only with the game copied to a hard disk. The format, the measures and what the extras will hold next are in "Status, 19 December 2026: the second disk and the swaying pair" (section 10).

## 6. Audio

Paula has 4 8-bit channels: 3 for the music and 1 for the effects. The options, in order of preference:

| Option | What it does | Costs |
| --- | --- | --- |
| `audio.device` | the system device: the 4 channels are allocated and the samples sent with `CMD_WRITE` | almost no CPU, because Paula plays on its own with DMA. The music has to be sequenced by us, note by note, with I/O requests and a timer: more code and a precision of about one frame |
| AHI | the audio system that also works with sound cards | it mixes on the CPU: on the 68030 it costs part of the time the drawing needs. The licence has to be checked before using it |
| Frank Wille's ptplayer | a ProTracker player in assembler, with the effects on a chosen channel | public domain. It writes Paula's registers, so it is used only after allocating the 4 channels with `audio.device`, the clean way to take them. Only if `audio.device` is not enough |

The music is rearranged for 4 channels, one of the risks of section 11.

**Accepted at step 6, 19 December 2026 (ADR 0031):** `audio.device` only to take the four channels; then the game writes Paula's registers itself, from its loop after the sprites' chains or, if the loop has not, at the vertical blank, from exec's chain or from its own interrupt on the bare machine, with no I/O requests and no timer. Paula plays looped instruments drawn from the desktop's timbres; the game plays the desktop's composer note for note, and its cues and ambience. Channels 0 and 1 the chords, 2 the melody, 3 the effects, which also take the others when they are quiet. No AHI, no mixing on the processor, no ptplayer. The sound is on disk 2: without it the game is silent. The measures are in "Status, 19 December 2026: the sound" (section 10).

## 7. Emulators and tests

### Copperline, the main emulator

[Copperline](https://github.com/CopperlineHQ/Copperline) is an Amiga emulator written in Rust, licensed GPL-3.0-or-later. Checked on 15 December 2026 on the official repository:

- **The version:** 1.5.0, from 19 December 2026, since 29 December in CI and in the site's player; the measures below say which version they were made with. The project started in June 2026 and has a release every week or two.
- **The accuracy:** it emulates OCS, ECS and AGA at the colour clock. It has profiles from the A1000 to the A4000, and for the A1200 the 68030, the frequency and the RAM of the accelerator can be chosen. `amiga/a1200.toml` describes the reference machine; the frequency becomes 49.66 MHz, the nearest multiple of the colour clock.
- **The ROM:** it starts with the included AROS ROM, with no files to obtain.
- **Installing on the Mac:**
  - with Homebrew, `brew tap copperlinehq/copperline https://github.com/CopperlineHQ/Copperline`, `brew trust copperlinehq/copperline`, `brew install copperline`. The formula builds from source, with Rust;
  - or the universal `.dmg` disk image of the release. It is not signed by Apple, so Gatekeeper rejects it if it comes from a browser. On this Mac 1.4.0 is installed in `/Applications`, fetched with `gh` and checked against the release's SHA-256 sums.
- **The command line:** `--run` starts an executable from the build folder. `--exit-on-return` ends when the program exits and returns its exit code. `--expect-screenshot` with `--native-screenshots` compares the screen at 320×256, pixel by pixel. Everything works without a window, so in CI. The result does not depend on the machine: the screen of "hello AGA" captured on the Mac and on Linux is identical.

**Automatic tests.** Copperline is deterministic: the same actions give the same run. There are two ways:

- **The traces.** A test build of the game writes, for every tick, the fingerprint of state and events to WinUAE's debug port, at `$BFFF00`. Copperline prints it on the host's console, and CI compares it with the trace of the Rust core. So the identity test of step 1 also runs on the emulated 68030, and checks the compiler too. On a real Amiga those addresses are CIA-B registers: it writes only if the uaelib trap at `$F0FF60` is there, which exists only in emulators.
- **The inputs.** The input scripts (`--script`, `--joy-after`, `--press-after`) and the recording (`--record-input`) press keys and joystick at precise emulated instants. With `--expect-screenshot` they check whole games, menu included. They are needed from step 4 on.

**The website.** Copperline has a "publishing kit" that makes a single HTML page with the emulator in WebAssembly, the AROS ROM and the game's disk. The Amiga version could therefore run on the website. Three conditions:

- the game must work with the AROS ROM: the real Kickstarts cannot be redistributed. With system calls only it is already so for "hello AGA";
- the page must carry Copperline's GPL licence and the link to the sources, and the APL licence of the AROS ROM. The game stays a separate program, loaded as a disk;
- the page's weight and the speed in phone browsers have to be measured.

To be decided after step 8.

### WinUAE, the second reference

WinUAE is the historical reference for accuracy, with a debugger and profiling. Since 6.1.0 of 8 December 2026 there is also a native application for macOS on Apple Silicon, in the release of `reinauer/WinUAE` on GitHub. It serves to confirm on a second emulator what is seen in Copperline, which is young: the timings of step 4 and the audio of step 6.

### The real hardware

The final test, at step 8, on an A1200 with an 030.

### Discarded

| Emulator | Why |
| --- | --- |
| Amiberry | the plan's first choice; it runs on macOS and is installed on this Mac (8.3.0), but Copperline adds the test without a window |
| FS-UAE | active (3.2.35 stable, 5.0 in testing in December 2026), but it adds nothing to Copperline and WinUAE |
| vAmiga | it emulates the A500, A1000 and A2000, with OCS and ECS: no AGA |

## 8. The Rust probe

HiraHira's core is already `no_std`, without allocations and without dependencies. If it compiled correctly for the 68030, it would not have to be rewritten in C and determinism would be guaranteed by construction. The probe of step 2 checks this.

### How it is made

- **`amiga/rust-core`:** a crate outside the workspace that uses `hirahira_core` as it is. It plays the reference game of the test `the_same_seed_and_buttons_replay_the_same_game`, with seed 2026, 20 000 ticks and the buttons from an xorshift with seed 11. It computes from it an FNV-1a fingerprint of events, field, score and pairs, the same on every machine: every integer goes in as 8 little-endian bytes. On the Mac the fingerprint is `8007f19c`, and a test checks it.
- **`amiga/rust-probe`:** an executable all in Rust, without libnix, that plays the game and says whether the fingerprint is the Mac's.
- **The toolchain:**
  - Rust nightly of 13 December 2026, with LLVM 23.1.7, target `m68k-unknown-none-elf` (tier 3), `-C target-cpu=M68030`, `-Z build-std=core,compiler_builtins` and `compiler-builtins-mem`;
  - rustc runs natively in an image of our own, `amiga/rust-probe/Containerfile`, arm64 on the Mac and amd64 in CI. The amiga-gcc image exists only for amd64, and on the Mac rustc emulated by qemu crashes;
  - GNU binutils ld for m68k gathers the objects into a single relocatable ELF, with code and constants in the same section and without the unreachable sections (`rust-probe/one-hunk.ld`, `--gc-sections`). It is needed because the backend addresses `.rodata` with 16-bit PC-relative offsets, which in the Hunk format do not cross from one hunk to another;
  - vlink, from the amiga-gcc image, turns it into a Hunk executable.
- `make rust-probe` does everything and launches the executable in Copperline.

### The result with the nightly's LLVM

- **It compiles and links:** a Hunk executable of 10 KB, against the 87 KB of "hello AGA", which are almost all the painting.
- **It is fast:** the game of 20 000 ticks, that is 5 and a half minutes of play, takes about 0.9 emulated seconds on the 68030 at 50 MHz. Less than a thousandth of the time it represents. The figure is indicative: it was measured with the wrong code, and was not measured again with the right one.
- **But it plays another game:** the fingerprint is `367c0065` instead of `8007f19c`. With different `opt-level`s it changes, on the core from before the arenas: `s` gave another wrong fingerprint, 1 did not finish, `z` panicked, 0 did not link because the code exceeds the 16-bit branches.

### Why: errors in LLVM's m68k backend

Bisecting leads to the field geometry: `Position::offset` uses `u8::checked_add_signed`, and in certain loops the sum is wrong. The minimal case, in `rust-probe/src/lib.rs`:

```rust
for index in 0..=2u8 {
    for by in -1..=1i8 {
        let sum = black_box(index).checked_add_signed(black_box(by)).map_or(0xFFFF, u32::from);
        // sum is 0xFFFFFFFF for 0 - 1 and the index itself for 1 - 1 and 2 - 1: 3 sums of 9 wrong
    }
}
```

The generated code shows the first two errors:

```text
addb  %sp@(14),%d6     ; the sum
scs   %d4              ; the carry
cmpib #0,%d3
smi   %d3
eorb  %d4,%d3          ; the flags say whether the sum is valid...
movel %a0,%d3          ; ...but this copy changes them: MOVE to a data register writes N and Z
bnes  ...              ; and the branch reads the flags of the copy
```

1. **The flags.** The backend inserts a register copy, `move.l %a0,%d3`, between the instruction that sets the flags and the conditional branch. On the 68000 a `move` to a data register writes the N and Z flags, so the branch decides on the copy and not on the comparison. The backend does not consider the copy a write of the flags register, so any pass after register allocation can put it there.
2. **The constant.** `0xFFFF` goes into an address register with `movea.w #-1`, which sign-extends it: it becomes `0xFFFFFFFF`.

With these two fixed, the 9 sums come out right again but the fingerprint stays wrong. Two more errors, found by bisecting the game tick by tick:

3. **The division.** 32-bit `divu.l` and `divs.l` are encoded as `divul` and `divsl`, with two registers: the quotient and the remainder. If they differ, the CPU writes the remainder into the second. The backend leaves it at zero, so a division with the quotient outside d0 wipes d0. The assembler text is right: the error is visible only in the object, and GNU objdump shows it (`divull %d7,%d0,%d6`).
4. **The lost index.** The address of an object on the stack plus a register becomes the address of the object: the register is lost in the choice of the addressing mode. It hit compiler-builtins' `memcpy` with unaligned sources, which wrote two bytes of zeros: the state of the random generator lost its high 16 bits at the game's first copy.

A fifth, seen and not fixed: `and.l #65535, %aN`, an instruction that does not exist, which the encoder silently turns into an AND on the data register with the same number. It appears only in compiler-builtins functions for `f16` and complex numbers, which do not enter the probe. Fixed on 20 December 2026 by patch 0008, when it had turned up in the game too (section 10, "Status, 20 December 2026: the AND on an address register").

None can be worked around in our code: the first happens in any `select` lowered as a branch, the fourth in any address on the stack plus a register. As decided with the user, no reports or PRs are opened towards LLVM or Rust.

### The probe with our llc

The four fixes are patches of our own, in `amiga/llvm-patches/`, with tests in LLVM's style: each fails with the nightly's LLVM and passes with the patches, and all 175 tests of the m68k backend pass. The README explains the base, how to apply them and how to build. Since 22 December 2026 the patches and their tests are in [blue-noah/llvm-m68k-builds](https://github.com/blue-noah/llvm-m68k-builds), which builds llc for Linux and macOS; `amiga/tools/llc.sh` downloads its release.

- **Without recompiling rustc.** rustc compiles with `-C save-temps`, which leaves the bitcode; our llc compiles it, with the options rustc gives its own LLVM; then ld and vlink as before. With the original llc this chain gives the same code as rustc, function by function. `make rust-probe-patched` does everything.
- **llc** is the nightly's LLVM 23.1.7, with only the M68k target, Release with assertions. On the Mac with M4: 6 minutes and 53 seconds the first time, about 5 seconds after a change to the backend; 2.8 GB of sources and 771 MB of build, outside the repository, in `~/.cache/hirahira/llvm-m68k`.
- **The result:** the reference game gives `8007f19c`, the same fingerprint as the Mac, and the 9 sums are right. It holds for all the `opt-level`s tried, with an executable of 13 KB:

| `opt-level` | Fingerprint | Wrong sums |
| --- | --- | --- |
| 2, the one in `Cargo.toml` | `8007f19c` | 0 of 9 |
| 3 | `8007f19c` | 0 of 9 |
| `s` | `8007f19c` | 0 of 9 |
| `z` | `8007f19c` | 0 of 9 |
| 1 | `8007f19c` | 0 of 9 |

The probe's criterion is therefore met. A risk remains: five errors in a small core say the backend has others, and the platform code (graphics, system calls, inline assembler) will touch parts the probe did not touch. That is why the fingerprint in Copperline must be kept as a gate in CI.

**In CI**, llc is not there yet. Two ways, with estimated costs: an image with llc already compiled, rebuilt only when the patches change, or the Actions cache with the key made from the commit and the patches. On a standard 2-core runner the build probably takes from 1 to 2 hours, once for every change of the patches; llc weighs 83 MB. The repository is private, so those minutes count against the Actions quota.

### The options

| Option | What | Status |
| --- | --- | --- |
| (a) all in C | the core rewritten in C, with the trace test; platform, graphics and audio in C with system calls | possible, but no longer needed because of the compiler: it costs a second code base to keep identical |
| (b) core in Rust | the core crate as a static library, with platform, graphics and audio in C | the core compiles correctly with our llc. Mixed linking remains open: bebbo's ld crashes on rustc's ELF archive (an assertion in `bfd/amigaos.c` and a segmentation fault), and vlink rejects some Hunk objects of the image's libnix and libgcc (`Misplaced HUNK_END`, `Misplaced HUNK_ABSRELOC32`) |
| (c) all in Rust | hand-written bindings to the AmigaOS libraries: library base and LVO offset, calls in inline assembler or with small vasm stubs | **recommended**. The core compiles correctly with our llc; the rest of the chain is proven: `_start` without libnix, a Hunk executable of 13 KB, ld and vlink |

**Recommendation:** (c), all in Rust, which is also the user's stated goal. It avoids mixed linking, which in (b) remains to be solved, and avoids the second code base of (a). The conditions:

- llc with our patches enters CI, with an image or with the cache, and `make rust-probe-patched` becomes a check of the `amiga` job;
- every new backend error is fixed with a patch and a test in `amiga/llvm-patches/`, like these four;
- at every new nightly the patches are applied again on its LLVM;
- if the backend got things wrong too often in the platform code, we go back to (a): C remains the way out.

**The user's decision, 15 December 2026: (c), all in Rust**, with our llc. C remains the way out only if the backend were wrong in a way that cannot be worked around. Step 1 of the roadmap changes: no longer the core in C, but llc in CI and the fingerprint gate (section 10).

### The game in Rust

The first playable version is the `amiga/hirahira-amiga` crate (section 4), compiled with the same chain as the probe: rustc with `-C save-temps`, our llc, ld and vlink. Two differences:

- **The "large" code model.** The game's code exceeds 32 KB, and with the "small" model the backend addresses every datum with a 16-bit `lea (sym,%pc)`: vlink rejects the out-of-range references (`Error 25: 16bit R_PC reference out of range`). With `-code-model=large` data is addressed with `move.l #sym`, a 32-bit absolute relocation that the Hunk format can move: code, data and assets can be in separate hunks (`hirahira-amiga/game.ld`).
- **`call.s`.** A GNU assembler function, assembled by `m68k-linux-gnu-as`, calls the libraries: it loads d0–d7 and a0–a5 from a structure, puts the base in a6 and jumps to the LVO. `_start` is there.

The demo (`HiraHira DEMO`, `make game-demo`) plays the reference game with the whole game, screen and drawing included, and gives `8007f19c`: the same core, in the same executable as the game. With `HiraHira DEMO SUMMER` (or `SPRING`, `AUTUMN`, `WINTER`; `make game-run GAME_ARGS="DEMO WINTER"`) the demo starts in that season of the garden, for screenshots: only the painting changes, the game and the fingerprint stay the same.

**Two new backend errors**, the sixth and the seventh, found by the game and fixed like the first four, with a patch and a test in `amiga/llvm-patches/`:

6. **The carry read from X** (patch 0005). `(select (x == 0), y, -1)` becomes an OR with a mask made from the carry of `cmp x, 1`, and the mask was `subx d,d`. SUBX reads the X flag, but CMP and TST do not write it: the mask came from the carry left by an earlier addition. `u32::try_from(u64).unwrap_or(u32::MAX)` gave `u32::MAX` for small values. Now it is `scs` plus `ext`, which read C.
7. **The MOVEMs merged in the wrong order** (patch 0006). The pass that merges register saves to neighbouring stack slots into a single MOVEM added a register below the chain if it was lower than the highest one, not lower than all of them. MOVEM writes in register order from the lowest address, so two values swapped slots: the base of intuition.library came back as another value and the game jumped to `0 - 612`.

Neither of the two could be worked around reliably in our code, and neither asked for going back to C: each is a fix of a few lines in the backend. With seven patches the 177 tests of the backend pass, and `make rust-probe-patched` still gives `8007f19c`. The seventh came from the falling pair: the turning flower stayed out of its column, because the angle read from the earlier pose was wrong.

**Our own linker.** The user proposed replacing vlink with a linker written by us in Rust, from m68k ELF to Hunk, to have a Rust-only image, native on arm64 and amd64. It makes sense: the vlink sources can no longer be downloaded from the authors' site and the image that contains it exists only for amd64. But linking is not the problem: the ld and vlink chain already does it. The linker is written when (b) or (c) is chosen, as the first job. It will have to handle `HUNK_HEADER`, `HUNK_CODE`, `HUNK_DATA`, `HUNK_BSS`, `HUNK_RELOC32` and `HUNK_END`, the relocations `R_68K_32`, `R_68K_PC16` and `R_68K_PC32`, code and constants in the same hunk and the collection of unreachable sections.

## 9. Toolchain

- **The C image:** `docker.io/stefanreinauer/amiga-gcc:gcc-v16.2-20261201`, pinned by digest. It contains bebbo's amiga-gcc with GCC 16.2, in the AmigaPorts build, vasm, vlink, the NDK 3.2 and the amitools. It weighs about 1 GB and exists only for amd64: on the Mac it runs emulated, and for compiling C that is enough.
- **The licences** are in ADR 0024. Two corrections:
  - vasm and vlink, in the licence of November 2026, are no longer limited to non-commercial use: use is free, but distributing modified versions and using them to train machine learning models is forbidden;
  - their sources can no longer be downloaded from the authors' site: the links give 404 and they can only be taken from the image.
- **bebbo's repository:** it moved from GitHub, where it no longer is, to Codeberg and to `franke.ms/git`.
- **The Rust probe image:** about 950 MB, native.

## 10. Roadmap

Each step is a PR.

| # | PR | Content | Acceptance criteria |
| --- | --- | --- | --- |
| 1 | llc in CI and the fingerprint gate | Corrected after the choice of Rust: no core in C. llc with our patches enters CI, through an image or the cache (section 8), and `make rust-probe-patched` and `make game-demo` become checks of the `amiga` job | in CI the fingerprint `8007f19c` on the emulated 68030, from the probe and from the game |
| 2 | Toolchain and "hello AGA" | pinned image, `make amiga`, a 320×256 screen with 256 colours and a painting, waiting for a key or the fire button, clean exit; CI job; Rust probe | Hunk executable; in CI the screen identical pixel for pixel and the exit with 0 in Copperline with the AROS ROM |
| 3 | Asset exporter | new binary in `hirahira_assets`: flowers, backgrounds, fonts, audio | regenerable and identical assets |
| 4 | Playable field | AmigaOS bindings in Rust, session, 6 ticks every 5 frames, drawing the field with double buffering, ADF disk | 50 frames per second on the 030 profile in the worst case, measured in Copperline and in WinUAE |
| 5 | Animations | fixed-point presenter, season change wave, palette blends | tests with input scripts and expected screens |
| 6 | Audio | `audio.device`, 3-channel music and effects on 1 | the recordings checked by measurement against the desktop's (the user does not listen before merging) |
| 7 | Menu and settings | the menu in English, `ENV:` and `ENVARC:` | settings that persist after the emulator restarts |
| 8 | Distribution | LHA archive and HDF disk; the test on a real A1200 | a complete game on the hardware |

**Status.** Step 2 is in the PR "Toolchain and hello AGA":

- `amiga/Makefile` with `make amiga`, `make run`, `make check` and `make rust-probe`;
- `amiga/hello/hello.c` opens the screen, shows the spring painting in 192 colours and returns to the Workbench or the shell on a key, a click or the joystick fire button. Tested in Copperline with the AROS ROM: the screen is identical pixel for pixel to the converter's image, and the exit is clean;
- the CI `amiga` job compiles in the image and runs the same test in Copperline;
- the Rust probe is in section 8.

Step 8 no longer includes WHDLoad: with system calls only it is not needed.

**Status, 15 December 2026: the first playable version.** On the local branch `feat/amiga-port`, not yet in a PR, there is decision (c) and the bulk of step 4:

- `amiga/hirahira-amiga`: the game all in Rust, `make game`, `make game-run`, `make game-demo` and `make adf`. The ADF disk boots in Copperline with the AROS ROM: `copperline --config amiga/a1200.toml --floppy-speed 0 amiga/build/hirahira.adf`;
- it plays: the pair descends, moves, rotates and drops fast; the flowers land, the groups bloom and vanish, with a simple animation (they turn and close); when the field is full the wave closes them from the top and the season changes, with the painting and the palette fading out and back in. The ema shows the score and the next two pairs;
- keyboard (arrows, Z and X, also S; A and D no longer, below; W and Q no longer rotate since 18 December 2026, as on the desktop) and joystick with `ReadJoyPort` from lowlevel.library, or from the registers if it is missing: fire rotates. Esc exits cleanly, with 0; since 18 December 2026 Q pauses and asks "Quit HiraHira?" on a washi card below the ema, and Y, Q again or Return exit the same way (ADR 0026);
- the starting season comes from the system date; an A1200 without a clock starts from 1 January 1978, so in winter;
- no sound (since step 6 there is, ADR 0031), no menu, no high scores, no pause: the core has no end of the game, and when the field is full play moves on to the next season, as on the other platforms.

**The measures**, in Copperline 1.4.0 with the AROS ROM, which leaves the 68030 data cache off. The game measures every frame with the EClock and writes the measures to the emulator console:

| Machine | Average work per frame | Worst while the flowers bloom | Late frames | Painting change |
| --- | --- | --- | --- | --- |
| A1200 with 68030 at 50 MHz and Fast RAM, whole reference game (344 s) | 7.5 ms | 39.9 ms | 4.4 % | 0.42 s, with the screen off |
| the same, the first 120 s | 6.9 ms | 35.3 ms | 2.9 % | 0.42 s |
| stock A1200, 68EC020 at 14 MHz, Chip RAM only, 120 s | 50.2 ms | 172 ms | all: about 12 frames per second | 1.83 s |

Measures of 15 December 2026, with 20-pixel cells, the full-screen painting and the ema composed by the CPU. With 16-pixel cells they were, in the same order: 5.8 ms, 30.8 ms and 6.8 %; 5.4 ms, 27.9 ms and 5.1 %; on the stock A1200 33.6 ms, 112 ms and about 19 frames per second. The bigger cells cost: each cell has 400 pixels instead of 256, and its row fits in a long word instead of a word. There are fewer late frames than before because the ema no longer uses `BltMaskBitMapRastPort`, which cost more than a millisecond per flower or digit.

On the 68030 the 50 frames per second hold almost always: the budget is 20 ms, and the average work uses little more than a third of it. The frames that overrun are those in which many cells change together, that is the big blooms, the drops after a bloom and the end-of-season wave: composing a cell costs about 0.9 ms and writing it into a buffer about 0.5 ms. On the stock A1200 the game runs at about 12 frames per second; the game's time stays right, because on each round the core runs the ticks of the frames that really passed, measured with the EClock, up to three.

**Status, 15 December 2026: the hardware sprites.** On the local branch `feat/amiga-sprites` the falling pair and the ghosts are on sprites (section 4): the pair descends one pixel at a time, slides sideways with the bounce of the spring and rotates through the diagonal, as on the desktop (`motion.rs`). The reference game still gives `8007f19c`. The same measures, with the sprites:

| Machine | Average work per frame | Worst while the flowers bloom | Late frames | Worst frame |
| --- | --- | --- | --- | --- |
| 68030, whole reference game | 7.6 ms (was 7.5) | 38.4 ms (was 39.9) | 4.7 % (was 4.4) | 0.56 s (was 0.42), at the painting change |
| 68030, the first 120 s | 7.1 ms (was 6.9) | 34.2 ms (was 35.3) | 3.7 % (was 2.9) | 0.56 s (was 0.42) |
| stock A1200, 120 s | 56.7 ms (was 50.2) | 157 ms (was 172) | all: about 11 frames per second (was 12) | 2.5 s (was 1.8) |

Blooms cost less, because the pair no longer dirties the field cells. What costs more is the pair on the sprites at every frame, 5–6 ms on the stock A1200 and less than 1 ms on the 68030, and loading the 16 colours of the bank at every pair, twice: these are the extra late frames on the 68030. At the season change the 42 flowers of the season are converted colour by colour, less than 80 ms on the 68030, with the screen off: pixel by pixel it was 200. On the stock A1200 the chains are copied into Chip RAM while the beam is already in the field about once every 12 frames, and then the game waits one frame.

**Status, 15 December 2026: the bloom with the palette.** On the local branch `feat/amiga-bloom` the bloom no longer recomposes the cells at every step of the animation: it redraws them once in the seven reserved colours, and the flash and the fade into the veil are palette only; the changed cells are recomposed at most 4 per frame; the petals fly on sprites 4 and 6, and the landing squares on 5 (section 4). The reference game still gives `8007f19c`. The measures, before and after, and with the bloom switched off entirely (the flowers stay open until they vanish) as a reference:

| Machine | Average work | Worst while they bloom | Worst without painting change | Over 20 ms | Late, of which while they bloom | Frames per second |
| --- | --- | --- | --- | --- | --- | --- |
| 68030, whole game, before | 7.6 ms | 38.4 ms | 38.4 ms | 296 | 749, 315 | 46.0 |
| 68030, whole game, without bloom | 6.8 ms | 22.3 ms | 28.5 ms | 118 | 460, 22 | 46.8 |
| 68030, whole game, after | 8.0 ms | 27.3 ms | 28.4 ms | 296 | 693, 94 | 45.8 |
| 68030, 120 s, before | 7.1 ms | 34.2 ms | 34.2 ms | 73 | 203, 88 | 46.9 |
| 68030, 120 s, after | 7.7 ms | 24.1 ms | 28.0 ms | 68 | 184, 27 | 46.8 |
| stock A1200, 120 s, before | 56.7 ms | 157 ms | 176 ms | all | all | 11.5 |
| stock A1200, 120 s, without bloom | 48.3 ms | 97 ms | 190 ms | all | all | 12.8 |
| stock A1200, 120 s, after | 63.3 ms | 124 ms | 190 ms | all | all | 10.3 |

On the 68030 the late frames while the flowers bloom are a third of what they were, and the worst without a painting change, 28 ms, is the one that is there even without the bloom: a frame that catches up several core ticks at once, or the pair's bank converted all at once when it is not ready (about 20 ms). The bloom alone now costs at most 7–8 ms in a frame. The average work rises by about 0.5 ms: the petals, the five sprite chains and the bloom checked at every frame. On the stock A1200 blooms cost less, but the average work rises by 12 %: the petals and the extra chains are paid at every frame, and there a frame is already three times the budget.

**Status, 15 December 2026: the hires screen.** On the local branch `feat/amiga-hires`, born from `feat/amiga-bloom`, the game is on 640×512 interlaced with 64 colours with the copper (section 2, "The hires screen"): 40-pixel cells, the compressed chunky paintings, the interlaced hires sprites, the bloom in colours 24–31, the redrawn frost. The lowres stays on `feat/amiga-bloom` and is no longer a goal. The reference game still gives `8007f19c`, and the copper list is equal to the program (0 differences). The measures, over the whole game, on the 68030 at 50 MHz in Copperline with the AROS ROM, data cache off:

| Measure | Value |
| --- | --- |
| rounds of the main loop per second (one round per video field, the goal is 50) | 24.9; the game field is redrawn every other round, about 12.5 times per second |
| average work per round, including the painting changes | 26.1 ms; over 20 ms in 4487 rounds out of 10 039 |
| fields skipped, sprites arrived late, chains redone for the wrong parity | 4857, 2741, 3580 |
| worst without a painting change | 105 ms |
| drawing the field and the ema, average (including the full redraws at the season change) | 23.6 ms |
| colours in the copper list and in the palette, when they change | 3.1 ms on average, 10.9 at most |
| sprites per field: pair, squares, petals | 9.9 ms on average: 3.8, 2.6 and 1.6; at most 44 ms |
| painting change, with the screen off | decompression from 1.24 s (winter) to 1.53 s (summer), c2p 0.19 s |
| stack used | 8.3 KB of 16 |
| executable, ADF disk | 678 KB; the ADF uses 675 KiB of 880 |

The game is playable and the play is right, because the core runs the ticks of the time that really passed, but it does not hold 50 fields per second: half of the fields are skipped, and the pair moves about 25 times per second instead of 50. The cost is almost all in the code that LLVM's m68k backend generates: it keeps constants and variables on the stack and reloads them, and with the data cache off every access costs. The c2p in Rust cost 0.6 s for the painting; rewritten in assembler in `call.s` (`hirahira_c2p16` and `hirahira_c2p_row`), 0.19 s, and the rounds per second went from 21.2 to 24.9.

Found and fixed during the work:

- **the overrun stack:** the copper program is about 6 KB, and the game kept three copies of it on the stack to rebuild it, plus two word lists of 3 KB: with 16 KB of stack it wrote below it, into the tail of the assets hunk, right on the digits. Now the program is rebuilt in place (`Program::rebuild`, `Program::EMPTY`) and the words are written straight into Chip RAM. The game measures the stack it uses: 8.3 KB;
- **the `UCopList` too long** for the AROS ROM (section 2): it now jumps to the game's lists;
- **the decoder**: the short copies, nearly all of them, byte by byte instead of calling `memmove`.

**Status, 15 December 2026: pushing the A1200.** On the same branch, after the user tried the hires. The goal: the calm moments at 50 fields per second, and the 68020 of the stock A1200 as the machine on which we decide whether an optimisation is worth it.

- **The debug layer, D.** One key cycles through: off, numbers, numbers and colour bar. It was F10 before, because D moved right; then the user chose D and removed A and D from moving, which stays on the arrows. W, S and Q stay as before, without their companions: W turns, S descends, Q turns backwards. The numbers sit in a 160×64 panel below the ema, from (400, 216), with fixed paper and ink (colours 1 and 2), and are redone twice a second: updates and fields per second, ms per field, average and worst, skipped fields, late sprites, stack, moment (calm, bloom, petals, change) and the cost of each part (core, drawing, sprites, colours). Below the ema the panel covers painting only: it touches neither the field nor the parts of the ema that change, and rewriting it, 160×64 pixels twice a second, adds to the drawing only when it changes. The bar writes `COLOR00` at the start of each part, but waits for the end of the lines in which the copper loads colours into another bank (`Program::banked_lines`), so it never changes a colour of the painting; the system resets colour 0 at every frame. When off, the layer costs one comparison per field. The report on the console, at exit, splits every measure by moment. Since 20 December 2026 the panel and the bar are replaced by the service ema (ADR 0035): a washi tablet of 192×136 below the question's card, with two pages, words in Italian from EB Garamond and measures that add up.
- **The 68020.** The game is compiled for the 68020 (`target-cpu=M68020`, `GAME_CPU` in the `Makefile`), and runs the same on the 68030. `amiga/a1200-stock.toml` is the Copperline profile of the stock A1200: 68EC020 at 14 MHz and 2 MB of Chip RAM, without Fast RAM. `make game-run MACHINE=a1200-stock.toml` and `make game-demo MACHINE=…` choose the machine.
- **The Chip RAM of the stock A1200.** Before, the game did not open the screen: after loading, 1.1 MB of Chip RAM is left, and the game wanted 1.4. Now:
  - the painting is no longer kept whole in chunky (320 KB) nor in a third bitmap (246 KB): it is decompressed row by row into a ring of 103 rows (64.4 KB, more than the format's 64 KB window), inside the composed field that is recomposed anyway; each row is converted to planes in the hidden buffer, and the blitter copies the screen into the other buffer, with the screen off. Only the parts under the field, under the changing ema and under the debug panel (since ADR 0035 under the question's card) stay in chunky (about 141 KB);
  - on the stock A1200: 1.13 MB free at start, 0.61 MB before the screen, about 20 KB with the screen open. The executable is 685 KB: 118 of code and 567 of assets, of which 526 are the four garden paintings;
  - the painting change costs more: decompressing by rows with the c2p of each row, 2.1–2.3 s on the 68030 (it was 1.5 + 0.2), about 6 s on the stock A1200, with the screen off;
  - with the AROS ROM and little memory, `OpenScreen` and `AllocScreenBuffer` freed the same block twice ("Memory freed twice", `FreeMem` called by the ROM) and then the machine stopped: it happened only before this work, when the memory was not enough, and it belongs to the AROS ROM.
- **The sprites: two variants per channel.** Each channel has two chains in Chip RAM, one for the even lines and one for the odd lines of the interlaced field. If a piece moves without a new image, only the two control words are written, and the channel pointer in the two copper lists when the variant changes: 4 bytes instead of the whole chain (`sprites::Shown`, `Write`, `Display::commit`). The landing squares redo the image when the flower changes, not when they move.
- **The pair: one flower per sprite pair.** Before, the pair was a 128-pixel image on sprites 2–5, redone at every step of a rotation or a slide: 13 ms on the 68030 and 64 ms on the 68020. Now the pivot is on sprites 2 and 3, in front, and the satellite on 4 and 5, each with its own position: turning and sliding write only the control words.
- **The copper colours on their own.** The bloom, the pair's bank and the petal colours touch only colours that the copper loads; they no longer reread the painting nor reload the 256 colours of the system palette twice.
- **The 68030 data cache** is switched on with `CacheControl` for the duration of the game and put back as it was at exit. Copperline does not model its timings: the measures do not change, the gain will show on a real board.
- **`FMODE`**: the game looks in the View's copper lists (`LOFCprList` and `SHFCprList`) for the value the system writes, and prints it in the report. With the AROS ROM it is not there: its video driver writes the register elsewhere, and Copperline does not show the chipset registers from the command line. With 6 hires planes it must be at least 32 bits, otherwise the screen would not show; whether it is 64 bits remains to be measured, with a real Kickstart or in WinUAE. Updated on 16 December: the game reads `FMODE` from the lists of the ViewPort's `DspIns`, which the AROS ROM fills too. With AROS it is `$F`: 64-bit bitplanes and 64-wide sprites. With Kickstart 3.1 it is `$3`, 16-wide sprites. Corrected on 16 December: I had written that on screen the sprites stayed 64 wide, but with the Kickstart they did not show at all. The DMA read the 64-bit chains as empty pieces, and the pair, the squares and the petals were missing, without errors or jumps in the measures. Now our list writes `FMODE` at the top with the system's bitplane bits and those of 64-wide sprites (`Program::widen_sprites`), only if the system leaves them off: with AROS it stays a `NO-OP`.

The measures, in Copperline 1.4.0 with the AROS ROM, 60 s on the 68030 and 90 s on the stock A1200 from the start of the demo. Work, drawing, colours and sprites in ms per field shown, average, and the worst for work; "before" is the branch at the start of the work, compiled for the 68030 (on the stock A1200: the first game that opened the screen, with the same row-by-row painting):

| Machine, moment | Fields shown | Skipped | Late sprites | Average / worst work | Drawing | Colours | Sprites |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 68030, calm, before | 826 | 428 | 198 | 17.4 / 74.0 | 10.9 | 4.3 | 8.8 |
| 68030, calm, after | 1015 | 250 | 27 | 11.9 / 63.7 | 9.5 | 3.8 | 4.0 |
| 68030, bloom, before | 291 | 178 | 100 | 18.0 / 64.1 | 14.6 | 11.2 | 4.4 |
| 68030, bloom, after | 308 | 176 | 95 | 18.9 / 69.6 | 14.3 | 8.5 | 4.4 |
| 68030, petals, before | 254 | 222 | 100 | 25.5 / 84.6 | 12.7 | 4.3 | 15.8 |
| 68030, petals, after | 295 | 183 | 142 | 22.1 / 74.6 | 10.9 | 3.8 | 10.2 |
| stock A1200, calm, before | 237 | 378 | 148 | 111.6 / 319.5 | 62.7 | 22.4 | 56.5 |
| stock A1200, calm, after | 248 | 373 | 116 | 72.8 / 276.4 | 56.5 | 15.7 | 27.2 |
| stock A1200, bloom, before | 125 | 199 | 58 | 104.3 / 355.4 | 77.6 | 54.4 | 23.4 |
| stock A1200, bloom, after | 151 | 239 | 64 | 96.8 / 392.1 | 84.7 | 31.1 | 22.9 |
| stock A1200, petals, before | 103 | 206 | 84 | 187.2 / 398.1 | 65.9 | 21.6 | 107.6 |
| stock A1200, petals, after | 100 | 200 | 83 | 134.0 / 343.0 | 64.5 | 15.4 | 65.7 |

The whole reference game on the 68030 still gives `8007f19c`, before and after; "before" here is already compiled for the 68020, with the debug layer:

| Moment | Fields shown | Skipped | Late sprites | Average / worst work |
| --- | --- | --- | --- | --- |
| calm, before | 6577 | 3327 | 1455 | 18.2 / 78.1 |
| calm, after | 8359 | 1968 | 180 | 11.7 / 70.2 |
| bloom, before | 1488 | 1094 | 448 | 23.8 / 83.6 |
| bloom, after | 1571 | 1012 | 508 | 20.8 / 77.1 |
| petals, before | 869 | 685 | 335 | 26.9 / 94.8 |
| petals, after | 983 | 576 | 406 | 22.0 / 81.7 |
| season change, before | 1155 | 1471 | 439 | — |
| season change, after | 1158 | 1039 | 251 | — |

On the stock A1200 the whole game also gives `8007f19c`, but it does not finish in 900 emulated seconds: the core catches up at most three fields per round, and with rounds of 75–140 ms the game there runs slower than real time. After the work, over the whole game: in the calm 3844 fields shown and 5532 skipped, 1634 late sprites, average work 72.2 ms and worst 297; in the bloom 104.6 ms, in the petals 126.3.

In the calm on the 68030 the late sprites went from 198 to 27 in a minute and the average work from 17.4 to 11.9 ms, under the budget of 20; the skipped fields remain, because drawing the field, 9.5 ms on average, adds to sprites and colours and, in the fields in which cells change, goes over 20 ms. On the stock A1200 the average work of the calm dropped by a third, but it is still almost four times the budget: drawing weighs more than everything else together. The timing probes, removed before the commits, said where: on the 68020 a recomposed ema costs 25 ms, composing the changed cells 10 ms and writing them 15 ms, and at every field the cell stacks 3.6 ms, the list of changed cells 3.7 ms and the field's sprites 4.7 ms.

**The proposals**, for big changes that the user must decide. The first three, the blitter for the cells, the blitter with the mask and the interleaved bitplanes, were approved and done ("The blitter", below); the others remain proposals.

- **The blitter for the cells.** Today each changed cell is composed in Fast RAM, or in Chip RAM on the stock A1200, and written with the c2p into both buffers: two c2p per cell. The blitter can copy the cell from the buffer just shown to the hidden one (6 planes, 40×40: about 6 × 40 × 3 words), in parallel with the CPU, which meanwhile prepares the sprites; a `QBlit` or a wait for the blitter before the buffer swap. On the stock A1200 it removes half the cost of writing the cells; with `BLTPRI` on, the blitter steals all the free Chip RAM cycles from the CPU, and there the CPU reads its code from Chip RAM: to be measured, with and without. The same goes for restoring the painting under the debug panel and for the ema digits.
- **The blitter with the mask (cookie-cut)** for the flowers: it needs the flowers in planes with their mask, in Chip RAM (about 42 flowers × 7 frames × 1.2 KB per plane), and the Chip RAM of the stock A1200 has no room for them. With the paintings read from disk (below) it has.
- **Interleaved bitplanes for the whole screen.** The rows of the 6 planes one after the other (modulo = 5 rows): a blit with the mask covers the 6 planes in a single operation instead of six, and the CPU writes a cell with a single advancing pointer. Costs: the exporter writes the paintings already in interleaved planes, or the row c2p writes in the new order (`planar.rs`, the c2p in assembler, `Planes::write`); with `AllocBitMap` and `BMF_INTERLEAVED` the screen stays the system's; the copper does not change, the plane pointers are written by the system. It is the prerequisite of the two proposals above.
- **Dual playfield.** AGA hires interlaced with 2 × 4 planes: behind, the painting and the veil; in front, the field, the pair in the field, the ema and the numbers.
  - The colours: playfield 2 chooses its bank with `PF2OF` in `BPLCON3` (for example 16 colours from 16 to 31), playfield 1 uses 0–15, with 0 transparent; the sprites stay on 224–255 with `BPLCON4`. The copper reloads the 16 colours of the painting by bands, as today, but each band sees 16 of them instead of 32, plus the fixed ones; in front, 15 colours and transparent, for the flowers of one season, the paper and the ink: today the flowers have 18 of them plus the 3 of the frost, so it would need one colour family fewer, or colours that change by bands in front too.
  - The gain: the painting is no longer restored under the cells or under the ema, and the veil is not redrawn; a cell that empties is a cell of zeros in the front planes. The field and the ema can move over the painting (parallax) by changing only the pointers or the scroll of a playfield.
  - The DMA cost: hires at 640 pixels is 160 colour cycles per line. With `FMODE` = 3 (64 bits) a plane costs 10 cycles per line: 6 planes 60 cycles, 8 planes 80; 100 cycles instead of 80 are left to the CPU and the blitter, 20 % fewer in the screen lines. With `FMODE` at 32 bits a plane costs 20 cycles: 6 planes 120, 8 planes all 160, which cannot be done. Dual playfield with 8 planes therefore needs `FMODE` = 3, and on the stock A1200, where the CPU also reads its code from Chip RAM, it slows down everything else; with 4 + 3 planes (7) the cycles are 70, and 7 colours are left in front.
  - The veil: today it is in the painting, in the band's colours. Behind a dual playfield it is kept in the painting (it costs only band colours, as now), or it is made in front with a dither of a simulated semi-transparent colour, which with 15 colours costs one of them.
  - The quality: a static preview of spring, made with the real exporter, 16 colours per band of 32 lines and the same dither as today, beside the current painting, is in `doppio/confronto-intero.png` and `doppio/confronto-zoom.png` among the delivered files. The pinks of the tree and the veil are a little flatter, the rest almost the same. The simulation is optimistic: it does not remove the 4 reload lines of each band.
  - The mixed variants: dual playfield only in the bands of the field, changing `BPLCON0` from the copper (the field takes up almost the whole height, so it helps little); or the painting in 6 planes as it is and the field on a third plane of reused sprites, which AGA does not have.
- **The paintings from disk.** The four garden paintings are 526 KB of the 685 of the executable, in Chip RAM on the stock A1200. Reading them from disk at the season change frees about 390 KB of Chip RAM, as much as the flowers in planes with the mask need; it costs a few seconds of floppy with the screen off, or less from a hard disk.
- **`FMODE` and `BLTPRI`**: `FMODE` is read with a real Kickstart (above); `BLTPRI` is measured with the cells copied by the blitter. If the system leaves `FMODE` at 32 bits, the 6 planes take 120 of the 160 cycles of each line, and writing it at 64 bits from our copper would free 60 of them for the CPU of the stock A1200, which there also reads its code: it is the first measure to take on a real machine.

**Status, 15 December 2026: the blitter.** On the same branch, after the user approved the first three proposals above. The others, dual playfield and the paintings from disk, remain proposals.

- **The debug layer with D.** A and D no longer move the pair, the arrows remain; D cycles through the debug layer. W turns, S descends and Q turns backwards, as before: they remain without their WASD companions. Since 18 December 2026 W and Q no longer turn, as on the desktop: only S remains.
- **Interleaved bitplanes.** The screen opens with `SA_Interleaved`: in a row the 6 planes are one after the other, 480 bytes per row. Nothing else needed touching: the system writes the modulo into the copper list itself, the c2p writes through `BytesPerRow` and the BitMap's plane pointers, and the exporter and the decompression work on chunky rows, which do not see the plane layout. At opening, the game checks that the two buffers really are interleaved. The captures of the field and the ema are identical pixel for pixel to before.
- **The field with the blitter.** A changed cell is copied from the shown buffer, if it is already there as it is, or redone: the painting under the field, in planes in Chip RAM, then a blit with the mask (cookie-cut, D = A·B + ¬A·C) for each flower of the stack, on all 6 planes together. Copies of whole words read only A (two cycles per word instead of four): a cell is two and a half whole words, 8 cycles per line of a plane instead of 12. The ema is split into two parts, the niches with the previews and the paper with the score, which are redone one at a time; the digits are images with the mask, with one extra word for the shift. The blitter model in `blitter.rs` performs the same blits on the Mac, and the tests compare them with the field composed in chunky as before.
- **CPU and blitter together.** The blits of a frame go into a queue (`blits.rs`) and to the system with a single `QBlit`: the node's routine (`call.s`) starts the next blit in the blitter interrupt, and the cleanup sends a signal to the task. Meanwhile the CPU writes the colours and prepares the sprites of the next field, and waits for the signal with `Wait` only before the buffer swap: no busy waiting.
- **The Chip RAM.** The chunky painting under the field and under the ema, the composed field and the ema image are gone; in their place, the planar painting under the field (86 KB) and under the ema, and the masked images of the open and budding flowers, of the frost and of the flowers carried away (25 images of 2.8 KB) and of the digits. The other frames, birth and rotation, belong to the pair only, on the sprites. The decompression ring sits in the shown buffer, black while the painting is drawn. On the stock A1200, with the screen open, 103 KB of Chip RAM are left instead of 26.
- **Lighter sprites.** In the calm the slow fields were those in which the pair or the landing squares had a new image: up to 10 and 14 ms on the 68030. The flower now goes from indexed pixels to planes with one c2p call per row, without the chunky image, and the landing square is a fixed bit mask put into the planes of its colour. The petals' round uses the same per-row c2p.
- **The bloom one step per frame**: the colours, then the images of the flowers carried away, only of the kinds in the burst, one per frame: the start of a bloom cost up to 80 ms on the 68030. The lines in which the copper loads another bank are recounted only when the program changes, not when only the colour values change: the bloom colours cost half.
- **The pair to half a pixel.** The pair that slides or turns moves by half a hires pixel, 35 ns, the finest step of AGA sprites (the `SH0` bit of `SPRxCTL`), that is a quarter of a lowres pixel. Vertically the lines are already the half lines of the interlaced field. I did not add more rotation frames: each one asks for one more row in each season's flower sheet (11 KB in chunky, in Chip RAM on the stock A1200) and one more conversion per flower at every rotation, exactly where the sprites cost most.
- **`BLTPRI`** is switched on with the `NASTY` argument for the duration of the queue, and switched off at the end.

The measures over the whole reference game, in Copperline with the AROS ROM; "before" is the branch before this work (the same games as "Pushing the A1200"). Work, drawing, colours, sprites and blit wait in ms, average; drawing, colours and the wait in the rounds that draw, one in two:

| Machine, moment | Fields shown | Skipped | Late sprites | Average / worst work | Drawing | Colours | Sprites | Blit wait |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 68030, calm, before | 8359 | 1968 | 180 | 11.7 / 70.2 | 9.6 | 3.8 | 3.9 | — |
| 68030, calm, after | 10 404 | 122 | 34 | 7.1 / 30.4 | 3.8 | 0.3 | 2.1 | 4.1 |
| 68030, bloom, before | 1571 | 1012 | 508 | 20.8 / 77.1 | 15.9 | 8.8 | 4.9 | — |
| 68030, bloom, after | 2058 | 435 | 198 | 11.8 / 36.6 | 6.9 | 2.3 | 3.4 | 4.5 |
| 68030, petals, before | 983 | 576 | 406 | 22.0 / 81.7 | 13.1 | 3.9 | 9.3 | — |
| 68030, petals, after | 1442 | 254 | 245 | 12.6 / 40.5 | 4.1 | 0.3 | 6.3 | 3.5 |
| stock A1200, calm, before | 3844 | 5532 | 1634 | 72.2 / 297.0 | 61.2 | 15.7 | 24.8 | — |
| stock A1200, calm, after | 4048 | 5313 | 1740 | 40.4 / 112.5 | 19.6 | 2.8 | 15.0 | 11.6 |
| stock A1200, bloom, before | 1101 | 1692 | 427 | 104.6 / 454.5 | 97.6 | 33.1 | 23.9 | — |
| stock A1200, bloom, after | 1173 | 1542 | 338 | 53.3 / 178.4 | 43.5 | 8.8 | 11.2 | 11.7 |
| stock A1200, petals, before | 464 | 904 | 320 | 126.3 / 423.2 | 73.2 | 16.0 | 54.7 | — |
| stock A1200, petals, after | 517 | 952 | 355 | 78.4 / 186.5 | 21.3 | 3.1 | 36.3 | 11.9 |

The game gives `8007f19c` on both machines.

"Colours", before, included the buffer swap; after, the swap is in the blit wait. On the 68030, in the calm, the skipped fields went from 1968 to 122 (1.2 % of those of the calm) and the late sprites from 180 to 34; in a minute from the start of the demo, 5 skipped out of 1289. It is not yet "without skips": the worst rounds, up to 30 ms, are those in which a pair lands and in the same round the ema, the bank and the sprite images change. In the bloom and the petals the late sprites remain, 198 and 245: they arrive late when the round before has overrun the field, and the pair with them. To keep it always on time, the pair would have to be written before everything else even when the chains are redone in a hurry, or the petals would need a ceiling of work per field.

Where the time goes on the stock A1200, in the calm, in a round that draws (ms): core ticks 8.2; the drawing, that is the cell stacks, the changed cells and the choice of blits, 19.6; the colours 2.8; the sprites 15.0; the blit wait 11.6. The blitter works while the CPU does colours and sprites, but there the CPU reads its code from Chip RAM and the two share the same cycles, already few with 6 hires planes: the wait remains, even after 18 ms of colours and sprites. The average work of the calm dropped from 72.2 to 40.4 ms, twice the budget of 20.

`BLTPRI` on the stock A1200, in the same game, on (`NASTY`) and off:

| Moment | Average / worst work, off | on | Drawing, off / on | Blit wait, off / on |
| --- | --- | --- | --- | --- |
| calm | 40.4 / 112.5 | 41.3 / 129.0 | 19.6 / 22.2 | 11.6 / 11.5 |
| bloom | 53.3 / 178.4 | 53.8 / 164.8 | 43.5 / 44.9 | 11.7 / 11.5 |
| petals | 78.4 / 186.5 | 79.2 / 189.3 | 21.3 / 24.6 | 11.9 / 11.8 |

When on, the blitter does not finish earlier by enough to matter, and the CPU, which works in Chip RAM, slows down: it stays off.

Found during the work: backend error 10 (section 8) comes back with a store into an element of a `static mut` array; the timing probes, removed before the commits, worked around it with a pointer passed through `core::hint::black_box`. It is not a new error.

**Status, 16 December 2026: Kickstart 3.1 and our own buffer swap.** On the same branch. The user decided to stay on the single playfield: dual playfield remains a comparison on the branch `feat/amiga-dual`. The reference for the measures becomes a real Kickstart 3.1 (40.068 for A1200), and the AROS ROM must keep being enough.

- **The ROM outside the repository.** The Kickstart is under copyright and its path is personal: it is neither in the files nor in the commits. `make` takes it from the `KICKSTART` environment variable, empty by default, and passes it to Copperline as the ROM (`KICKSTART=... make game-demo`); Copperline also accepts it on the command line. `a1200.toml` no longer has the `rom` line to fill in. The configurations with the ROM used for the measures stay outside the repository.
- **What changes with Kickstart 3.1.** The screen, the copper, the sprites, the blitter with `QBlit` and the play work without touching the game, and the fingerprint is `8007f19c` on both machines. One error, though: `ChangeScreenBuffer` changes the bitplane pointers in the system lists but does not copy the `UCopList` into them again, as the AROS ROM does, so the jump to our list never changed, and new colours reached the screen only when the shown list was rewritten, once in two (seen in a capture of the chipset registers with `--waveform`). Our own buffer swap, below, fixes it.
- **`ChangeScreenBuffer` costs with the AROS ROM, not with the Kickstart.** The wait before the swap, with the blit queue, is 4.1 ms in the calm on the 68030 and 11.6 on the stock A1200 with AROS, 1.1 and 1.3 with the Kickstart; with our swap it drops to 1.1 and 1.5 with AROS and stays the same with the Kickstart. So the swap cost about 3 ms on the 68030 and 10 on the stock A1200 with AROS, and almost nothing with the Kickstart: this confirms the hypothesis that the AROS ROM rebuilds the copper lists at every swap.
- **The buffer swap from the copper lists.** The game no longer calls `ChangeScreenBuffer` (`hooks.rs`, `Display::swap`). The ViewPort's `DspIns` says where its instructions begin in the list of the long field and in that of the short one (`CopLStart`, `CopSStart`): there the game finds the `MOVE`s of the six bitplane pointers and those of the jump to our list, and to swap buffers it rewrites their values, 14 words per list. Each list keeps its own line, the short field's one lower: the parity is right even if a round skips a field. First the game waits for the blit queue, and it writes outside the lines in which the copper reads those `MOVE`s (from line 40 to 44 with AROS, from 41 to 44 with the Kickstart): the buffer arrives whole with the next field, or with this one if the copper has not read them yet, and the previous buffer is redrawn after the vertical blank. If the system rebuilds its lists, for example when bringing the screen to the front, the game notices and finds the places again. The search is a pure function with its tests on the Mac. The AROS ROM does not fill the View's `LOFCprList` and `SHFCprList`, but it fills the `DspIns`: `FMODE` is now read from there too, and it is `$F` with AROS and `$3` with the Kickstart.
- **Why not in our list**, as the brief asked: the copper reaches it at the first line of the screen, at about colour clock 20, and the bitplanes start fetching at `DDFSTRT`, `$38`. Twelve `MOVE`s take 96 (measured: 8 colour clocks per `MOVE`): the first line would start from the system's pointers, and the others would inherit the offset. The system lists write the pointers one line earlier, and there are already two of them, one per field.
- **The calm without skips on the 68030.** The slow rounds of the calm were three things together. The birth and the rotation of the pair redid the images of the two flowers at every frame, 7.4 ms on the 68030: now, once the bank is chosen, all the frames of the two flowers are converted ahead, one per round and only if it fits in the field, and birth and turning copy them. When a pair lands, the core ticks take 8 to 11 ms: that round hands the frame on to the next round, only once, if the drawing usually fits in the field (on the 68030 yes, on the stock A1200 no). After a skipped field the chains of the pair and the squares are prepared and written before the petals, which cost more: the pair no longer arrives late with them. "Late" now counts only the pair and the squares.

The same reference game, whole, with the same executable as before this work, with the AROS ROM and with Kickstart 3.1. Work in ms per field shown, average and worst; "wait" is the wait for the blit queue with the buffer swap, in the rounds that draw:

| Machine, moment | Shown, AROS / Kickstart | Skipped | Late | Average / worst work, AROS | Kickstart | Wait, AROS / Kickstart |
| --- | --- | --- | --- | --- | --- | --- |
| 68030, calm | 10 404 / 10 756 | 122 / 25 | 34 / 2 | 7.1 / 30.4 | 5.5 / 26.2 | 4.1 / 1.1 |
| 68030, bloom | 2058 / 2335 | 435 / 171 | 198 / 69 | 11.8 / 36.6 | 9.8 / 30.5 | 4.5 / 1.3 |
| 68030, petals | 1442 / 1565 | 254 / 111 | 245 / 108 | 12.6 / 40.5 | 10.3 / 36.8 | 3.5 / 0.4 |
| 68030, painting change | 1157 / 1157 | 794 / 546 | 308 / 324 | 75.2 | 72.4 | 5.8 / 2.7 |
| stock A1200, calm | 4048 / 4498 | 5313 / 4858 | 1740 / 1396 | 40.4 / 112.5 | 32.6 / 132.9 | 11.6 / 1.3 |
| stock A1200, bloom | 1173 / 1170 | 1542 / 1527 | 338 / 164 | 53.3 / 178.4 | 46.1 / 182.9 | 11.7 / 1.3 |
| stock A1200, petals | 517 / 528 | 952 / 982 | 355 / 322 | 78.4 / 186.5 | 70.5 / 173.4 | 11.9 / 1.3 |
| stock A1200, painting change | 1159 / 1161 | 1961 / 1941 | 760 / 693 | 191.1 | 182.0 | 12.1 / 2.1 |

The new painting is decompressed and converted in 2.41 s on the 68030 with both ROMs, and copied into the other buffer in 182–186 ms; on the stock A1200 the report's counter saturates at 6.06 s, so it takes at least that long. Free Chip RAM with the screen open on the stock A1200: 102 928 bytes with AROS, 293 192 with the Kickstart; on the 68030 almost the same, 1.36 MB. With the Kickstart neither "Corrupt memory list" nor "Memory freed twice" appears in the report; with AROS they had already stopped appearing before. With the Kickstart `DIWSTRT` is `$2C81`, the sprite origin the game already used, 128 and 44. Corrected on 16 December: here I had written that the pair fell correctly with the Kickstart too, as seen in the captures. It was not true: with the Kickstart the sprites did not show (above, "`FMODE`"), and the captures I had looked at were with AROS. The measures of this section with the Kickstart hold for the CPU's work, which wrote the chains anyway, not for the sprite DMA.

Before and after this work, in the same game, with the two ROMs:

| Machine, ROM, moment | Shown, before / after | Skipped | Late | Average / worst work, before | after | Wait, before / after |
| --- | --- | --- | --- | --- | --- | --- |
| 68030, Kickstart, calm | 10 756 / 10 801 | 25 / 0 | 2 / 0 | 5.5 / 26.2 | 5.8 / 16.5 | 1.1 / 0.8 |
| 68030, Kickstart, bloom | 2335 / 2339 | 171 / 171 | 69 / 0 | 9.8 / 30.5 | 10.5 / 33.1 | 1.3 / 1.2 |
| 68030, Kickstart, petals | 1565 / 1658 | 111 / 16 | 108 / 0 | 10.3 / 36.8 | 10.0 / 35.8 | 0.4 / 0.4 |
| 68030, AROS, calm | 10 404 / 10 767 | 122 / 0 | 34 / 0 | 7.1 / 30.4 | 5.9 / 16.5 | 4.1 / 0.9 |
| 68030, AROS, bloom | 2058 / 2334 | 435 / 175 | 198 / 0 | 11.8 / 36.6 | 10.6 / 31.1 | 4.5 / 1.2 |
| 68030, AROS, petals | 1442 / 1648 | 254 / 27 | 245 / 3 | 12.6 / 40.5 | 10.2 / 35.0 | 3.5 / 0.4 |
| stock A1200, Kickstart, calm | 4498 / 4482 | 4858 / 4883 | 1396 / 1353 | 32.6 / 132.9 | 34.0 / 135.5 | 1.3 / 1.5 |
| stock A1200, Kickstart, bloom | 1170 / 1173 | 1527 / 1543 | 164 / 10 | 46.1 / 182.9 | 47.6 / 174.4 | 1.3 / 1.4 |
| stock A1200, Kickstart, petals | 528 / 509 | 982 / 954 | 322 / 180 | 70.5 / 173.4 | 71.0 / 173.5 | 1.3 / 1.4 |
| stock A1200, AROS, calm | 4048 / 4405 | 5313 / 4859 | 1740 / 1839 | 40.4 / 112.5 | 35.0 / 137.4 | 11.6 / 1.5 |
| stock A1200, AROS, bloom | 1173 / 1177 | 1542 / 1546 | 338 / 217 | 53.3 / 178.4 | 49.4 / 191.4 | 11.7 / 1.5 |
| stock A1200, AROS, petals | 517 / 533 | 952 / 1008 | 355 / 242 | 78.4 / 186.5 | 73.4 / 179.0 | 11.9 / 1.5 |

The game gives `8007f19c` on both machines with both ROMs. On the 68030, in the calm, the skipped fields are 0 out of about 10 800 with both ROMs, and the worst round is 16.5 ms; the pair is never late in the calm and in the bloom, and in the petals 3 times with AROS. In the bloom the skips remain, about 170: there the worst round is drawing the cells in the bloom colours, up to 17 ms. On the stock A1200 the work stays above 30 ms: with the Kickstart our own buffer swap changes almost nothing, with AROS it removes 10 ms of waiting, but the spare fields go to the pair, which is redone after the skips. The pair there still arrives late, because the whole round overruns the field. Free Chip RAM on the stock A1200 drops by 24 KB, to 78 552 bytes with AROS and 268 816 with the Kickstart: 15 KB are the pair's images prepared ahead.

**Status, 16 December 2026: the blitter squares.** On the same branch, at the user's request. The landing squares move from sprites 1 and 7 into the field, drawn by the blitter (section 4, "The squares in the field"), the pair gets all 15 colours of its bank, and channels 1 and 7 stay free for the next step: the per-flower colour banks and one more layer. A fix along the way: with Kickstart 3.1 the sprites could not be seen, because the system leaves `FMODE` at `$3`, 16-pixel-wide sprites, and the DMA read our 64-bit chains as empty pieces; now our list writes the wide-sprite bits at the top (section 2, "`FMODE`").

- **Colour: a mask and a solid block, not one image per tone.** The two ways measured: a 6-plane image for each tone (14 places, 14 × 1440 bytes, one blit per cell as for a flower) or a single mask with the colour set plane by plane (one blit per plane, 12 in all, with the logic function writing one or zero where the mask is). A test in the game, 20 repetitions of 2 cells, gives per cell: square with the mask and the solid block 1.36 ms on the 68030 and 1.94 on the stock A1200 with the Kickstart (1.39 and 2.10 with AROS); a flower 1.67 and 2.31; the copy from the painting alone 0.71 and 1.09; the square plane by plane 1.66 and 3.66 (1.75 and 4.33 with AROS). The mask with the solid block costs the same as the plane-by-plane way in memory, 8.6 KB, and less than half the time on the stock A1200, where every extra blit costs a wait for the blitter.
- **The thickness.** The vertical sides stay 2 hires pixels wide (section 4).
- **When it appears.** The cells of the squares are composed first in the round that follows the tick in which the pair changes column or lands. From the tick to the field that shows it, over the whole game, on the 68030 with the Kickstart: 1 field 1092 times, 2 1953 times, 3 179 times, 4 or more 98 times; with AROS nearly the same. One or two fields is the step of the field at 25 Hz; three or more are the rounds in which the landing pushes the frame to the next round, as for the pair. On the stock A1200 almost always 4 or more, because there the round takes longer than a field.
- **The alternate lines** that the quality agent saw in Copperline, squares and flowers with every other line missing: this is not an error in the parity of the chains. Copperline's native captures weave two fields into one frame, and if the pair or a square moves between the two, both positions show on alternate lines. In the fields taken one by one, with both ROMs, the still pair is whole in two fields in a row, and the blitter squares are the same in both. The only real defect found is the Kickstart one, above.

The whole reference game, before and after, on both machines with both ROMs. Work in ms per field, average and worst:

| Machine, ROM, moment | Shown, before / after | Skipped | Late | Work, before | Work, after |
| --- | --- | --- | --- | --- | --- |
| 68030, Kickstart, calm | 10 807 / 10 853 | 0 / 2 | 0 / 0 | 5.8 / 16.5 | 5.8 / 19.3 |
| 68030, Kickstart, bloom | 2336 / 2341 | 173 / 172 | 0 / 0 | 10.5 / 30.8 | 10.4 / 30.6 |
| 68030, Kickstart, petals | 1656 / 1656 | 19 / 19 | 0 / 0 | 10.1 / 35.0 | 9.8 / 32.9 |
| 68030, AROS, calm | 10 756 / 10 801 | 0 / 3 | 0 / 0 | 6.0 / 16.6 | 5.9 / 20.0 |
| 68030, AROS, bloom | 2331 / 2336 | 179 / 175 | 0 / 0 | 10.6 / 31.4 | 10.6 / 31.2 |
| 68030, AROS, petals | 1649 / 1650 | 27 / 24 | 2 / 0 | 10.2 / 38.5 | 10.0 / 32.9 |
| Stock A1200, Kickstart, calm | 4473 / 4591 | 4874 / 4742 | 1360 / 1157 | 34.3 / 136.4 | 31.5 / 129.9 |
| Stock A1200, Kickstart, bloom | 1170 / 1168 | 1553 / 1542 | 15 / 8 | 48.6 / 186.0 | 47.8 / 166.8 |
| Stock A1200, Kickstart, petals | 513 / 546 | 961 / 1025 | 175 / 163 | 72.3 / 175.8 | 69.3 / 163.1 |
| Stock A1200, AROS, calm | 4448 / 4585 | 4899 / 4803 | 1784 / 1778 | 35.3 / 135.7 | 32.5 / 132.5 |
| Stock A1200, AROS, bloom | 1152 / 1170 | 1519 / 1540 | 210 / 203 | 49.7 / 188.1 | 49.7 / 155.2 |
| Stock A1200, AROS, petals | 524 / 513 | 997 / 978 | 236 / 213 | 74.9 / 181.1 | 71.1 / 175.3 |

"Before" is the game with the `FMODE` fix and the squares still on sprites. The game gives `8007f19c` on both machines with both ROMs. On the stock A1200 the average work drops by 2–3 ms in the calm, because the chains of two channels are no longer written every field, and the pair is late less often. On the 68030 the calm now has 2 or 3 skipped fields out of about 10 800, and the worst round rises from 16.5 to 19–20 ms: it is the landing, which now in the same round redraws the two flowers that came to rest, erases the two old squares and draws the two new ones, about 4 ms more of blitter. Free Chip RAM with the screen: 448 bytes less on the 68030; on the stock A1200 7 KB more, 85 448 bytes with AROS and 275 712 with the Kickstart, because the chains of channels 1 and 7 weighed more than the masks.

**Status, 16 December 2026: the flowers that vanished at the season change.** The user, on the ADF with the squares, with Kickstart 3.1 on the 68030: after a season change the pairs came to rest on cells that looked empty. The core was right (`8007f19c`): the flowers were there in the game but not on the screen. The cause: the new painting is written into both buffers, but only the buffer being redrawn forgot what it had on it; the other one claimed it still had its cells, and every cell that stayed the same was copied from there, that is from the bare painting, then the second buffer copied the first. The same for the ema. It came from drawing with the blitter (`181bbfd`): the earlier game, which composed the cells with the CPU, did not have it, as seen in the captures after the second season change of the reference game with both ROMs. Now both buffers forget cells and ema when the painting is written (`blitter::Buffers`, with its test).

**Status, 16 December 2026: the per-flower colour banks, the exporter.** `hirahira-assets` writes `sprites-<season>.hhb`: for the six flowers and the frost, 15 24-bit colours chosen with k-means in Oklab over all the frames of the flower, and the frames already in the four planes of the attached sprites, compressed (`banks.rs`, about 15 KB per season). The flowers come from a single function, `banks::flowers`, which for now takes the reduced cells from `blossoms.rs`, with the outline in the darkest colour of the flower. The other assets come out the same byte for byte. The game does not read them yet.

**Status, 16 December 2026: the per-flower banks in the game.** On the same branch, from the design approved by the user.

- **The banks in the copper.** After the last band of the field the list loads the season's 7 banks into colours 64–175 (`BPLCON3` banks 2–5, without the transparent ones), once per field: they are needed only by the sprites in the field, and the registers keep them until the next field. The list grows from about 800 to about 1100 instructions (`MAX_INSTRUCTIONS`).
- **The pair's bank** is `OSPRM` in `BPLCON4`: 4 + the flower kind. At the top of the list and at the start of each band there is a wait with a `MOVE BPLCON4` (`SPLITS`, 18 places); every field the game rewrites only those words in both lists (`Program::split_banks`, `Display::poke`). Two equal flowers: one bank. Two different flowers one above the other: the upper bank from the top, and the lower one from the first line of the lower flower, with the parity of the field's line (`sprites::pair_banks`). If that line falls in the lines where the band reloads its colours, the switch comes after the reload: a few top lines of the lower flower can still have the upper bank. I have not seen it in the captures and have not measured it.
- **Two different flowers on the same lines** (the horizontal pair, and halfway through a rotation) take fallback (b): the earlier merged bank of 240, chosen with `Bank::choose` when a pair of two kinds is born, with the frames converted colour by colour. It is the only moment the game chooses colours during play, and it happens often: in the reference game 61 % of the fields with the pair (on the 68030 4295 out of 7069), 378 pairs. In the three fields before the merged bank is ready the pair takes the pivot's bank (about 60 fields on the 68030, 106–137 on the stock A1200). The mid-line switch (a), with the pair standing still, has not been tried.
- **The images.** `sprites-<season>.hhb` has one compressed stream per frame; at the season change the game loads the 7 banks, and unpacks only the frame the pair shows, when it changes (960 bytes, about 2300 times in a game). All the flowers unpacked at the season change, 40 KB in the Canvas, which on the stock A1200 is Chip RAM, did not fit with the AROS ROM (correction of 16 December 2026: it is not `OpenScreen` freeing a block twice; with the AROS ROM in Copperline every `AllocMem` that finds no room ends with the warning "Memory freed twice", even one of 3 MB with memory almost all free, and the list of free blocks was consistent just before); a whole flower at a time made the calm skip 400 fields on the 68030.
- **The bloom colours** rewrote the whole copper list at every step, and the longer list doubled the skipped fields of the bloom on the 68030: now, if only the colours of the bloom and of the game's bank change, only their words are written in the list that is not shown.
- **The new assets** of the `feat/amiga-qualita` branch are merged: the banks are chosen on the full-colour cells of `cells/blossoms-<season>.png`, as they are in the file, with the mask, the halftones and the outline of the field's flowers.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs, 0 differences in the copper; before is `cefbaf9`, with the merged bank for every pair:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| calm, skipped | 6 → 17 | 6 → 19 | 4825 → 4976 | 4934 → 5085 |
| calm, pair late | 0 → 0 | 0 → 0 | 1161 → 1465 | 1697 → 1782 |
| calm, average and worst work | 6.2 and 20.2 → 7.9 and 26.2 ms | 6.4 and 20.6 → 8.0 and 26.3 ms | 33.6 and 107.6 → 39.7 and 112.5 ms | 35.0 and 129.1 → 41.2 and 132.0 ms |
| bloom, skipped | 199 → 189 | 212 → 210 | 1525 → 1551 | 1537 → 1561 |
| season change, skipped; painting | 491 → 766; 2.57 s | 608 → 802; 2.58 s | 1893 → 1960; 6.25 s | 1918 → 1989; 6.25 s |
| Free Chip RAM with the screen | 1 364 048 → 1 361 648 | 1 361 024 → 1 358 624 | 273 224 → 244 248 | 82 960 → 53 976 |

In the calm the pair costs about 1.5 ms more per field on the 68030: the frame unpacked when it changes and the `BPLCON4` words. On the stock A1200 Chip RAM drops by 29 KB: the 70 KB of the four `sprites-*.hhb` are in the executable, which there is in Chip RAM, minus the converted frames that are no longer needed.

**Status, 16 December 2026: the mid-line bank, branch `feat/amiga-celle48`.** Trial approved by the user, in four steps.

- **Step 1, the mid-line switch.** A `MOVE BPLCON4` after a mid-line wait switches the `OSPRM` bank for the rest of the line even with attached 64-pixel-wide sprites, with both ROMs. The point: the `MOVE` writes 4 colour clocks after the wait, and the new bank shows from hires pixel `4 × at − 248` (`copper::SWITCH_ORIGIN`). The first measure, on three switches only, gave `4 × at − 256`: 8 pixels too many, later seen in the captures as a piece of the right flower with the bank of the left one. The right measure comes from Copperline's VCD capture of the registers (`--waveform`), compared with the screen of the same field.
- **Step 2, the 48-pixel-wide cells** (`f35e390`): between two neighbouring flowers at least 9 empty pixels remain (section 2).
- **Step 3, the banks line by line.** The exporter saves, for every line of every frame, the first and the last pixel drawn (`sprites-*.hhb` version 2, 77 407 bytes in all, before 70 025). The game makes one plan per field (`sprites::plan`): the left bank at the start of every line, and on lines with two different flowers the switch on a point of the 8-pixel grid in the gap between them, at least one pixel from both. Switches that do not fit in the fixed places of the list (the start of each band, and three places inside the reload) go into blocks in a separate Chip RAM area, in a 64 KB page; each place jumps with `COP2LC`/`COPJMP2` to its block or to the return, and the game changes only the low half of the jump. The blocks are written before the vertical blank in the area the copper does not read; after it the words of the fixed places and the jumps remain. Three errors found in the captures and fixed: the return of the block before beam line 256 skipped the wait for line 255, and the copper reloaded bands 14 and 15 at once (`Program::resume`); the point 8 pixels further right (step 1); and with late chains the sprites stay the old ones for one field, while the new banks arrived at once: now they wait for the beam to pass the pair (`World::release_banks`).
- **Step 4, removing the merged bank: not done.** Lines without a point remain: open flowers or flowers turned by 30° and 60° that touch or leave less than one free colour clock, halfway through a rotation. Over all poses (6 frames, 360°, 32 half pixels, the 30 pairs of different kinds, 4 seasons, 2 parities: 16 588 800 poses) 74 384 have at least one line without a point, at most 6 lines; never with frames 1–3 (bud, one third, two thirds), most often between 40° and 70° and between 110° and 140°. Side by side and still (frames 0–3) there is always a point; the frame turned by 60° placed at 0° does not, in autumn for kinds 2 and 5 at 2 half pixels out of 32. When a line has no point the pair takes the merged bank, if it is ready.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs, 0 differences in the copper; "before" is `9ce28dc`:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| fields with the merged bank | 4295 → 43 | 4239 → 44 | 2380 → 16 | 2322 → 22 |
| merged bank not ready | 61 → 2 | 59 → 1 | 106 → 1 | 137 → 0 |
| calm, skipped (pair late) | 17 (0) → 21 (19) | 19 (0) → 26 (22) | 4976 (1465) → 4886 (1461) | 5085 (1782) → 4984 (1751) |
| calm, average and worst work | 7.9 and 26.2 → 7.1 and 25.1 ms | 8.0 and 26.3 → 7.2 and 25.2 ms | 39.7 and 112.5 → 41.5 and 175.4 ms | 41.2 and 132.0 → 43.2 and 180.9 ms |
| bloom, skipped | 189 → 116 | 210 → 148 | 1551 → 1542 | 1561 → 1558 |
| petals, skipped | 84 → 40 | 101 → 47 | 959 → 1018 | 969 → 950 |
| season change, skipped | 766 → 809 | 802 → 846 | 1960 → 2035 | 1989 → 2068 |
| Free Chip RAM with the screen | 1 361 648 → 1 339 656 | 1 358 624 → 1 336 632 | 244 248 → 211 496 | 53 976 → 21 120 |

The copper: the list grows from 961 to 1087 instructions (2178 words); each place executes 6 more for the jump and the return, and the switches in the blocks average 5.9 per field with the pair on the 68030, at most 36. No switch arrives late by the count of copper time. On the 68030 the calm has 19–22 fields with the pair late, before 0: after a skipped field the plan is redone before the chains; the wrong bank does not show, because the banks wait for the chains. On the stock A1200 Chip RAM drops by another 27 KB, the larger executable (assets and code) and the jumps, 3.3 KB; the worst work of the calm rises by 50–63 ms.

**Status, 16 December 2026: the stock A1200**, same branch. Optimisations for the 68EC020 at 14 MHz with only 2 MB of Chip RAM, measured before choosing, starting from the largest cost; the 48-pixel cells and the merged bank stay as they are. The steps, each with its measures in the commit:

- debug timings above 6.06 s were clipped there (`micros` saturated): the season changes of the stock A1200 lasted up to 15 s;
- the assets from disk ("From disk", section 5), with the sheet of frames already planar at the season change and the World no longer built on the stack;
- the sprite lines copied four words at a time, and written to Chip RAM a long at a time;
- unpacking in assembler, in a sliding buffer;
- no copies every field of the sprite list, the cell stacks and the bank plan;
- our own `memcpy` and `memset` in `call.s`, a long at a time, instead of the weak ones of compiler_builtins: on m68k a `u32` is aligned to 2, and those almost always copied by bytes or by misaligned words. On their own they were about a fifth of the calm on the 68020;
- the cell stacks compared with a long code per layer: the layers are all bytes, and the backend read and compared them a byte at a time, with a call per cell.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs; "before" is `b64f42a` with the corrected measures, "after" is `d32ccbb`. The work also counts the waits, the WaitTOF before drawing and the blitter at the end:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| calm, skipped (pair late) | 10 (10) → 0 (0) | 19 (19) → 0 (0) | 4817 (1494) → 3985 (1124) | 4901 (1844) → 4201 (1722) |
| calm, average and worst work | 7.1 and 25.1 → 4.2 and 18.4 ms | 7.2 and 25.3 → 4.3 and 18.6 ms | 41.1 and 181.2 → 21.4 and 99.1 ms | 43.1 and 181.1 → 22.6 and 103.8 ms |
| bloom, average work | 10.2 → 7.6 ms | 10.3 → 7.7 ms | 49.5 → 38.6 ms | 50.8 → 39.7 ms |
| petals, average work | 11.0 → 7.5 ms | 11.2 → 7.6 ms | 78.6 → 52.2 ms | 79.0 → 53.9 ms |
| season change, worst | 3.5 → 1.8 s | 3.5 → 1.8 s | 15.4 → 5.5 s | 15.6 → 5.6 s |
| painting, unpacking and c2p | 2.36 → 0.91 s | 2.37 → 0.92 s | 10.9 → 2.2 s | 11.1 → 2.3 s |
| Free Chip RAM with the screen | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 212 216 → 628 248 | 21 848 → 437 880 |

The calm of the stock A1200 stays above the 20 ms of a field, and still skips about four fields in ten (before, five): the game draws one field in two, and the round that draws, on the CPU, costs more than a field. In the profile of the calm, after these steps, drawing (sprites of the field, cell stacks, comparison with what is there) and preparing the pair (bank plan, chains) are the largest costs, then the core and the ROM. Between two builds with the same code and the data moved, the average calm changed by 1 ms: smaller differences between two steps are not reliable.

**Status, 17 December 2026: the stock A1200, second round**, same branch, from a new profile of the calm (Kickstart 3.1, frames 2850–3149: drawing a quarter of the CPU, preparing the pair a sixth, `memcpy` an eleventh). The steps, each with its measures in the commit:

- the cell stacks straight from the game (`look::field_cells`, `field::stack_cell`), without the sprite list with screen coordinates from which the cell of each sprite was found again: two thirds of the drawing on the 68020. The list keeps only the ema previews; a test plays 20 000 ticks and compares the two ways at every tick;
- the stacks cleared and compared in place: copied by value they went through `memcpy`, more than a millisecond per draw;
- the 15 banks of the pairs of two kinds chosen at the season change, instead of at every new pair in the round that draws; the pair reads the frames where they were unpacked, without copying them;
- if the round ends after the vertical blank, the chains for the awaited field are built while waiting: they used to be redone after the vertical blank, before the chains, and nearly all those fields arrived late;
- the task at priority 21 during play (ADR 0024).

Tried and dropped: a cache of the field's sprites per scene with a key of events and phases (outside the game 56 % of ticks, it redid 7594 draws out of 7994), and a cache of the bank plan shifted by lines (the pair changes column or half pixel almost every field, and the switch points lie on an 8-pixel grid: 100 hits out of 6250). The noise from the code layout, measured by moving `_start` by 8, 20 and 50 `NOP`s: about 0.1 ms on the average calm.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs; "before" is `cb34b0a`, "after" is `cbbe24c`:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| calm, skipped | 0 → 0 | 0 → 0 | 3985 → 2549 | 4201 → 2742 |
| calm, pair late | 0 → 0 | 0 → 0 | 1124 → 495 | 1722 → 616 |
| calm, average and worst work | 4.2 and 18.4 → 3.6 and 16.9 ms | 4.3 and 18.6 → 3.7 and 17.2 ms | 21.4 and 99.1 → 15.0 and 92.1 ms | 22.6 and 103.8 → 15.8 and 95.2 ms |
| bloom, average work | 7.6 → 6.8 ms | 7.7 → 6.9 ms | 38.6 → 33.0 ms | 39.7 → 33.2 ms |
| petals, average work | 7.5 → 6.8 ms | 7.6 → 6.9 ms | 52.2 → 43.5 ms | 53.9 → 44.8 ms |
| Free Chip RAM with the screen | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 628 248 → 625 512 | 437 880 → 435 144 |

The average calm of the stock A1200 is below 20 ms, but it still skips about one field in four: the round that draws costs about 21 ms (the ticks 6, drawing 7.5, the sprites of the next field 5, the colours and the wait for the blitter 2–3), the one that does not draw about 11. The late pair remains almost only in the fields after a skip in which the round ends too close to the vertical blank to redo the chains first. To stop skipping, the work of the round that draws has to be split between the two fields, or another three or four milliseconds have to come off it.

**Status, 17 December 2026: the stock A1200, third round**, same branch, from a new profile of the calm on `c4e1322` (Kickstart 3.1, frames 2850–3149). In the heaviest fields, about 33 ms, the weight was preparing the pair (12–14 ms, more than half in the bank plan) and writing the banks into the copper (4–7 ms), more than drawing. The plan cost 4.1 ms per call on average, up to 11: about 140 µs per line for 28 lines. On the 68020 of the stock A1200 instructions and data are all in Chip RAM, and a long loop costs almost nothing but the reads. The steps, each with its measures in the commit:

- the plan looks at the two flowers as two "lanes", the image line going down by two per line, without iterators: 4.1 → 2.8 ms per call;
- the cell stacks are redone only if the game's cells change (`look::CellsKey`: the field, the cells of the burst, the arrival squares); `field::advance` says how many cells it carried and how many remain, and a buffer that already has the composed cells is not gone over again. In the reference game the cells change in 63 % of the draws of the calm: the gain is in the bloom, −3 ms;
- the plan looks line by line only where two flowers of different banks are on the same lines; elsewhere it jumps from one edge of a flower to the next, because between two edges only the first line with a flower and the last matter: 2.8 → 1.6 ms per call. A test compares the plan with the earlier one on 100 000 random pairs, also with empty lines inside the flowers.

Tried and dropped:

- a cache of the plans shifted by even lines and by grid columns: one hit in five, and copying the plans cost more than it saved;
- a plan that is not inline: slower;
- splitting the drawing between the two fields: in the field that does not draw, after the buffer swap, the back buffer took the cells already composed, which do not change there, and the next draw did only the new ones. The field without drawing rose by 1.8 ms, the one that draws fell by only 0.8, and the delays grew: on the stock A1200 blitter and CPU share the same Chip RAM, and moving the blits does not remove work.

The game's delay does not change: no step moves work from one field to the other.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs; "before" is `c4e1322`, "after" is `5fc9ea4`:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| calm, skipped | 0 → 0 | 0 → 0 | 2549 → 2064 | 2742 → 2199 |
| calm, pair late | 0 → 0 | 0 → 0 | 495 → 129 | 616 → 180 |
| calm, average and worst work | 3.6 and 16.9 → 3.3 and 16.6 ms | 3.7 and 17.2 → 3.5 and 16.8 ms | 15.0 and 92.1 → 13.5 and 88.1 ms | 15.8 and 95.2 → 14.0 and 88.9 ms |
| bloom, average work | 6.8 → 6.3 ms | 6.9 → 6.4 ms | 33.0 → 29.7 ms | 33.2 → 30.3 ms |
| petals, average work | 6.8 → 6.5 ms | 6.9 → 6.6 ms | 43.5 → 44.1 ms | 44.8 → 45.1 ms |
| Free Chip RAM with the screen | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 625 512 → 622 584 | 435 144 → 432 216 |

Measured separately, the rounds of the calm with the Kickstart, with the times of the parts: the field that does not draw above 19 ms drops from 16 to 7 % (median 4 ms, 90th percentile from 26 to 16 ms), the one that draws stays above 19 ms in 44 % of cases (median 16 ms, 90th percentile from 32 to 28 ms). The round that draws costs 18.6 ms on average: drawing 6.9, the sprites of the next field 5.2, the ticks 2.0, the chains after the vertical blank 1.8, the wait for the blitter 1.4, the colours 1.1. To stop skipping, another 4–5 ms must come off the round that draws, above all in drawing the cells that change and in the pair's banks (`Program::pair` and `write_pair`, about 2 ms per field). The core has not been touched.

**Status, 17 December 2026: the stock A1200, fourth round**, same branch, from a new profile of the calm on `e948ea2` (Kickstart 3.1, frames 2850–3149). The round that draws cost 17.6 ms on average: drawing 6.7, the sprites of the next field 5.4, the ticks 1.9, the chains after the vertical blank 1.4, the wait for the blitter 1.2, the colours 0.8. In the drawing the weight was the cell stacks, all redone when anything changed, the comparison of all 78 cells and the ema redrawn every round; outside the drawing `memcmp` from `compiler_builtins`, about 14 instructions per byte, and `amiga_call`, which at every system call clears and loads a block of fourteen registers. The steps, each with its measures in the commit:

- the beam and the EClock read without the register block: `VPOSR` and `VHPOSR` directly, the EClock with `hirahira_read_eclock` in `call.s`;
- the cell stacks are redone only where the cell's byte in the game changes, plus the cells of the pair's outlines (`field::Cells`, which takes the place of `look::CellsKey`). A test plays 20 000 random ticks and at every tick compares the stacks with the ones rebuilt from scratch;
- the drawing compares only the cells marked as changed, for each of the two buffers;
- the ema and the arrival squares are redone only if the score or the next two pairs change;
- `memcmp` and `bcmp` in assembler, a long at a time. Not with `CMPM`: with that instruction Copperline stopped emulated time halfway through the game, and the 68030 did not finish;
- the system calls of every field (`WaitTOF`, `QBlit`, `Wait`, `Forbid`, `GetMsg`, `ReadJoyPort` and the others that use at most d0, d1, a0 and a1) go through `hirahira_call4`, which saves only a6;
- the game is built with `opt-level` 3 instead of 2 (`GAME_OPT_LEVEL` in the `Makefile`; the probe stays at 2). The executable grows from 167 to 201 KB, free Chip RAM drops by 33 KB; on the stock A1200 the calm skips a quarter fewer fields. The Cargo target is now one per `opt-level`: llc takes the most recent bitcode, and going back to an `opt-level` already built it silently took the other one's;
- if another vertical blank passes while the chains are prepared before the vertical blank, they are prepared once more: before, they were redone after the vertical blank, and the pair arrived late. In the petals the late pair is halved.

Tried and dropped:

- reading the game cell by cell at every draw, instead of comparing the bytes: slower, 6.7 → 8.2 ms in the drawing;
- `opt-level` `s`: the executable weighs 147 KB, but the calm skips 1799 fields instead of 1234;
- functions and loops aligned to 4 bytes (llc's `--align-all-functions=2 --align-loops=4`): no difference beyond the noise.

**The noise from the code layout is larger than stated in the second round.** Moving `_start` by 8, 20 or 50 `NOP`s moves the code by a multiple of 4 bytes, and changes little. With a shift of 2 bytes modulo 4 the calm of the stock A1200 changes by about 25 skipped fields out of 1000–1400 and by about 10 late pairs. The game at `opt-level` 3 was measured with five layouts: 943–971 skipped with the Kickstart and 1138–1161 with AROS, against 1234–1282 and 1404–1446 at `opt-level` 2 with four layouts. Differences between two steps smaller than these are not reliable.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs; "before" is `e948ea2`, "after" is `5f6b4df`:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| calm, skipped | 0 → 0 | 0 → 0 | 2064 → 940 | 2199 → 1160 |
| calm, pair late | 0 → 0 | 0 → 0 | 129 → 24 | 180 → 46 |
| calm, average and worst work | 3.3 and 16.6 → 2.7 and 13.9 ms | 3.5 and 16.8 → 2.8 and 13.9 ms | 13.5 and 88.1 → 10.0 and 71.7 ms | 14.0 and 88.9 → 10.4 and 72.6 ms |
| bloom, average work | 6.3 → 5.8 ms | 6.4 → 5.8 ms | 29.7 → 25.9 ms | 30.3 → 26.4 ms |
| petals, average work | 6.5 → 5.8 ms | 6.6 → 5.9 ms | 44.1 → 36.8 ms | 45.1 → 38.8 ms |
| season change, skipped and pair late | 620 and 0 → 366 and 0 | 661 and 0 → 501 and 0 | 1665 and 157 → 1530 and 11 | 1701 and 221 → 1610 and 291 |
| Free Chip RAM with the screen | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 622 584 → 591 776 | 432 216 → 401 408 |

Measured separately, the rounds of the calm with the Kickstart, with the times of the parts (the measures start from the first step, which changes how the EClock is read): the round that draws drops from 17.6 to 12.9 ms on average, the median from 16 to 12 ms, the 90th percentile from 27 to 20 ms; above 19 ms from 41.5 to 18.4 % of cases. The parts, before and after: drawing 6.7 → 3.4 ms, the sprites of the next field 5.4 → 5.0, the chains after the vertical blank 1.4 → 1.4, the ticks 1.9 → 1.3, the wait for the blitter 1.2 → 1.0, the colours 0.8 → 0.6. The round that does not draw drops from 8.3 to 7.5 ms. The average is below the 15 ms of the goal, the 90th percentile is not: to bring it below 19 ms another 1–2 ms must come off the heaviest rounds, where many cells change together, a pair lands, and the core does its longest ticks (`Game::step` up to 23 ms). The core has not been touched.

With AROS, on the stock A1200, during the season change the pair arrives late in about 290 fields out of 1160 (before 221; with `opt-level` 3 without the last step, 316). It does not come from the game's work. In 319 of the 1158 fields of the change the wait for the vertical blank ends in a field of the same parity as the one before: the long-short sequence of the interlace skips a step, and the ready chains are for the wrong parity. With the Kickstart it happens 3 times, with AROS on the 68030 once. Only 123 of those 319 come after a `LoadRGB32` of the game: the cause in AROS has not been found. The delay is one field, only during the fade between two seasons.

The game's delay does not change: no step moves work from one field to the other.

**Status, 18 December 2026: the sway frames, only the assets.** On the desktop the falling pair sways like a leaf, ±0.11 rad at 0.8 Hz with the satellite out of phase, and leans towards where it moves, up to 0.35 rad: about ±26° in all. On the Amiga it does not yet. The masters and the `.hhb` now have, after the six frames of each flower, twelve sway frames: the open flower turned by ±3°, ±6°, ±10°, ±15°, ±20° and ±25°, like the frames turned by 30° and 60° (`SWAY` in the `amiga` example of `hirahira_render`, the `sway` line of `masters.txt` at version 2). The game code that shows them comes later.

- **The angles, measured.** A pixel on the rim moves by a pixel every 3°. Over all the angles from 1° to 26° in steps of one degree, two frames a degree apart differ on average by 16 pixels of the silhouette out of about 860, three degrees apart by 45: no neighbour is the same cell, not even at 1°. The steps are 3° where the pair only sways and grow to 5° where it also leans; in the chosen set two neighbouring frames differ on average by 44–73 pixels of the silhouette (from 11 to 181), and by 194–273 pixels of visible colour (ΔE in Oklab above 0.05), like 25° and the existing 30°.
- **The bud has none.** It is shown for less than a second while it opens, and turning it by 3° or 6° changes 11 or 21 pixels of its silhouette on average, against 161 for the step from the bud to the flower open by a third.
- **The cell.** No frame leaves the 40-pixel cell. The lotus of summer, wide, loses the tip of a side petal at the edge from 15° on, as it already does at 30° and 60°. Side by side and still, with each flower at its own sway angle, 180 of 1 297 920 poses have a line without a point for the mid-line bank switch (with the open flowers none): there the pair would take the merged bank, as it already does while it turns.
- **Nothing else changes.** The sway frames have the outline colour and the bank of the six frames, chosen without them: the `.hhs` sheets, the paintings, the six frames and the banks come out the same byte for byte. The `.hhb` at version 3 is version 2 up to the sway frames, which come at the end, and `make game` puts into `HiraHira.dat` only the part before them (`Banks::sheet_bytes`): `HiraHira.dat` and the executable change only in the version, and the reference game still gives `8007f19c`.
- **What they cost.** The `.hhb` grow from 77 407 to 265 719 bytes for the four seasons (about 47 KB per season, LZ 1.6 : 1). In `HiraHira.dat` they would make the largest season block grow by 46 761 bytes (Chip RAM on the stock A1200), the first season would take about 2.2 s more from the floppy at 22 KB/s, and `HiraHira.dat`, 826 360 bytes, would no longer fit on the ADF with the executable. An unpacked frame takes 1 364 bytes in the Canvas: all 72 sway frames of the season unpacked at the season change would be 98 208 bytes more, the 24 of the pair's two flowers unpacked when it is born 32 736, or 65 472 to prepare the next pair while the current one falls; in both cases the packed frames, or the pair's 24, have to be in memory as well.

**Status, 19 December 2026: the stock A1200, fifth round**, branch `feat/amiga-a1200-5`, from a new profile of the calm on `7269eac` (Kickstart 3.1, frames 2850–3149). The first part is in main with PR #45; the change of the chains written ahead came after it. In the profile `prepare_pair` took 19 % of the processor, the ROM 13 %, `place_banks` with `plan_line` 13 %, the drawing 9 %, `Game::step` 8 % and `memcpy` 5.5 %. A count of the callers of `memcpy` found about 900 bytes copied per field, a third of them in every tick: the core's events (132 bytes) and the phase before and after the step (78 bytes each, with the mask of the cells). Of the ROM's 13 %, more than half is inside `WaitTOF`, before the task sleeps and after it wakes; most of the rest is `ReadEClock`, about 55 µs a call and about ten calls a field, most of them for the measures. The steps, each with its measures in the commit:

- `make game-demo` waits 900 emulated seconds on the stock A1200 (`DEMO_SECONDS`): the reference game ends between 420 and 500 s with the Kickstart and between 500 and 600 s with AROS;
- the events of a tick are read where the core keeps them, and a new gust is told by its event (`Cleared` or `SeasonOver`) instead of comparing the phase before and after;
- the drawing borrows the field images and the squares, 240 bytes copied at every draw, and the commit sets the petals aside in place instead of copying all the writes;
- **in the core**: `CellMask` keeps a bit per cell in three words, 12 bytes instead of 78; `Position::all` walks rows and columns instead of dividing each index, which on the 68020 was a call to the runtime; `find_clears` lends one stack to all the groups. The games do not change, step for step: fingerprint `8007f19c`, the core tests, 100 % coverage and the mutants as before;
- when the vertical blank opens a field of the parity the chains are not ready for, they are redone only if the usual time of preparing them fits before the dummy row; otherwise the chains of the other parity are shown, and the pair with its banks moves by one line of the interlaced frame for that field, instead of staying a field behind ("crossed" in the report). On the 68030 they are still redone;
- in the season change the whole chains of a variant the channel does not show are copied before the vertical blank, and after it only the pointer changes (`Write::Point`); the petals take the two variants in turn. Elsewhere copying ahead cost more than it saved, because it runs while the blitter draws.

Tried and dropped:

- copying the rows of the chains in blocks of a fixed size, to avoid a call to `memcpy` for each block: no difference. Building a chain costs the Chip RAM accesses, not the calls;
- copying the whole chains ahead in every moment: in the calm 752 → 817 skipped fields.

The measures, reference game, fingerprint `8007f19c` on both machines with both ROMs; "before" is `7269eac`, "after" is `1c1bb66`:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| calm, skipped | 0 → 0 | 0 → 0 | 994 → 749 | 1172 → 976 |
| calm, pair late | 0 → 0 | 0 → 0 | 31 → 0 | 42 → 0 |
| calm, average and worst work | 2.7 and 13.9 → 2.6 and 13.6 ms | 2.8 and 14.0 → 2.7 and 13.8 ms | 10.0 and 71.6 → 9.5 and 71.8 ms | 10.4 and 73.0 → 9.9 and 72.2 ms |
| bloom, average work | 5.8 → 5.6 ms | 5.8 → 5.7 ms | 26.0 → 22.9 ms | 26.3 → 23.4 ms |
| petals, average work | 5.8 → 5.7 ms | 5.9 → 5.8 ms | 37.8 → 30.4 ms | 38.9 → 31.2 ms |
| season change, skipped and pair late | 368 and 0 → 368 and 0 | 507 and 0 → 507 and 0 | 1537 and 8 → 1536 and 0 | 1613 and 286 → 1536 and 31 |
| Free Chip RAM with the screen | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 564 344 → 563 176 | 373 976 → 372 808 |

Measured separately, the rounds of the calm with the Kickstart: the round that draws drops from 13.0 to 12.4 ms on average, the 90th percentile from 21 to 20 ms, above 19 ms from 18.7 to 14.9 % of cases. The parts, before and after: the ticks 1.33 → 1.02 ms, drawing 3.48 → 3.15, the chains after the vertical blank 1.37 → 1.33, the sprites of the next field 5.05 → 5.17, the colours 0.64 → 0.62, the wait for the blitter 1.02 → 0.99. The round that does not draw drops from 7.4 to 7.0 ms.

**The 90th percentile is still 20 ms.** The rounds that draw above 19 ms are not spread out: two thirds of them fall in the first three rounds after a pair is born, when the new pair enters the field. There the sprites of the next field cost 11.7 ms instead of 5.2: the pair's chains are rewritten whole at every field while the top of the field cuts them, the plan of the banks changes with them, and the blitter, which in those rounds redraws about five cells, takes the Chip RAM from the processor. To get below 19 ms the pair should enter without rewriting its chains, for example with the control words written inside the chain above the first row shown, and the pointer moved to them. The swaying frames that are coming (a new image every few fields) make the same point: on the stock A1200 a new image of the pair costs a whole chain, about 2 ms.

With AROS in the season change the task wakes up as late as 40 lines after the vertical blank, against about 10 with the Kickstart (measured on the beam after `WaitTOF`): the remaining 31 late pairs are among those. The interlace that repeats a parity does not come from a write to `VPOSW` (watched in Copperline: one write in the whole game, at frame 25 493), and its cause in AROS is still not known.

**Status, 19 December 2026: the second disk and the swaying pair**, branch `feat/amiga-extra-disk`, on `07ee5e4`.

**Two disks.** Disk 1, `hirahira.adf`, is as before: it boots, holds the executable and `HiraHira.dat`, and plays alone. Disk 2, `hirahira-extra.adf`, is optional: an FFS volume called `HiraHiraExtra` with a single file, `HiraHira.ext`, which `make adf` writes from `assets/build/amiga/extras.hhx`. The sway frames, which did not fit on disk 1, are no longer in the `.hhb`: the four `sprites-<season>.hhb` are back at version 2, byte for byte those of before the sway frames, and `make game` copies them into `HiraHira.dat` whole, without cutting them. `HiraHira.dat` is the same as in main, byte for byte.

| Disk | Files | Free |
| --- | --- | --- |
| 1, `HiraHira` | `HiraHira` 228 456 B, `HiraHira.dat` 638 048 B, `S/Startup-Sequence` | 17 408 B (34 blocks; in main 39 424 B, 77 blocks, with the 207 292 B executable) |
| 2, `HiraHiraExtra` | `HiraHira.ext` 188 408 B | 707 584 B (1 382 blocks) |

The executable grows by 21 164 B: the reading of the extras, the sway, the images of the pair in Chip RAM and the measures of the calm in the debug report (the median and the 90th percentile).

**The extras file** (`crates/hirahira_assets/src/amiga/extras.rs`, format in `assets/build/amiga/README.md`) is a container: `HHEX`, a version, and a table of contents with an entry per section, season, kind, base, offset and length. The kinds say what a section holds: 1 is the sway frames, and a reader skips the kinds it does not know, so later sections, such as the frames of the resting flowers or the stems, do not break the games already on disks; the version changes only if the header or the entries change shape. The base is the FNV-1a fingerprint of the file of disk 1 the section was made for, the season's `.hhb` for the sway frames: the game compares it with the fingerprint of its own `.hhb`, computed at compile time from the same files, and does not use frames made for other banks. Everything is written by `hirahira-assets amiga`, with the rest of `assets/build/amiga`, and `make assets-check` compares it byte by byte like the other files.

**Finding disk 2** (`amiga/hirahira-amiga/src/extras.rs`). Once the first season of disk 1 has arrived, the game opens `PROGDIR:HiraHira.ext`, the case of the game copied to a hard disk, and then `HiraHiraExtra:HiraHira.ext`, the disk in any drive. While it looks, `pr_WindowPtr` of its process is −1: without the disk AmigaDOS does not ask for it, `Open` fails, and the game plays as with disk 1 alone; then it is put back. It reads the head and the table with `Read`, a few hundred bytes, and keeps the sections it knows whose base matches. Then it reads one season of the extras at a time, as for disk 1 (`loader.rs`, whose packets are now a `Reader` shared by both): at the season change it asks for the section of the new season, with `ACTION_SEEK` and `ACTION_READ` on the file's handler, one step per field, and until it has arrived the season has no sway; the game never waits for it. While a packet of the extras is in flight the requesters stay off, so if disk 2 leaves its drive the read fails without asking for it, and from there the seasons have no sway. Disk 1 stays in its drive, because the game reads it during play: there is no disk swapping, and on an A1200 with the internal drive only, disk 2 can be used only by copying `HiraHira`, `HiraHira.dat` and `HiraHira.ext` into the same drawer of a hard disk (README).

**The lever: the pair without chains.** Before the sway, the pair stopped rewriting its sprite chains (`sprites.rs`, `Write::Direct`; `display.rs`; `copper.rs`, `Program::place`). Its frames are unpacked at the season change into Chip RAM as the DMA reads them: for each frame four bodies, the rows of the even and of the odd field for the even and for the odd sprite of the attached two, each row eight words, with the end, two control words at zero, after the last row (`fill_image`): 1 344 bytes per frame, 48 384 for the 36 of the season, instead of the 46 KB of strips that were in the canvas. For each field the copper points the channel at the first row of the piece in the body of its parity, and writes the piece's control words itself, without the dummy row, which only a chain needs: a newborn pair cut by the top of the field (the pointer starts lower in the body), a new frame, a sway frame or a move cost at most four words in each of the two lists, only those that change, written right after the vertical blank like the pointers before. The chain stays where the piece is cut below, which the pair never is, for the merged bank, whose image is made in the moment, and for the petals. In the reference game on the 68030 28 326 pieces of the pair were shown this way (the debug report counts them; those that still went through a chain were not counted).

**The sway and the lean** (`sway.rs`, `look.rs`). As on the desktop (`presenter.rs`): each flower of the pair swings by `FALL_SWING`, 0.11 rad, 6.3°, at 0.8 Hz, the satellite `SATELLITE_PHASE`, 1.9 rad, behind; the pair leans towards where it moves by `LEAN`, 0.04 rad per cell per second of the spring that follows the shift, up to `MAX_LEAN`, 0.35 rad. Here in tenths of a degree with the fixed-point sine of `motion.rs`, the clock in fifths of a tick, and with the sign the other way round, because the frames turn clockwise for a positive angle and the desktop's rotation anticlockwise. Only the open flower sways: the birth and the frames turned by 30° and 60° stay as they are. The angle is shown with the nearest frame among those ready, the open flower at 0° included: the steps of 3° near the centre and of 5° further out are the quantisation, and the image changes only when the nearest frame changes, which with the direct images costs nothing but the pointer.

**The merged bank.** In the fields in which a line has no point for the mid-line bank switch the pair takes the merged bank, as before, with the open flower at 0°: a new sway angle does not make the merged image again while it lasts. Making that image is the heaviest work of the pair, and `Canvas::flower_image` stays inlined into `prepare_pair`: as a function of its own it took 2 ms more on the 68030 (the pair's worst field 11.0 → 13.2 ms, measured with a probe outside the branch), and the petals skipped one or two fields in the reference game, against none in main.

**What is unpacked.** The 84 sway frames of a season are 113 KB unpacked; the game keeps those of four kinds of flower, the two of the falling pair and the two of the next one, which the ema already shows (`sway::Slots`), 48 frames in 64 512 bytes of Chip RAM, allocated only if disk 2 is found. They are unpacked one per field at most, at the end of a round that did not draw and only if the usual cost of a frame (an average, measured with the EClock) still fits in four fifths of the field: the pair first and the next one after, the small angles first for both flowers, then the larger ones of the lean; a place whose frames are still on screen is not overwritten. A pair born from the preview usually finds its frames ready; until a frame has arrived, the nearest one ready is shown, at worst the open flower at 0°.

**Chip RAM.** On the stock A1200 everything is in Chip RAM, the executable too, and the extras block of a season (the largest, 48 366 bytes) is there as well. With the screen open:

| Free Chip RAM with the screen | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| main, 07ee5e4 | 1 339 656 | 1 336 632 | 563 176 | 372 808 |
| without disk 2 | 1 291 272 | 1 288 248 | 536 016 | 345 648 |
| with disk 2 | 1 226 760 | 1 223 736 | 422 968 | 232 600 |

Without disk 2 the images of the pair, 48 384 bytes, are in Chip RAM instead of the canvas, and on the stock A1200 the executable, 21 KB larger, is there too; the strips they replace, in the canvas, were in Fast RAM on the 68030 and in Chip RAM on the stock A1200. With disk 2 come the block of a season of extras, 48 366 bytes, and the 48 sway frames, 64 512. With AROS on the stock A1200 232 KB remain.

**The reference game**, `8007f19c`, on the four machines with and without disk 2:

| | 68030 Kickstart | 68030 AROS | Stock A1200 Kickstart | Stock A1200 AROS |
| --- | --- | --- | --- | --- |
| without disk 2 (`EXTRAS=0`) | `8007f19c` | `8007f19c` | `8007f19c` | `8007f19c` |
| with disk 2 (`HiraHira.ext` in `PROGDIR:`) | `8007f19c` | `8007f19c` | `8007f19c` | `8007f19c` |

With disk 2 the frames arrive in every season and the game shows them: on the 68030 about 2 930 frames unpacked and 1 800 flowers shown swaying in the reference game, on the stock A1200 about 1 880 and 1 465.

**The stock A1200 in the calm**, before (main, 07ee5e4) and after, without and with disk 2:

| Calm | Kickstart: main | without | with | AROS: main | without | with |
| --- | --- | --- | --- | --- | --- | --- |
| skipped fields | 749 | 433 | 621 | 976 | 720 | 841 |
| pair late | 0 | 0 | 0 | 0 | 2 | 1 |
| round that draws: median, 90th percentile | 12, 19 ms | 12, 18 ms | 12, 18 ms | 12, 20 ms | 12, 19 ms | 12, 20 ms |
| round that draws above 19 ms | 13.7 % | 5.4 % | 7.8 % | 17.9 % | 10.9 % | 13.7 % |
| round that does not draw: median, 90th percentile | 4, 12 ms | 5, 11 ms | 10, 13 ms | 3, 13 ms | 5, 11 ms | 11, 13 ms |
| season change: skipped, pair late | 1 536, 0 | 1 530, 0 | 1 535, 0 | 1 536, 31 | 1 530, 2 | 1 542, 2 |

The skipped fields of main are those of the fifth round (749 and 976); the rounds are measured with a histogram of 1 ms steps added to main for the comparison (in that run 799 and 1 004 skipped, and with AROS 2 pairs late, as many as without disk 2: they come and go between runs). Without disk 2 the pair that enters the field no longer rewrites its chains: the calm loses about 250–320 skipped fields, the round that draws goes over 19 ms less than half as often with the Kickstart, and with AROS the late pairs of the season change drop from 31 to 2. With disk 2 the rounds that do not draw unpack the frames and take about 10 ms instead of 5, and the skipped fields go back up by about 120–190, still fewer than in main. The first version unpacked a frame in every round that did not draw, without looking at the time left: 1 137 skipped fields with the Kickstart and 1 456 with AROS. On the 68030, with and without disk 2 and with both ROMs, the calm, the bloom and the petals have no skipped fields and no late pair, as in main, and the round that draws keeps its 90th percentile of 6 ms; in the season change the skipped fields are 344–346 against 368 with the Kickstart and 471–477 against 507 with AROS.

**From the floppies.** In Copperline on the 68030 with AROS, booting from `hirahira.adf` in DF0: with `hirahira-extra.adf` in DF1: (`--floppy-drives 2`): the game finds `HiraHiraExtra:HiraHira.ext`, reads the sections of the four seasons in every round of the reference game and gives `8007f19c`, at turbo speed and at the speed of a real drive (`--floppy-speed 100`): the section of each of the 21 seasons of the reference game arrived soon after its painting, except at real speed the last one, where the game ends first (at the 22 KB/s measured for disk 1 a section takes about 2.2 s). With disk 1 alone the game finds no extras and does not stop on a requester: it plays to the end and gives `8007f19c`. With disk 2 taken out of DF1: after 60 s, while the game plays, the sections of the first two seasons had arrived and no other arrives, so the following seasons have no sway; the game does not stop on a requester or wait, and ends with `8007f19c`.

**The captures** (outside the repository). Copperline's captures of the 68030 with AROS, in normal play in winter and in the reference game: the narcissus of the falling pair turns from frame to frame by a few degrees either way, with the camellia out of phase, and the images are whole, without torn rows or wrong colours. Without disk 2 the static content of the screen (cells, ema, painting, score) is the same as in main; the captures at the same emulated second are not identical pixel for pixel, because the game starts about 0.4 s later and the pair and the bloom are at another moment. That the pair without disk 2 looks the same as in main, frame by frame, is not shown by a capture: the unit tests check that an image read directly holds the same rows as the chain built from it (`fill_image`, `image_word`, `Chain::put_image`).

**Not done.** The angle of the sway is chosen at every field on both machines, like the move: a new frame costs only the copper words. What the stock A1200 cannot always afford is unpacking the frames, and that is what is rationed, by the time left in the round (above): unpacking one in every round that did not draw, as in the first version, gave 1 137 skipped fields in the calm with the Kickstart and 1 456 with AROS. The second disk is checked only in Copperline: on a real machine `pr_WindowPtr`, a disk taken out of DF1: and the speed of a real drive are still to be tried.

**Future design: the resting flowers and the stems on disk 2.** Not implemented: the plan for the next iterations, on the same disk and in the same container.

**The stems.** On the desktop (`presenter.rs`, `each_stem`, `stem_sprites`) two equal neighbouring blossoms that are still and visible are joined by a stem, to the right or upwards, which grows from the centre in `STEM_TICKS`, 21 ticks, 0.35 s, with an overshoot (`back_out`); none during the end-of-season gust, none for a flower that is still falling. On the Amiga the gaps are small: at least 9 empty pixels between two flowers side by side, 4 rows between two flowers one above the other, and the stem crosses the edge of both flowers. A field can have several dozen stems at once, so they cannot all be on sprites.

- **(a) In the field, with the blitter.** The stem is one more content of the cells, like the landing square: a cookie-cut blit of a small stem image, horizontal (about 24 × 6 pixels across the shared word of two cells) or vertical (about 6 × 12 across two rows), on all 6 planes, with C the screen. It grows in three or four stages, each a redraw of the two cells it touches: at 25 Hz the 21 ticks are about 9 frames, so a stage every two or three frames. The cost is that of the changed cells, about 1.2 ms of blitter per 48 × 40 cell, and it can be put off like the other changed cells (`CELLS_PER_FRAME`): a landing that makes four stems redraws eight cells per stage, spread over the following frames. Then the stem is in the field and costs nothing until a cell changes. Disk: the stem stages of each season, in the flower's outline and leaf colours, a few hundred bytes each, under 4 KB per season. Chip RAM: the planar stages with their masks, about 2 KB.
- **(b) Growth on sprites 1 and 7, then in the field.** The stems born in a landing, at most four and on two or three rows, grow on the two free odd channels, reused vertically, at 50 Hz without redrawing cells; at the end of the growth they are drawn into the field as in (a). Smoother, but the odd channels read the bank of 240 and the pair's banks, so the stems would need their colours in those banks, and the plan of the banks down the screen would have one more layer to fit with the pair's.
- **(c) Cells already joined.** Each flower in the sheet with its stem stubs, in all the combinations of neighbours: 16 per kind, more than 200 KB of planar cookies in Chip RAM. Not possible on the stock A1200.

The choice: **(a)**. It uses the machinery of the changed cells that is already there, costs blitter time only when a stem appears, which can wait a frame without being seen, and keeps the sprites and the banks as they are. The growth in three stages instead of the desktop's smooth one is the price, and it is not much at 25 Hz.

**Status, 23 December 2026: the stems, done** (issue #152), as in (a) but without the second disk: the drawing, three stages of 24 × 28 pixels in two greens, is in the executable (`stems.rs`), so the stems are there with disk 1 alone. Each cell draws only its own halves, between the painting and the flower, so they show behind the petals as on the desktop. Only the autumn's flowers have a green, and with the nearest colours the leaves were brown and gold in the other seasons: the stems take two of the eight colours 24–31, and the bloom keeps six. 9 KB of Chip RAM for the images, about 18 KB in all with the code. On the 68030 nothing is slower. On the stock A1200 with AROS the first version skipped 435 fields in the calm against 94: every draw of a growth looked at every cell. Now only the columns that changed are looked at, a stem starts 6 ticks after the landing, a frame redraws one cell for the stems and only if there is little else to draw, and none grows while petals fly. In the reference game, main → stems, skipped fields: calm 94 → 165 of about 10 700, bloom 233 → 263 of 2 100, petals 77 → 155 of 1 600; the season change is the same. Measured in Copperline only.

**The resting flowers.** On the desktop the flowers at rest are still, and every so often a shine of light crosses one picked at random (`presenter.rs`, `shine`). For the Amiga the frames of the shine of each kind, say 8 per kind, 48 per season, are drawn by the renderer as the sway frames are, reduced the same way and quantised to the season's fixed colours 3–23, because they go into the field and not on the sprites.

- **(a) In the field, one cell at a time.** A shine is one cell redrawn with the next frame of its flower every two or three frames: one cell, 1.2 ms of blitter, in a frame that has room, and if not the shine waits. The frames stay compressed in the block of the extras and only the next one is unpacked and converted to a cookie, in two Chip RAM slots of a cell each, about 3.4 KB, like the sway frames ahead of the pair. Disk: about 600 bytes per frame packed, 30 KB per season, 115 KB for four: with the sway frames disk 2 would still have about 590 KB free.
- **(b) With the palette.** The shine as colour cycling on reserved colours, like the bloom: no blits, but the fixed colours 3–23 are those of all the flowers of the kind, so every flower of the kind would shine together, and colours 24–31 belong to the bloom.
- **(c) All the cookies in Chip RAM.** 48 frames as cookies of a cell, about 82 KB per season in Chip RAM: on the stock A1200 with AROS and disk 2 that would leave less than the 200 KB that must remain.

The choice: **(a)**, with the frames unpacked one at a time like the sway frames; the stock A1200 can drop the shine in the seasons in which the calm is already late, since it is decoration.

**Status, 19 December 2026: the bare machine**, branch `feat/amiga-bare`, on `59c1588`, from the experiment of the local branch `exp/amiga-bare-asm` (ADR 0030, proposed).

**What it is.** By default, in the calm moments of a season, the game takes the machine from the system inside `Forbid`: its own level 3 interrupt counts the vertical blanks, points `COP2LC` at the system list of the field and runs the blit queue; its own handler of the keyboard's serial port, through ciaa.resource, fills a ring of keys; the time comes from the beam. The levels 2 and 6 stay the system's. It gives the machine back at every season change and on every exit. `HiraHira SYSTEM` keeps the system, as before (`bare.rs`, `call.s`, `app.rs`: `steer_bare`, `take_bare`, `release_bare`).

**From the experiment to the default.**

- The experiment wrote `COP1LC` at every vertical blank. The system never writes it after booting: it is `copinit`, which sets the sprites, waits for line 12 and jumps to `COP2LC`, the register the system's server changes. After quitting, the CLI the game was started from showed scrambled lines and the pair's sprites, with both ROMs, because the copper still started from the game's list. Now the game writes `COP2LC`, and `COP1LC` is never touched.
- The experiment had its own level 2 interrupt. Now levels 2 and 6 stay the system's, and only the keyboard's interrupt is swapped with `AddICRVector` and `RemICRVector`, so the CIA timers and anything on the expansion port are served.
- The machine is taken only with no key held down, and IDCMP's repeats are left out: if the system saw a press and not the release, input.device would repeat the key for good.
- The machine is not taken while a read is in flight, from disk 1 or from disk 2 (`Loader::reading`). Handing it back at quiet moments during the reads instead (a temporary `HANDBACK`) was measured and dropped: below.
- A panic gives the machine back before the task goes to sleep (`hirahira_amiga_core::on_panic`).
- The two copies in 68020 assembly, the rows of a sprite piece into its chain and the chain into Chip RAM, do not pay on main's paths, where the pair reads its frames where they are: stock A1200 from the ADF at turbo speed without disk 2, 349 skipped fields in the calm with them and 330 without with the Kickstart, 854 and 848 with AROS. They are not kept.

**The disk.** Three options, measured on the stock A1200 from the floppies at the speed of a real drive (`--floppy-speed 100`) with disk 2 in DF1:

- **A, chosen: the system keeps the machine while a read is in flight.** The reference game ends with both ROMs; the reads that follow a painting last 12.7 s on average with the Kickstart and 14.9 s with AROS (16.6 and 18.2 at most), and meanwhile the game plays with the system: the bare machine has 18 % of the calm with the Kickstart and 10 % with AROS. Without disk 2 the reads last 10.4 and 11.0 s, and the bare machine has 32 % and 30 %.
- **B: everything read at the season change, with the screen dark.** Not built: the same reads would keep the screen dark for 10 to 18 s at every season.
- **C: the machine taken anyway and handed back at quiet moments while a read is in flight**, the rest of any field with more than 6 ms to spare and a field at least every 25 loops (a temporary `HANDBACK` argument, on the build before the `COP1LC` fix). With the Kickstart the calm skipped 714 fields, against 698 with A in the same build and 643 in main, and the reads after a painting slowed to 15.4 s on average and 27.4 at most. With AROS, after the ninth painting the screen went dark for the season change and the game never came back: the season was never read, as in the experiment before `d942464`. Dropped.

In the reference game a season lasts about a minute: the longer a season lasts, the larger the bare machine's share of the calm from a real drive. From a folder of the Mac mounted as a disk (Copperline's `--run`), which reads like a hard disk, it has 99 % of the calm; from the floppies at turbo speed 68–83 %.

**The measures.** The reference game booted from `hirahira.adf` (Startup-Sequence `HiraHira DEMO`), with and without `hirahira-extra.adf` in DF1:, at turbo speed and at the speed of a real drive; "main" is `59c1588`, "bare" is `eea16db` before its last touch, which changed only two debug messages. Fingerprint `8007f19c` in every run.

Stock A1200, Kickstart 3.1, from the floppies, main → bare:

| | turbo, disk 1 | turbo, disks 1 and 2 | real drive, disk 1 | real drive, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, skipped fields | 472 → 345 | 639 → 471 | 514 → 531 | 643 → 679 |
| calm, pair late | 0 → 0 | 1 → 0 | 0 → 2 | 0 → 0 |
| round that draws, 90th percentile | 18 → 18 ms | 18 → 18 ms | 18 → 18 ms | 18 → 19 ms |
| round that draws, above 19 ms | 5.7 → 5.0 % | 8.3 → 7.8 % | 6.3 → 7.1 % | 9.1 → 11.0 % |
| season change, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| free Chip RAM with the screen | 567 424 → 561 536 | 427 120 → 421 232 | 567 424 → 561 536 | 426 608 → 420 720 |
| calm played bare | 83 % | 78 % | 32 % | 18 % |
| reads after a painting, average and most | 3.6 and 5.8 s | 4.2 and 6.5 s | 10.4 and 13.0 s | 12.7 and 16.6 s |

Stock A1200, AROS, from the floppies, main → bare:

| | turbo, disk 1 | turbo, disks 1 and 2 | real drive, disk 1 | real drive, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, skipped fields | 1 108 → 836 | 1 422 → 1 219 | 1 039 → 999 | 1 242 → 1 252 |
| calm, pair late | 1 → 2 | 1 → 1 | 0 → 2 | 3 → 0 |
| round that draws, 90th percentile | 21 → 20 ms | 27 → 27 ms | 20 → 21 ms | 22 → 22 ms |
| round that draws, above 19 ms | 17.6 → 12.5 % | 24.7 → 20.6 % | 17.0 → 16.4 % | 21.1 → 21.7 % |
| season change, pair late | 16 → 18 | 14 → 24 | 7 → 15 | 12 → 21 |
| free Chip RAM with the screen | 355 288 → 349 328 | 213 320 → 207 360 | 355 288 → 349 328 | 213 320 → 207 360 |
| calm played bare | 79 % | 68 % | 30 % | 10 % |
| reads after a painting, average and most | 4.5 and 6.2 s | 6.0 and 8.5 s | 11.0 and 14.0 s | 14.9 and 18.2 s |

68030, Kickstart 3.1, from the floppies, main → bare:

| | turbo, disk 1 | turbo, disks 1 and 2 | real drive, disk 1 | real drive, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, skipped fields | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| calm, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| round that draws, 90th percentile | 6 → 6 ms | 6 → 6 ms | 6 → 6 ms | 6 → 6 ms |
| round that draws, above 19 ms | 0.0 → 0.0 % | 0.0 → 0.0 % | 0.0 → 0.0 % | 0.0 → 0.0 % |
| season change, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| free Chip RAM with the screen | 1 291 272 → 1 291 272 | 1 210 832 → 1 210 832 | 1 291 272 → 1 291 272 | 1 210 832 → 1 210 832 |
| calm played bare | 94 % | 93 % | 40 % | 28 % |
| reads after a painting, average and most | 1.3 and 1.6 s | 1.4 and 1.7 s | 8.1 and 9.0 s | 10.0 and 11.2 s |

68030, AROS, from the floppies, main → bare:

| | turbo, disk 1 | turbo, disks 1 and 2 | real drive, disk 1 | real drive, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, skipped fields | 5 → 6 | 10 → 10 | 5 → 6 | 5 → 0 |
| calm, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| round that draws, 90th percentile | 6 → 6 ms | 7 → 7 ms | 7 → 7 ms | 7 → 7 ms |
| round that draws, above 19 ms | 0.1 → 0.1 % | 0.2 → 0.2 % | 0.1 → 0.1 % | 0.0 → 0.0 % |
| season change, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| free Chip RAM with the screen | 1 287 224 → 1 287 224 | 1 222 712 → 1 222 712 | 1 287 224 → 1 287 224 | 1 222 712 → 1 222 712 |
| calm played bare | 92 % | 86 % | 41 % | 24 % |
| reads after a painting, average and most | 1.6 and 1.9 s | 2.4 and 2.7 s | 7.9 and 8.7 s | 10.7 and 11.8 s |

"Calm played bare" is the share of the calm's rounds played with the machine taken; "reads after a painting" is how long, after each painting, the next season of disk 1 and the season's extras of disk 2 took to arrive, while the game played with the system. On the 68030 the calm skipped no fields already, and nothing changes. On the stock A1200 the bare machine pays where the reads end early, at turbo speed: with the Kickstart 472 → 345 skipped fields with disk 1 alone and 639 → 471 with disk 2, with AROS 1 108 → 836 and 1 422 → 1 219. At a real drive's speed the reads cover most of a season of the reference game, and the skipped fields stay those of main, within the noise of a few dozen fields between runs. With AROS the pairs late in the season change go from 7–16 to 15–24 out of about 1 530 fields: the change itself is played with the system, as in main, and the cause is not yet known. With the Kickstart they stay at 0. Free Chip RAM goes down by 5 888 bytes on the stock A1200, the executable's growth.

The same comparison with the method of the earlier rounds, `make game-demo`: the game in a folder of the Mac mounted as a disk (Copperline's `--run`), which reads the seasons like a hard disk, "main" `59c1588` and "bare" `eea16db`; "disks 1 and 2" is `HiraHira.ext` in the same folder. main's figures are those of "The second disk and the swaying pair", above, to the field.

| | Stock A1200, Kickstart, disk 1 | Stock A1200, Kickstart, disks 1 and 2 | Stock A1200, AROS, disk 1 | Stock A1200, AROS, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, skipped fields | 433 → 257 | 621 → 378 | 720 → 256 | 841 → 386 |
| calm, pair late | 0 → 0 | 0 → 0 | 2 → 0 | 1 → 0 |
| round that draws, 90th percentile | 18 → 18 ms | 18 → 18 ms | 19 → 18 ms | 20 → 18 ms |
| round that draws, above 19 ms | 5.4 → 3.9 % | 7.8 → 6.7 % | 10.9 → 4.1 % | 13.7 → 6.8 % |
| season change, pair late | 0 → 0 | 0 → 0 | 2 → 3 | 2 → 4 |
| free Chip RAM with the screen | 536 016 → 529 936 | 422 968 → 416 888 | 345 648 → 339 496 | 232 600 → 226 448 |
| calm played bare | 99 % | 99 % | 99 % | 99 % |

| | 68030, Kickstart, disk 1 | 68030, Kickstart, disks 1 and 2 | 68030, AROS, disk 1 | 68030, AROS, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, skipped fields | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| calm, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| round that draws, 90th percentile | 6 → 6 ms | 6 → 6 ms | 6 → 6 ms | 6 → 6 ms |
| round that draws, above 19 ms | 0.0 → 0.0 % | 0.0 → 0.0 % | 0.0 → 0.0 % | 0.0 → 0.0 % |
| season change, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| free Chip RAM with the screen | 1 291 272 → 1 291 272 | 1 226 760 → 1 226 760 | 1 288 248 → 1 288 248 | 1 223 736 → 1 223 736 |
| calm played bare | 99 % | 99 % | 99 % | 99 % |

From a hard disk the reads of a season end within 0.4 s of its painting and the bare machine has 99 % of the calm. On the stock A1200 the calm loses 39–41 % of its skipped fields with the Kickstart and 54–64 % with AROS, which is no longer behind the Kickstart: 433 → 257 and 621 → 378, 720 → 256 and 841 → 386. The round that draws goes over 19 ms in 3.9–6.8 % of cases instead of 5.4–13.7 %, and no pair arrives late in the calm. The executable is 235 000 bytes, 6 544 more than in main; disk 1 keeps 11 264 bytes free.

**The exits, in Copperline.** With the Kickstart 3.1 and with AROS on the stock A1200, the same build: Q opens the question over the bare machine, N goes back to the game, which still reads keys (Esc 8 s later quits), Y quits with 0, Esc quits with 0, `SYSTEM` never takes the machine and quits with 0 too. A key held from before the moment of taking it delays the take until it is released (taken at 10.9 s instead of 8.1 with the Kickstart). Booted from a disk whose Startup-Sequence runs `HiraHira` and then `echo`: Esc in the game, then `dir` typed in the CLI: the CLI is whole, shows the `echo` and the `dir` typed, so the display and keyboard.device are back. Before the `COP1LC` fix the same test showed the scrambled screen.

**Status, 19 December 2026: the sound**, branch `feat/amiga-audio`, on `c2947f9` (ADR 0031, accepted, step 6).

**What it is.** The desktop's music, effects and ambience on Paula's four channels, without mixing on the processor: looped instruments drawn from the desktop's timbres, the desktop's composer note for note, its cues and its nature as tapes. `sounds.hha`, 7 547 bytes packed and 12 424 in Chip RAM, is a section of the extras on disk 2: disk 1 has no room for it, and **without disk 2 the game is silent**. The game starts reading it as soon as it finds disk 2, while it opens its screen, before the sway frames, and opens Paula when it has arrived, a few seconds into the game from a floppy: read before the screen, it made the picture come about 2 s later from the floppies, and the site's player, which checks for a picture after 40 emulated seconds, found none. Now the picture comes about 0.4 s after main's, from the larger executable on disk 1 (39.5 s against 39.1 s, stock A1200 with AROS, both floppies at their true speed). The measures above are of the build before this change; after it, from a hard disk, the fingerprint is the same, the calm skips 282 fields with the Kickstart and 298 with AROS, within the noise of a build, and the season change with AROS has 4 late pairs. The free Chip RAM with the screen is measured before the bank is unpacked, about 12 KB later. M turns the sound off and on; while the question before quitting is open the sound goes on at a quarter of its volume. The bloom is the desktop's since the cascade (ADR 0032) for a group of four blossoms, a note for each, as on the Amiga they burst together.

**Who does what at each field.** The engine moves on in the game's loop, by the fields passed since the last time: in the calm at the end of every loop, by as many as the time left in the field allows, measured with the EClock with a quarter of the field to spare, and by one when it is 9 fields behind; at the end of every loop in the season change, three at most. Right after putting the sprites' chains in place the loop writes Paula's registers, if the engine has changed anything. The vertical blank counts the fields: with the system a server on exec's chain, on the bare machine a `jsr` from the game's level 3 interrupt, after the blitter's part. While the loop waits for that blank to put its chains in place, the interrupt only counts it, in a few instructions and without saving a register. Otherwise it writes the registers if the loop has not done it in the field before, and from 10 fields behind it moves the engine on by itself, one field per blank, so that the music goes on while the system holds the machine for a read. While the season change is on the screen the ambience waits. Each instrument plays no faster than it needs, at the lowest rate that blurs none of its notes by more than 1 % of their energy beyond Paula's fastest rate; a note that fades ends below volume 1. What runs at every field is in assembler, `audio.s`: the notes (`hirahira_notes`, the same as `Note::field`, with the common case in a loop of 200 bytes that stays in the 68020's cache) and the registers (the same as `Engine::registers`), both checked against the Rust on the Amiga, side by side, by measurement: the notes the same in 25 374 fields out of 25 374, the registers in 19 707 out of 19 707 (on the second round's code; the third round changed the assembler only in when it runs and in the level at which a note ends, the same as the Rust's).

**The measures**, in Copperline from a hard disk (`--run`), the reference game of 900 s with `DEMO`, main `c2947f9` (with #59, which made the game's Rust faster) → this branch:

| | stock, Kickstart, disk 1 | stock, Kickstart, disks 1 and 2 | stock, AROS, disk 1 | stock, AROS, disks 1 and 2 |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| sound | none, none | none, plays | none, none | none, plays |
| calm, skipped fields | 142 → 146 | 208 → 284 | 147 → 159 | 219 → 285 |
| calm, pair late | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| calm, round that draws, 90th percentile | 17 → 17 ms | 18 → 18 ms | 17 → 17 ms | 18 → 18 ms |
| calm, round that draws, above 19 ms | 2.8 → 2.8 % | 4.3 → 6.2 % | 2.8 → 3.0 % | 4.6 → 6.0 % |
| calm, round that does not draw, median | 5 → 5 ms | 10 → 11 ms | 5 → 5 ms | 10 → 11 ms |
| bloom, skipped fields | 594 → 598 | 610 → 627 | 596 → 600 | 613 → 628 |
| petals, skipped fields | 273 → 274 | 295 → 345 | 274 → 279 | 296 → 338 |
| bloom and petals, pair late | 0, 0 → 0, 0 | 0, 0 → 0, 0 | 0, 0 → 0, 0 | 0, 0 → 0, 0 |
| season change, skipped fields, pair late | 1 287, 0 → 1 287, 0 | 1 305, 0 → 1 401, 0 | 1 298, 9 → 1 307, 5 | 1 333, 3 → 1 451, 6 |
| free Chip RAM with the screen | 542 160 → 531 768 | 429 312 → 405 712 | 351 720 → 341 328 | 238 872 → 215 656 |

| | 68030, Kickstart, disks 1 and 2 | 68030, AROS, disks 1 and 2 |
| --- | --- | --- |
| fingerprint | `8007f19c`, `8007f19c` | `8007f19c`, `8007f19c` |
| calm, bloom and petals, skipped fields | 0, 0, 0 → 0, 0, 0 | 0, 0, 0 → 0, 0, 0 |
| calm, round that draws, 90th percentile | 6 → 6 ms | 6 → 6 ms |
| season change, skipped fields | 332 → 362 | 485 → 498 |
| free Chip RAM with the screen | 1 226 760 → 1 214 336 | 1 223 736 → 1 211 304 |

**The cost, as it is accepted.** The budget aimed at for step 6 was about 30 skipped fields more in the calm of the stock A1200 than without sound. With both disks the calm skips 76 more with the Kickstart and 66 more with AROS; with disk 1 alone, the sound's code without its bank, 4 and 12. Before #59 the third round ended at 441 and 472 against main's 378 and 386 (`9fb67ef`), 63 and 86 more: #59 lowered the calm with and without sound by about the same number of fields, so the cost of the sound stayed about the same while the calm it is measured against is now lower. The petals skip about 45 fields more and the season change about 100 more with both disks; with AROS the change has 6 late pairs against 3 in main (48 at the end of the second round). No pair is late in the calm, the bloom or the petals. The free Chip RAM of the stock A1200 with AROS and both disks stays above 200 000 bytes. ADR 0031 is accepted with this cost; bringing it down is an open item ("What remains", below).

**The third round**, one lever at a time, each on top of the one before, stock A1200 with both disks, on main `9fb67ef` (378 and 386 in the calm, 4 late pairs with AROS); disk 1 alone measured where marked:

| | end of the second round | each instrument at its own rate | notes end below volume 1 | interrupt only counts while the loop waits | ambience waits during the season change on the screen | short interrupts and loop hooks | catch-up in any loop by the time left (this branch) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| calm, skipped, Kickstart | 461 | 467 | 458 | 457 | 452 | 452 | 441 |
| calm, skipped, AROS | 467 | 473 | 474 | 469 | 476 | 479 | 472 |
| season change, pair late, AROS | 48 | 39 | 33 | 13 | 7 | 6 | 4 |
| disk 1 alone, calm, Kickstart and AROS (main 257, 266) | 294, 312 | | | | | 281, 268 | 275, 279 |
| calm, bloom and petals, pair late | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- **Each instrument at its own rate.** The exporter finds, for each instrument, the lowest rate at which no note, a semitone apart, has more than 1 % of its energy blurred beyond what Paula's fastest rate blurs: lost above the Nyquist frequency of its variant, or in the images that the steps between samples put at the rate less each harmonic. Paula then reads fewer words: per line, on a host model of the four seasons' music and ambience, 1.44, 1.48, 0.85 and 1.22 before, 1.09, 0.99, 0.79 and 0.96 after, and 1.00, 0.87, 0.70 and 0.86 with the next lever. Per instrument, rate at the highest note and energy blurred, mean over the range: the spring pad (147–330 Hz) 21 096 → 10 548 samples a second, 0.10 → 0.37 %; the winter pad (110–262 Hz) 13 395 → 6 698, 0.15 → 0.36 %; the pluck 25 088, 0.31 → 0.34 %; the thump 11 520 → 5 760, 0.01 → 0.02 %; the chords of the cues (pluck, glass, wood, celesta), the flute, the cricket, the bell, the chirp, the glass, the wood, the celesta and the jingle unchanged, their highest notes already below the new rates. In the calm it gave nothing measurable on its own, within the noise; the bank grew by 384 bytes of samples, as the low variants are longer.
- **Notes end below volume 1**, where Paula would still read their loop at volume 0: lossless, as the volume written is the level times the master volume over 1 024.
- **The interrupt only counts the blank while the loop waits for it**: the loop writes the registers and moves the engine on after its chains. Most of the late pairs of the change went with it, 33 → 13.
- **The ambience waits while the season change is on the screen** (a command of the game, `paula::calm`), and goes on when the new painting has come in: without the ambience at all, a build made only to measure had 2 late pairs with AROS, so the ambience's notes during the paint made most of them. Holding it for 300 fields after the change, instead, gave 17.
- **Short interrupts and loop hooks.** With disk 1 alone, silent, the build before skipped 287 fields against main's 257; without the call at each blank 274, and without the loop's hooks too 261: the call, with its registers saved, and the hooks cost about 26 fields with the sound off. Now both interrupts return after a few instructions when the sound is off or the loop waits, the loop's flag is cleared by the registers' write, and the loop does not look at the sound when it is off.
- **Catch-up in any loop by the time left.** The engine now moves on in any loop of the calm, drawing or not, as long as it ends with a quarter of the field to spare, and by one field when it is 9 behind, instead of from 8 behind back to 6; the interrupt catches up less.
- **Tried and left out**: the notes' state laid out for one read per field (the notes the same as the Rust's in 25 278 fields out of 25 278, but the engine 198.5 EClock ticks a field against 186: slower; 454 and 466 in the calm); functions and blocks aligned on 4 bytes (main 377 and 376, the branch 455 and 458: no effect, while moving the code by 2 bytes changes the calm by about 9 fields); the ambience held 300 fields after the change (455, 472, 17 late pairs). **Not tried**: a coarser grid of the notes, every other field: the engine is bound by its instructions and its accesses per field, the first round's sequencer every other field cost more to catch up, and laying out the notes for fewer accesses did not help.
- **Where the fields go now**, with a counter in the calm of the Kickstart, on the build before the last rebase: of 11 180 loops, 1 453 ran past their field, and only 47 of them (22 that draw) would have ended in time without the sound's own time in the loop, which ran in 6 003 of them. So most of what is left is not the engine's time but Paula's DMA in the lines the game draws, and the game's accesses to Chip RAM around it; reading 30 % fewer words a line did not show in the calm.

**The attempts of the first two rounds**, one after the other, each on top of the one before, stock A1200 with both disks, against main `03e6676`; the noise of a build, from the layout of the code alone, is about 15 fields in the calm:

| | first version | engine moved on only when a note or an event is due | registers written only when something changed | notes in assembler | events looked at only when due | vertical blank and registers in assembler | catch-up by the time left in the field | registers written by the loop after the chains | notes loop of 200 bytes, in the cache | no catch-up in the interrupt while the loop waits; 3 fields a loop in the change | forced catch-up back to 6 behind (end of the second round) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| calm, skipped, Kickstart (main 378) | 619 | 592 | 565 | 558 | 558 | 478 | 465 | 449 | 454 | 460 | 461 |
| calm, skipped, AROS (main 386) | 604 | 588 | 554 | 576 | 579 | 486 | 462 | 452 | 458 | 489 | 467 |
| calm, pair late, Kickstart and AROS | 0, 2 | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0, 1 | 0, 1 | 0, 0 | 0, 0 |
| petals, pair late, Kickstart and AROS | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 16, 17 | 16, 20 | 17, 16 | 0, 0 | 0, 0 |
| season change, pair late, AROS (main 4) | 90 | 86 | 113 | 126 | 130 | 34 | 33 | 36 | 34 | 49 | 48 |
| engine, EClock ticks a field | 355 | | | | 166 | | | 190 | 181 | | |

Tried and left out: the sequencer moved on every other field (420 ticks a field instead of 355, more work to catch up); the rare paths of the notes split out in Rust (380 instead of 355); the interrupt saving fewer registers (475 and 480 in the calm, no gain); every sample at half its rate, which saves about 12 to 24 fields in the calm (453 and 458 against 465 and 462) but takes away what is above 3.5 kHz, 2 to 4 % of the desktop's energy.

**Where the fields went** at the end of the first round, with builds made only to measure, Kickstart and AROS in the calm: the sound's code and bank in Chip RAM, with the sound never opened, 396 and 402 (main 378 and 386), and a season change without late pairs; the engine stopped, the bank loaded, 415 and 419; without Paula's DMA 441 and 448 against 458 and 477, and 504 and 511 against 558 and 579 on an older build: Paula reads the samples from Chip RAM in the lines the game draws, about two words a line with three or four channels on; every period doubled, half the reads, 534 and 557 against 558 and 579; without the registers written 440 and 437. Late pairs in the season change with AROS: none with the code alone, 5 with the engine stopped, 36 without the DMA, 13 without the registers: they come from the engine's time in the loops of the change; why only with AROS was not found. On the stock A1200 every instruction and every access to data comes from Chip RAM, about 20 cycles each, so the engine is bound by its accesses to the notes more than by its code.

**The handovers**, on this branch, with counters of the vertical blanks, of who moved the engine on and of the interlace field of each blank (`VPOSR`), in the reference game: on the stock A1200 with the Kickstart 23 881 blanks in 23 895 fields of the EClock, through the handovers between the system and the bare machine, the reads of disks 1 and 2 and four season changes; the engine moved on 17 389 times in the game's loop and 6 491 in the interrupt, once per blank: the music goes on across the reads, while the system holds the machine. With AROS 23 997 in 24 012, 17 391 and 6 605. The 68030 18 527 in 18 538 with the Kickstart, 16 795 and 1 731, and 18 525 in 18 536 with AROS, 16 798 and 1 726. The interlace field: on the bare machine no two blanks in a row have the same, 0 in 14 104 with the Kickstart and 8 in 14 044 with AROS, 0 on the 68030; with the system the same field comes twice now and then, 15 times in all with the Kickstart, 574 with AROS, 5 and 8 on the 68030, while the system holds the machine, and the count of the blanks stays the same.

**Sizes.** The executable is 244 300 bytes, 11 416 more than main; disk 1 keeps 1.5 KiB free, three blocks (xdftool; 13 KiB in main). `HiraHira.ext` is 195 769 bytes, 7 563 more; disk 2 keeps 683 KiB free. Room on disk 1 can be made by crunching the executable, which `gzip -9` packs into 108 169 bytes, at the cost of unpacking it at the start, or by moving part of `HiraHira.dat`, 638 162 bytes, to disk 2, which would then be needed for that part too.

**The recordings**, in the scratchpad of the work and not in the repository: the four seasons and the effects channel on the 68030 with the Kickstart, side by side with the desktop's rendering of the same reference game, checked by measurement (the notes' pitches, the composer's beats, the levels). Those of the end of the second round had the same spectrum second by second as those of the first version, at a median correlation of 0.991 to 0.997 per season. Those of this branch, against those of the end of the second round: the energy above 3.5 kHz grows from 0.7–0.8 % to 0.9–1.4 % of the whole, the images of the steps of the slower rates (the desktop has 1.8–4.0 %); the spectrum second by second correlates at a median of 0.85 to 0.94 per season, with the images and the bloom's new notes (ADR 0032); the long-term spectrum below 8 kHz is 3.1 to 4.4 dB from the desktop's, recorded before the cascade, against 3.9 to 5.3. They were not checked by ear.

**Status, 20 December 2026: the loading card, the season change and the cascade**, branch `feat/amiga-transitions`, on `c723370` (ADR 0033, accepted).

- **The crunched executable.** `hirahira-assets crunch` packs the hunks with the paintings' LZ, and `stub.s`, 944 bytes, unpacks them at the start (`hirahira_unpack` moved from `call.s` to `unpack.s`, which the stub and the game share). The executable goes from 244 300 bytes to 122 192 crunched, 281 220 unpacked with this branch's code; disk 1 from 1.5 KiB free to 122.5 KiB. `CRUNCH=0` builds the plain one.
- **The card** (`card.rs`, `card/screen.rs`): a lores screen of 3 planes in front of the game's while a season is read and painted, at the start and at a season change of 3 s of work or more, that is not on the 68030: the washi of the season, the title, a branch that grows with the work, blossoms that open along it, petals drifting, the time left. At the start a plucked note on one channel of `audio.device` for each blossom (`paula::Chime`). The game's fades go to the washi instead of black, in 8 steps instead of 12; the card opens behind, all paper, and comes to the front whole. With AROS, where `LoadRGB32` remakes the copper lists and shows one colour for a field, only the copper changes the colours in a fade. `HiraHira PLAIN` leaves the card out.
- **The estimate.** The season is read in three packets, 8 KB, 16 KB and the rest: the second gives the disk's speed. The painting is counted by its rows and by the work after them; while it paints the card moves at every field counted by CIA-A's time-of-day counter.
- **The cascade of ADR 0032**, from `hirahira_game/src/cascade.rs` itself, compiled with `#[path]`: a light per cell, the petals of each cell at its turn, at most 16 in flight.
- **The stack.** The World, 10 KB, was built on the stack of `run` before being written into its memory; with the card's code the stack of 16 KB overflowed after the first painting, and the AROS ROM stopped with "Sanity check on memory list failed". It is now built in a function of its own, `place`, whose room is given back before the game plays: 12 KB of the 16 are used at most.
- **AROS and two screens.** With AROS a screen opened behind the card made the chips show the card's planes with the game's mode; the game's screen now opens first, behind, and the card after it.

The measures are in ADR 0033. From the floppies the game's picture comes at 33.8 s with Kickstart 3.1 and 35.1 s with AROS on the stock A1200, against 36.5 and 40.0 in main, and the whole card from 13.6 and 16.2 s. The season change is no longer than in main: 9.28 s against 9.30 on the stock A1200 and 2.96 s against 3.20 on the 68030, with the Kickstart; the calm, the bloom and the petals of the stock A1200 skip up to 83 fields more in the demo, whose calm is 600 fields longer. Not tried: the start of the crunched executable from the Workbench, and a real machine.

**Status, 20 December 2026: the AND on an address register**, branch `fix/llc-and-address`, on `33f932f`.

- **The error.** llc wrote `and.l #65535, %aN` in the game: twice in `World::draw` and once in `World::prepare_pair`, after #59 had moved the petals' spin to 32 bits to keep it out of a third place. The instruction does not exist, and the encoder writes the data register with the same number: the address kept the high half of what was in the register, and the data register had its own cleared. In the first place in `World::draw` that data register was still live. The game still gave `8007f19c`: in the reference game those high halves were evidently zero.
- **The cause.** The pseudos that widen an i16 to i32 in a register, `MOVZXd32d16` and `MOVSXd32d16`, had an XR32 destination, data or address register, and their expansion after register allocation puts ANDI or EXT on the destination. The same pseudo with EXT is the `ext.l %a0` seen in a measurement probe on 15 December.
- **The fix.** Patch 0008 gives both a DR32 destination, like the 8-bit pseudos: a value needed in an address register is copied there after the widening (`amiga/llvm-patches/README.md`). Its lit test fails with the seven patches and passes with eight; the upstream test `register-spills.ll` expected the same illegal instructions and is regenerated. All 178 backend tests pass.
- **The guard.** `make game` also has llc write the assembly, and `amiga/tools/check-asm.sh` fails the build on an AND, OR, EOR, NOT, NEG, EXT, CLR, SWAP, shift, rotation, multiplication or division with an address register as its destination. It reads the text because the object and its disassembly show the data register. With the seven patches it finds the three places in the game and ten in compiler-builtins; with eight, none.
- **The workaround** of #59 in `petals.rs`, the spin in 32 bits, stays: it costs nothing.

The measures, in Copperline from a hard disk with both disks' files, the reference game with `DEMO`, main `33f932f` → this branch. Two runs of the same build give the same numbers, so the differences are the code's:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields, pair late | 357, 0 → 360, 0 | 381, 0 → 382, 1 | 0, 0 → 0, 0 | 0, 0 → 0, 0 |
| bloom, skipped fields | 642 → 647 | 642 → 650 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 374 → 371 | 371 → 369 | 0 → 0 | 0 → 0 |
| season change, skipped fields, pair late | 1 057, 0 → 1 056, 0 | 1 072, 1 → 1 074, 1 | 379, 0 → 379, 0 | 343, 0 → 343, 0 |
| calm, round that draws, above 19 ms | 7.2 → 7.3 % | 7.4 → 7.6 % | 0 → 0 % | 0 → 0 % |
| free Chip RAM with the screen | 493 816 → 493 872 | 303 480 → 303 536 | 1 291 272 → 1 291 272 | 1 288 248 → 1 288 248 |

The executable is 52 bytes smaller unpacked, 281 220 → 281 168, and 28 bytes smaller crunched, 122 196 → 122 168. The fix costs nothing measurable: the stock A1200 moves by at most 8 skipped fields out of about 1 700 in the bloom and by 3 in the calm, both ways, as register allocation shifts in `World::prepare_pair`; the 68030 is unchanged. With AROS one pair is late in the calm of the stock A1200, against none.

**Status, 20 December 2026: the assembler for the 68020**, branch `perf/amiga-asm-020`, on `95e29ae`. The hand-written assembler (`call.s`, `audio.s`, `unpack.s`) uses what the 68020 has and the 68000 had not, and above all keeps the hot loops inside the 68EC020's 256 bytes of instruction cache: on the stock A1200 code, data and stack are all in Chip RAM. One commit per step, each with its measures; every routine gives the old one's results, checked on the host in unicorn's 68020 against the old routine (and `pack.rs`'s round trip for the decoder) and in Copperline by checksums.

- **The LZ decoder.** The stream's words with one `move.w`, at any address (−3.6 %); the loop over the sequences in 246 bytes, with the rare cases out of it (−13.8 %): the four paintings unpack in 1.08–1.13 s each instead of 1.17–1.36, 16.9 % less, on the stock A1200 with interrupts off. Copying a long at a time made the loop longer than the cache and the paintings 5–6 % slower: left out. The stub shares the decoder.
- **The row c2p.** The counter in the high word of d7 (−3.8 %), and a 6-plane network, 65 operations instead of 84 (−13.1 %; `planar.rs` mirrors it in a test): a row of 640 pixels 0.92 ms instead of 1.10, a cell of 40 rows 9.4 % less.
- **The sound.** The field entered past its callers' checks, the phases as words with a sine of long words, `mulu.w` where both factors fit in 16 bits (a test in `sound.rs` runs the engine through the four seasons to prove it), the channel loops with `dbra`: a field of four notes 173 µs instead of 188, the registers from the loop 72 µs instead of 75, the vertical blank's field 92 µs instead of 99.
- **`memset`, `memcmp`, `memcpy`.** No multiplication to spread the byte (−5.6 to −10 %); 16 bytes a turn in `memcmp` (−7.2 % for the 78 bytes of the field); longs for blocks below 16 bytes in `memcpy` (12 bytes −34 to −40 %, 78 bytes −17 to −21 %).
- **Left out, gaining nothing measured:** `sne` with `extb.l` in `hirahira_blit_next`, and `move.l` for the stub's long relocation steps, which come only for jumps above 510 bytes.

The reference game, in Copperline from a hard disk, main `95e29ae` → this branch; two runs of the same build give the same numbers:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields, pair late | 360, 0 → 338, 0 | 382, 1 → 364, 0 | 0, 0 → 0, 0 | 0, 0 → 0, 0 |
| bloom, skipped fields | 647 → 638 | 650 → 639 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 371 → 368 | 369 → 370 | 0 → 0 | 0 → 0 |
| season change, skipped fields, pair late | 1 056, 0 → 1 048, 0 | 1 074, 1 → 1 078, 0 | 379, 0 → 371, 0 | 343, 0 → 327, 0 |
| calm, round that draws, above 19 ms | 7.3 → 6.7 % | 7.6 → 7.3 % | 0 → 0 % | 0 → 0 % |
| painting unpacked and converted, average of 21 | 2.48 → 2.13 s | 2.50 → 2.16 s | 0.91 → 0.87 s | 0.91 → 0.87 s |
| season change, from the fade out to the fade in, average of 20 | 9.22 → 8.80 s | 9.32 → 8.90 s | 2.94 → 2.89 s | 2.90 → 2.84 s |
| the first painting shown, from the start | 8.69 → 8.19 s | 10.60 → 10.09 s | 3.09 → 3.03 s | 3.35 → 3.29 s |
| free Chip RAM with the screen | 493 872 → 493 760 | 303 536 → 303 424 | 1 291 272 → 1 291 272 | 1 288 248 → 1 288 248 |

From the two floppies at their true speed on the stock A1200 the washi card appears 0.12 s earlier with the Kickstart (13.02 → 12.90 s) and 0.10 s earlier with AROS (15.58 → 15.48 s): the stub unpacks the game faster. The executable is 96 bytes larger unpacked, the sine in long words, and 156 bytes larger crunched, 122 168 → 122 324.

**Status, 20 December 2026: the service ema**, branch `feat/amiga-service-ema`, on `1600a67` (ADR 0035, accepted).

- **The tablet.** D opens a washi tablet of 192×136 below the question's card, at (432, 372), over painting only, then its second page, then closes it. Page 1 has the loops per second out of 50, the moment, a gauge of the ms per field with a notch at 20 and the fields skipped in the last 10 s; page 2 the parts stacked on one bar with a legend, the sprite channels, the chains copied and the late ones, the petals in flight, Paula's voices, the free Chip RAM, the stack and the machine. The words are in Italian, from EB Garamond, pre-rendered into `service.hhe` (`hirahira_assets::amiga::service`, with `skrifa`; since the legible text, with `font.rs`), which goes at the end of `HiraHira.dat` and is read only at D (once after the first painting, since the fix for the stock A1200 from the floppy, below). A value past its budget is written in colour 23, dark ice.
- **The measures.** The loops per second, the skipped fields by the EClock, five more stamps that make the parts add up to the work, and a stack measure that works on the bare machine. The old panel, its pixel font and the colour bar in `COLOR00` are gone, and with them `Program::banked_lines`.
- **The cost.** Closed: a flag tested at each stamp, and the rest out of the loop's code (`World::serve`). Open: 42 KB taken with `AllocMem` at D and given back when it closes, with the painting under the tablet, the words read from `HiraHira.dat` with a second handle of the file, and their index; the page and the values that change are drawn in bands of 4 rows in the time the loop leaves, and copied to the screen when whole.
- **The season change of the 68030**, about 290 skipped fields fewer: main computed the bar's table of banked rows at every rewrite of the copper's lists, with the bar off too (`Program::banked_lines`); main without it skips as many as this branch, and the change looks the same.

The measures are in ADR 0035. Closed, the fingerprint is `8007f19c` on the four machines; on the stock A1200 the calm, the bloom, the petals and the change move by at most 9 skipped fields against main, about as much as main itself with its code shifted by 12 bytes, and 3 128 bytes more of Chip RAM are free. Open, the 68030 does not change, and the stock A1200 skips twice the fields of the calm or more.

**Status, 20 December 2026: legible text**, branch `fix/amiga-font-legibility`, on `9e13c8c`. The fonts of the assets are no longer drawn by the `amiga` example of `hirahira_render`, which kept only the solid triangles of the letters and lost their rim: `hirahira_assets::amiga::font` fills them from the variable EB Garamond (`assets/fonts/EBGaramond-wght.ttf`, OFL) with 8 × 8 samples per pixel, at semibold up to 14 pixels, medium up to 23 and regular from 24, softens them vertically by 1, 6, 1 eighths against the interlace flicker and puts each pixel on the ink tone whose share of ink is nearest to its coverage: full ink from 3/4, ink at 2/3 from 1/4. Before, every pixel under 45 % became transparent and "Return" read "Retum" at 12 pixels. The small font grows from 12 to 14 pixels, in semibold: no hires text is smaller. `render_text` and `ramp` give the cards and panels to come a line at any size, weight and number of tones. The quit card and the loading card's titles keep their packed size, 2 880 and 2 400 bytes; the letters of the time left grow from 1 408 to 1 496 bytes, one row more for the old-style figures; the executable grows by 88 bytes unpacked and 76 crunched, 299 408 and 130 856. On `95e29ae`, before the service ema, the reference game gave `8007f19c` on the stock A1200 with Kickstart 3.1 and with AROS: only the pictures of the text change. The service ema draws its words with the same rasteriser and tones (ADR 0035): its faded and dark ice words, drawn before only from half coverage, lost the bar of the e and the foot of the 2 at 14 pixels; now they are drawn wherever the ink would be, and `service.hhe` shrinks from 11 186 to 7 958 bytes, as each piece's box holds only the pixels drawn.

**Status, 20 December 2026: Hana-fubuki, the loader, and the sound on disk 1**, branch `feat/amiga-hana-fubuki`, measured on `1600a67` and moved onto the service ema, `9e13c8c` (ADR 0036, accepted).

- **The sound on disk 1.** `sounds.hha` is `HiraHira.snd`, written by `make adf` right after the executable; the game reads it first (`Loader::start_sounds`) and opens Paula with the loader's theme before the screens. Disk 2 holds only the sway frames; kind 2 of `extras.hhx` is retired. `sounds.hha` is at version 2, with a fifth record, the theme (`hirahira_audio::export::theme`): D major's pentatonic, pad, breathy flute and wind, a bell at each tenth of the work, suspended chords; `paula::begin` hands over to the season's music at the theme's next chord.
- **The loader** (`fubuki.rs`, `fubuki/screen.rs`, assets `loader.hhl` from `crates/hirahira_assets/src/amiga/loader.rs`), in place of the card (`card.rs` is gone): an Intuition screen on our own BitMap of 7 planes, AGA dual playfield. The system's list is patched in three places (`Hooks`: `BPLCON0` with the dual playfield, `BPL2MOD` for the interleaved back planes, their pointers for the double buffer); a `UCopList` jumps to our list, which writes `FMODE` (the system's, with 32-pixel sprites: with AROS the system has 64), `BPLCON4`, `BPLCON2`, the sprites, the paper's 24-bit gradient line by line and, every 8 lines, the fogs of the depth classes. The nibbles of `COLOR00` are written next to each other: apart, the moves of a band spilled into the next line and left stripes on the left. With AROS `ScreenToFront` is asynchronous: the places are looked for during up to 50 fields.
- **The storm.** 100 petals, in 8 depth classes for the bobs, born at the edges, turning around the middle and coming closer; the bobs are cleared and drawn with the blitter in the buffer not shown, one word wide when they fit in 16 pixels with their shift; the nearest, in 4 classes, are 32-pixel sprites on all 8 channels, up to 6 petals a channel in a field, whose rows are copied with `memcpy`. The tables (sines, scales, approach, turn) are native arrays read in place; a `View` per step holds what all petals share. When the estimate passes a slot of the ensō, the nearest petal of that class goes there and is stamped into the front planes.
- **The 68020.** On the stock A1200 everything is in Chip RAM, and a step of 100 petals took 67 ms. With the tables, the `View`, the copies and the cuts below, it takes 25 ms on average with the bobs every other step while the disk is read. It does not reach 50 fps: the sprites move at every step, about 19 per second while the disk is read, the bobs at about 10. While the game paints, the storm calms to 20 petals on the 68030 (4 fewer each field); on the 68020 (`exec::has_68030`) it settles into the paper in 16 fields, without a blit, and the ensō is stamped as the work goes on: from a hard disk the first painting takes 6.6 s instead of 7.5 with the storm, against 5.7 s without the loader. Between the steps the music engine keeps time.
- **AROS and Chip RAM.** On the stock A1200 with AROS a failing `AllocMem` with little Chip RAM ends in "Memory freed twice" (found with a forced failing allocation of 2 MB). `exec::alloc_if_free` asks `AvailMem` first; the loader checks all it needs before it opens (`room`), about 184 KB of Chip RAM; the extras' blocks are allocated only after the loader closes (`Extras::reserve`). With AROS on the stock A1200 35 KB of Chip RAM remain while the loader is open.
- **The blitter** is taken with `OwnBlitter` and waited for at once (the previous owner's blit may still run), and given back after each batch.
- **The season change** has the loader's variant with the season's kanji, name and inscription, shown only when the game waits for the disk or, on a 68030, when the work is 3 s or more: on the stock A1200 it made the change 1.9 s longer than main's (10.72 s against 8.80 with the Kickstart), so there the washi alone covered it. Since 22 December 2026 it is shown whenever the change takes more than 3 s, so on the stock A1200 too (ADR 0036, amended).
- **The text**: the Latin text through the fonts' rasteriser, `font::render_text` at the weight of its size, in the loader's 8 tones; the Japanese from `scripts/loader-glyphs.py` (uv, fonttools), which writes the outlines of 16 characters of Shippori Mincho at a pinned commit into `assets/fonts/loader-glyphs.txt`, rasterised by `outline.rs` with true coverage, the same [1, 6, 1]/8 filter and 8 tones.

The measures are in ADR 0036. The music starts 1.2 s after the code with Kickstart 3.1 on the stock A1200 (0.5 s with AROS, 0.8 and 0.4 s on the 68030), the loader 0.7 to 1.7 s after it; the game's picture comes later than in main, by 4.1 s with the Kickstart and 5.9 s with AROS on the stock A1200 and about 3 s on the 68030, see the consequences there.

**Status, 20 December 2026: the living colours**, branch `feat/amiga-living-colours`, on `0301d68` (ADR 0037, accepted).

- **The breathing light.** A wave of light of ±3 % runs down the painting's colour sets, a period of 10.24 s and a wavelength of two screens, each channel moved by 1/256 a step, tinted by the season (`living.rs`). The copper instructions do not change: the values of the painting's colours are rewritten in both lists, only the words that change, at most two sets a field.
- **The table** of 17 sets × 17 levels × 16 colours, the two copper words of each, 19.6 KB with the levels, is made with the painting once the loader has closed, in memory of its own that goes back before the loader opens again; `copper::Program::value_words` gives the places of the words in the real lists.
- **Who writes.** The game's loop, as it starts waiting for the vertical blank, serves the next field; the vertical blank (our level 3 on the bare machine, an exec server with the system) counts the fields and serves them only after 10 without the loop. A set is not written while the beam is within 4 lines of its reload rows. While the game rewrites a list it holds them, and puts the living words back after. The fades and the loader stop the wave; the fades multiply its colours as shown.
- **The flowing water**, colour cycling on 4 reserved colours per band: a mock-up only, with its notes in ADR 0037.

The measures are in ADR 0037. The calm of the stock A1200 skips 28 fields more with the Kickstart and 30 with AROS, out of about 10 250; the bloom, the petals and the season change as in main; on the 68030 nothing in play. The season change is 0.32 s longer on the stock A1200. With the loader open 10.7 KB less Chip RAM is free, the code. The work is about 0.4 ms a field served on the stock A1200, 0.11–0.15 on the 68030, almost all while the loop waits.

**Status, 20 December 2026: Chip RAM on the stock A1200**, branch `perf/amiga-memory`, on `c4471d8`. On the stock A1200 everything is in Chip RAM, the executable too; the steps, biggest first, each with its measures in the commit:

- **The loader from disk.** `loader.hhl`, 25 151 bytes, was in the executable though the loader shows three of its ten sections. It is now the first file of `HiraHira.dat`: when the loader opens it reads the head and those three sections, 9–10 KB packed, with one second handle (`Loader::read_pieces`); the common and the season's are read into the front planes and unpacked from there, the front playfield is kept packed to put the planes back. The executable unpacked loses 24 240 bytes.
- **The World and the canvas in place.** They are written field by field into memory that `AllocMem` clears: the colours, 10 KB almost all zeros, were a constant built on the stack, `Buffers::UNKNOWN` one of 3.4 KB and the copper plans one of half a kilobyte (`Colours::place`, `Plan::place`). The executable loses 12 320 bytes, and 10 KB no longer pass through the 16 KB stack.
- **The code that runs once built for size**, `#[optimize(size)]` on the start, the end, the reports and the opening and closing of the screens and of the loader; the hot paths keep `opt-level` 3. **The digit sheet**, 16 KB in chunky, is unpacked once at the start into memory given back at once, not every season into a block of its own; the flower sheet's block has the size it needs. Together the executable loses 15 860 bytes, and the game holds 18 816 bytes fewer.
- **The canvas** goes from 72 132 to 48 520 bytes: the table of the distances between the fixed colours keeps only the first 32, which the flowers use (a test checks the four sheets), 4 KB instead of 16, and computes the others; the card of the question is written to the planes a row at a time from its packed bytes, without its 11 520 chunky pixels.
- **The reports** of the free Chip RAM now also come when play starts, at the season change, after it and when the service ema opens.

The executable is 304 412 bytes unpacked instead of 355 852, 142 380 crunched instead of 167 944; `HiraHira.dat` grows by the 25 151 bytes of the loader. Free Chip RAM, main `c4471d8` with the same reports → this branch, from a hard disk:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| with the loader open | 241 936 → 334 880 | 44 680 → 137 624 | 1 135 520 → 1 135 520 | 1 128 176 → 1 128 176 |
| in play, the calm | 293 032 → 387 496 | 102 936 → 197 544 | 1 213 392 → 1 213 392 | 1 210 296 → 1 210 296 |
| largest block in play | 291 064 → 385 440 | 48 720 → 132 576 | 1 211 016 → 1 211 016 | 1 208 272 → 1 208 272 |
| at the season change | 312 648 → 407 112 | 122 696 → 217 160 | 1 213 392 → 1 213 392 | 1 210 296 → 1 210 296 |
| with the service ema open | 254 040 → 348 504 | 64 088 → 158 552 | 1 213 392 → 1 213 392 | 1 210 296 → 1 210 296 |

From the floppies, both disks, on the stock A1200: with the Kickstart 246 552 → 339 496 with the loader open, 296 672 → 391 136 in play and 316 288 → 410 752 at the change; with AROS main had no room for the loader ("not enough memory, 180 808 bytes of Chip RAM": 215 544 were free with the screen) and the game started on the washi card, now the loader opens with 118 216 free, and in play 83 656 → 178 120, at the change 103 416 → 197 880. On the 68030 the executable and the canvas are in Fast RAM, and Chip RAM does not change.

The game's frames, the reference game with `DEMO`:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields, pair late | 382, 0 → 364, 0 | 398, 0 → 382, 0 | 0, 0 → 0, 0 | 0, 0 → 0, 0 |
| bloom, skipped fields | 643 → 635 | 646 → 638 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 375 → 372 | 372 → 373 | 0 → 0 | 0 → 0 |
| season change, skipped fields, pair late | 1 049, 0 → 1 051, 0 | 1 069, 1 → 1 068, 1 | 86, 0 → 89, 0 | 86, 0 → 86, 0 |
| calm, round that draws, above 19 ms | 7.6 → 7.5 % | 7.8 → 7.6 % | 0 → 0 % | 0 → 0 % |
| stack used, of 16 384 | 12 536 → 13 480 | 12 840 → 13 784 | 12 536 → 13 480 | 12 840 → 13 784 |

The calm of the stock A1200 skips 16–18 fields fewer and the bloom 8 fewer, out of about 10 250 and 1 730: more than the noise of ±3, but the other way, most likely the code's new layout, since no hot path changed. The 68030 is unchanged in play. The stack's peak rises by 944 bytes, still 2.6 KB under the 16 KB asked for: probably Hana-fubuki's open, which now inlines its helpers built for size and holds the head of `loader.hhl` and the list of its reads. From the floppies the code starts 1.3–1.6 s earlier, but the loader opens later, its sections read while the sound file is read: the picture comes 0.8 s later on the stock A1200 with the Kickstart and 2.4 s later with AROS, where main had no room for the loader and started on the washi card.

**Status, 20 December 2026: the compiler's code for the 68020**, branch `perf/amiga-llvm-020`, on `c4471d8`. After the hand-written assembler, the code llc writes for the game (`build/game/obj/game.s`). The target is the 68020 (`divu.l`, `muls.l` and the scaled indexes are there), but the backend wrote much of it as for the 68000, or worse. In the profile of the stock A1200 (Kickstart 3.1, 300 fields of the reference game) the single-register MOVEM reloads were 6.9 % of all the time, about 11 % of the work outside the wait for the vertical blank, at about 26 cycles each; with the spills, the copies between registers, `add #1-8` and `cmpi #0`, about a fifth of the work. Five patches to llc, 0009–0013 (`amiga/llvm-patches/README.md`), each with its lit test; all 183 backend tests pass. The Rust code is unchanged.

- **0009, ADDQ, SUBQ and TST.** The backend had none of them: 1 024 `add #1-8`, 706 `sub #1-8` and 1 349 `cmpi #0` in the game, none quick. A pointer stepped by 4 went to a data register and back, since ADD32di was preferred to LEA: copying a chain of copper words took 10 instructions a long.
- **0010, CMP.** Every comparison was a SUB, as X86 does it, and never went back to CMP: two live registers were compared with a MOVE to a scratch register and a SUB. A CMP leaves X alone, which ADDX and SUBX read: the low half of a 64-bit comparison keeps its SUB. A first version missed this and compared 64-bit numbers with a CMP before the SUBX; the lit test of the patch now has that case.
- **0011, CMPA.** A comparison of two registers wanted a data register on the right: the pointer compared with the end of its loop went to a data register each turn.
- **0012, MOVE instead of MOVEM.** Spills and reloads are MOVEM, which keeps the flags, and every one of one register stayed a MOVEM.L: 4 129 reloads and 2 511 spills. A pass after the collapser makes them MOVE.L where every path writes the flags before reading them, and always for a reload into an address register. A first version asked the block's liveness, which takes MOVEA, ADDA and LEA as writing the flags: it put a MOVE between a comparison and its branch, and the bench hung. Now 828 reloads and 592 spills are left, mostly words, which are left alone.
- **0013, remainders.** `%` of 32 bits called `__umodsi3` or `__modsi3`, which divide bit by bit, 30 calls in the game, also for `% 6`: from the 68020 it is now DIVU.L or DIVS.L, a multiplication and a subtraction.
- **Left out:** `dbra` loops and `(An)+`, which the backend does not form, and the 16-bit MOVEMs: larger patches. The 64-bit helpers are only in the loader and in the date, the `memcpy` and `memset` calls only for the system's argument blocks: none in a hot path. No Rust change was needed after the patches: with them `copy_chain` and the petals' loops are what one would write by hand.

The bench, on the stock A1200 with AROS and interrupts off, timed with the CIA TOD in lines of 64 µs, the same functions as the game (`hirahira_amiga` as a library): the reference game run in memory, 8 × 150 fields of 16 petals (tick, layout, chain), and 500 copper chains of 1 021 words. Since the 256-byte instruction cache makes the times move with the layout of the code, each build is measured three times, with the functions aligned to 2, 4 and as llc puts them; the average:

| | reference game | petals | 500 chains |
| --- | --- | --- | --- |
| main | 151 325 | 112 881 | about 12 580 |
| + ADDQ, SUBQ, TST | 143 834 (−4.9 %) | 104 712 | about 9 210 |
| + CMP | 142 554 (−0.9 %) | 102 765 | about 8 040 |
| + MOVE for MOVEM | 138 335 (−3.0 %) | 99 873 | about 8 040 |
| + CMPA | 136 653 (−1.2 %) | 101 365 | about 8 050 |
| + remainders | 135 046 (−1.2 %) | 100 745 | about 8 050 |
| the five patches as they are | 135 501 (−10.5 %) | 98 753 (−12.5 %) | about 8 050 (−36 %) |

Every build gave `8007f19c`. The last row is the patches with the corrections of 0010 and 0012 above and CMPA below the immediate comparisons.

The reference game, in Copperline from a hard disk with both disks' files, main `c4471d8` → this branch:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields, pair late | 382, 0 → 120, 0 | 390, 0 → 123, 0 | 0, 0 → 0, 0 | 0, 0 → 0, 0 |
| bloom, skipped fields | 643 → 507 | 645 → 508 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 375 → 227 | 373 → 225 | 0 → 0 | 0 → 0 |
| season change, skipped fields, pair late | 1 049, 0 → 946, 0 | 1 066, 1 → 975, 3 | 86, 0 → 82, 0 | 86, 0 → 82, 0 |
| calm, round that draws, above 19 ms | 7.6 → 2.0 % | 7.7 → 2.2 % | 0 → 0 % | 0 → 0 % |
| calm, the round's work, average | 11.78 → 10.95 ms | 11.81 → 10.96 ms | 3.11 → 2.89 ms | 3.14 → 2.92 ms |
| painting unpacked and converted, average of 21 | 2.12 → 2.08 s | 2.12 → 2.09 s | 0.88 → 0.87 s | 0.88 → 0.87 s |
| season change, from the fade out to the fade in, average of 20 | 8.02 → 6.90 s | 8.07 → 6.98 s | 2.64 → 2.45 s | 2.63 → 2.44 s |
| the first painting shown, from the start | 11.88 → 10.54 s | 13.96 → 12.44 s | 4.49 → 4.23 s | 4.76 → 4.54 s |
| free Chip RAM with the screen | 425 560 → 451 368 | 235 608 → 261 416 | 1 277 840 → 1 277 840 | 1 274 808 → 1 274 808 |

The executable is 25 956 bytes smaller unpacked, 355 852 → 329 896, and 4 032 smaller crunched, 167 928 → 163 896; on the stock A1200 the Chip RAM it frees is the 25 808 more seen above. With AROS the season change has 3 late pairs against 1. The machine verifier cannot be run over the whole game: it stops already with main's llc on a MOVEM.W of a byte register in compiler-builtins and in `seal`; the lit tests run with it. CI builds llc again once, for the new patches.

After the Chip RAM work (#72) the branch moved onto `09e3b5e` and the game was built again with these patches. Stock A1200 with the Kickstart, #72's measures of its own main → this branch: calm 364 → 123 skipped fields, bloom 635 → 509, petals 372 → 223, season change 1 051 → 950, the drawing round of the calm above 19 ms 7.5 → 2.2 %; the season change takes 6.57 s, the first painting comes at 10.26 s. With AROS 123, 508, 229 and 973, with 3 late pairs in the change; on the 68030 the change skips 82 fields, as before the rebase. The fingerprint is `8007f19c` on all four machines. The executable is 279 408 bytes unpacked instead of 304 412 and 138 600 crunched instead of 142 380; in play on the stock A1200 with the Kickstart 412 400 bytes of Chip RAM are free instead of 387 496. The stack's high-water mark is 13 488 bytes with the Kickstart and 13 792 with AROS, out of 16 384.

**Status, 21 December 2026: the service ema on the stock A1200 from the floppy**, branch `fix/amiga-service-ema-stock`, on `bbfdf73` (ADR 0035, amended). From the floppies the tablet opened only at the season change. The words were read at D with a second handle of the file, and that waited 6–12 s behind the next season's read. Before the llc of #73 a band of rows dearer than the time the calm leaves never fitted again either. Now the loader reads the words once after the first painting, between two pieces of the next season, and keeps them (7 958 bytes, from the top of the free memory). A band that does not fit is forgotten by an eighth at each loop it waits. D in the calm puts the page on the screen in 0.5–0.7 s on the stock A1200 instead of 12–13 s, and in under 0.1 s on the 68030 instead of 6 s. The theme and the first picture come as in main. Closed, the fingerprint is `8007f19c` on the four machines, and the skipped fields move by at most 6 against main, both ways. With the loader open, 8.6 KB less Chip RAM is free on the stock A1200: the words and their code. Open, the stock A1200 skips more fields than before, as the tablet keeps drawing its values.

**Status, 21 December 2026: the stack, the question's card and the floppy**, branch `perf/amiga-memory-2`, on `15e3e0c`, built with llc's patches 0001–0013:

- **The 944 bytes** of the stack came from `CanvasMemory::new`, inlined into `hirahira_main` once built for size: the values it writes stayed in that frame under the whole game. It is now out of line, as is `Display::open`; `play` uses the display where `Display::open` wrote it, in its `Result`, instead of moving its kilobyte out; Hana-fubuki's season, storm and copper layout are filled in place (`Season::read`, `Storm::reset`, `build_into`). From the prologues, `hirahira_main` 2 956 and `play` 3 572 bytes become 2 196 with `play` inside, `Fubuki::open` 4 908 becomes 2 268. The peak of the reference game goes from 13 784 to 7 960 bytes with AROS and from 13 480 to 7 654 with the Kickstart.
- **The stack asked for** is 12 KB instead of 16 (`Stack 12288` on the disk, in the message and on the website): the deepest paths, `prepare_pair` in play, `Display::open` with the system's `OpenScreen` at the start and `paint` at the change, are all in the reference game, and the service ema and the question add a few hundred bytes; 4 KB are left as margin for the system's calls. On the stock A1200 the stack is in Chip RAM: 4 KB more there.
- **The painting under the card of the question** is kept only while the card is shown: Q takes 8 640 bytes with the system, as the service ema does, and copies the card's rectangle from the planes on screen; they are given back once the card has gone from both buffers. The 11 520 bytes kept for the whole game, in Chip RAM on the stock A1200, are free.
- **The floppy.** The seasons started 25 151 bytes into `HiraHira.dat`, after the loader's file, off the filesystem's 512-byte blocks: with Kickstart 3.1 their reads went through the filesystem's buffers and the first season took about 2 s longer. The Makefile pads before each season to a block (1 293 bytes), and the picture comes earlier than on main.

The executable is 1 216 bytes larger unpacked, 280 116 → 281 332. Main `15e3e0c` → this branch, the reference game with `DEMO` from a hard disk:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| stack used | 13 480 of 16 384 → 7 654 of 12 288 | 13 784 of 16 384 → 7 960 of 12 288 | 13 480 → 7 654 | 13 784 → 7 960 |
| free Chip RAM in play | 403 784 → 418 232 | 213 688 → 228 136 | 1 213 392 → 1 213 392 | 1 210 296 → 1 210 296 |
| largest block in play | 396 256 → 398 936 | 153 320 → 163 216 | 1 211 016 → 1 211 016 | 1 208 272 → 1 208 272 |
| free Chip RAM with the loader open | 351 000 → 365 448 | 153 744 → 168 192 | 1 135 520 → 1 135 520 | 1 128 176 → 1 128 176 |
| calm, skipped fields | 121 → 123 | 128 → 131 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 506 → 510 | 510 → 507 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 229 → 224 | 230 → 227 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 946 → 947 | 964 → 967 | 82 → 82 | 82 → 82 |

With Q, N and then D during the game the peak is the same; with the card shown 8 648 bytes of Chip RAM fewer, until it has gone. The four phases together skip 1 802 → 1 804 fields with the Kickstart and 1 832 → 1 832 with AROS: the bloom and the petals with the Kickstart move by 4 and 5 in opposite directions. Copperline is deterministic, the same build gives the same counts; on `bbfdf73` the same commits moved 8 fields from the petals to the calm with AROS, neither from the stack (the same with 16 KB) nor from the blocks of `HiraHira.dat`: the layout of the code, as the 16–18 fields of the first round.

From the floppies, both disks, the picture shown, main `15e3e0c` → this branch: stock A1200 with the Kickstart 35.2 → 33.3 s, 68030 with the Kickstart 28.1 → 26.3 s, stock A1200 with AROS 36.9 → 36.7 s, 68030 with AROS 26.9 → 26.9 s; before the first round (`c4471d8`) 35.7, 27.6, 36.0 and 27.6 s, when the stock A1200 with AROS had no room for the loader and painted alone. The sounds still start first, and the service ema still opens from the floppy on the stock A1200 (177 968 bytes of Chip RAM free with it, 163 520 on main). Free Chip RAM in play from the floppies on the stock A1200: 407 424 → 421 872 with the Kickstart, 194 408 → 208 856 with AROS.

Not tried: the question with the service ema open, and the 12 KB on a real machine with its own resident commands and patches; with less than 12 KB the game says so and stops, as before.

**Status, 21 December 2026: the flower sheet packed**, branch `perf/amiga-memory-3`, on `cb1bf44`, built with llc's patches 0001–0013. The season's flower sheet was kept chunky, 7 × 6 cells of 40 × 40, 67 200 bytes in Chip RAM on the stock A1200; the field images, the colour counts of the capture and the pair's merged bank read it. The steps, one commit each:

1. **The cells from the assets.** `hirahira-assets amiga` also writes `blossoms-<season>.hhc` (`Sheet::cells`, `drawn_cells`): the 37 cells the game draws, the six frames of each place and the frost, each on a palette of its own of 16 sheet indices and in nibbles, 816 bytes a cell. The colour choice keeps every cell within 15 colours and the transparent one (`fit_cells`: the rarest colour takes the nearest of the others in Oklab); the cells of today's masters already fit, and every other asset comes out the same byte for byte. Compressed, the cells take 39 450 bytes for the four seasons against the sheets' 45 692; the `.hhs` stays, the readable sheet of the tools and the tests.
2. **The sheet packed in the game.** `HiraHira.dat` carries the `.hhc` instead of the `.hhs`, and the game unpacks them straight into a block of 30 192 bytes (`packed.rs`); a cell is read through its palette, the field images a row at a time. Packing the chunky sheet in the game instead, tried first, cost about 130 ms at every season change on the stock A1200, and with the time shifted the calm skipped 9–15 fields more.
3. **The masks of the blown flowers.** The seven images of the flowers blown away by the bloom have the shape of the open flower of their place and of the frost: they use those masks, 10 080 bytes of planar Chip RAM less, on the 68030 too.
4. **The merged bank's cell** is read a byte at a time, two pixels, in one loop.

The measures, in Copperline from a hard disk, the reference game of 900 s with `DEMO`, main `cb1bf44` → this branch:

| | stock A1200, Kickstart 3.1 | stock A1200, AROS | 68030, Kickstart 3.1 | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| free Chip RAM in play | 418 232 → 465 848 | 228 136 → 275 752 | 1 213 392 → 1 223 472 | 1 210 296 → 1 220 376 |
| largest block in play | 398 936 → 453 368 | 163 216 → 210 912 | | |
| free Chip RAM with the loader open | 365 448 → 413 064 | 168 192 → 215 808 | 1 135 520 → 1 145 600 | 1 128 176 → 1 138 256 |
| picture shown | 9 312 → 8 991 ms | 11 317 → 11 036 ms | 3 831 → 3 731 ms | 4 123 → 4 003 ms |
| calm, skipped fields | 123 → 127 | 131 → 140 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 510 → 508 | 507 → 509 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 224 → 225 | 227 → 227 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 947 → 948 | 967 → 963 | 82 → 82 | 82 → 82 |

The executable grows by 1 280 bytes unpacked (281 332 → 282 612) and `HiraHira.dat` shrinks by 6 110 (672 193 → 666 083); the largest season block by 1 686. With AROS the season change has 4 late pairs, 3 in main. Each season change ends about 200 ms sooner, 30 KB to unpack instead of 67, so the game drifts against the reads of the disks and the clock: 2.1 s by the tenth change. That drift alone moves the skipped fields: the same code with the cells unpacked twice, as long as before, gave 127 and 134 in the calm and 232 and 233 in the petals. The calm stays a few fields above main with both, and with every function aligned to 4 bytes (`-align-all-functions=2`, only to measure: 127 and 130 against 117 and 121 for main aligned the same way); the sprites' average in the calm is about 15 µs more per field, 3 860 → 3 865 and 3 845 → 3 862 µs. Not found where.

From the floppies, both disks, the picture shown: stock A1200 with the Kickstart 33.3 → 32.9 s, with AROS 36.7 → 35.6 s, 68030 with the Kickstart 26.3 → 25.9 s, with AROS 26.9 → 26.1 s; the theme starts as before with the Kickstart and 0.3 s later with AROS (15.3 → 15.5 s on the stock A1200, 11.4 → 11.6 s on the 68030). Free Chip RAM in play from the floppies on the stock A1200: 421 872 → 469 488 with the Kickstart, 208 856 → 256 472 with AROS.

**What else is in Chip RAM** on the stock A1200, biggest first, and why it stays: the two screen buffers, 640 × 512 in 6 planes, about 491 KB, the double buffer; the executable, about 283 KB, as there is no other RAM; the season block, 169 544 bytes, the largest season read while the game plays (reading it only at the change would cost the floppy's 6–7 s at every change); the painting under the field in planes, 103 680 bytes, which the blitter copies back under the flowers; the sway frames, 64 512 bytes, only with disk 2; the Canvas, 48 520 bytes, and the season's sprite frames, read by the DMA; the field images, now 47 520 bytes. Still to try: the landing squares' solid colours, 8 640 bytes, drawn with the blitter's constant data instead of an image, at the cost of one blit per plane in the field's loop.

**Status, 21 December 2026: the CPU of the bloom and of the season change**, branch `perf/amiga-cpu-bloom`, on `f6d0b4e`, built with llc's patches 0001–0013. Where the stock A1200's time goes, with Kickstart 3.1, from Copperline's profiler over 6 000 frames of the reference game (the moment written into `SERPER` by a build for measuring only, the PCs sampled by function): in the bloom's frames that ran past the field, the field image of each kind of flower blown away, built a pixel at a time, about 2.4 fields an image; in the season change, besides unpacking the painting (5.8 M colour clocks) and converting it (2.2 M), the 13 field images (2.1 M), the veil's colours taken pixel by pixel (1.1 M), the landing squares' solid colours with two divisions a byte (0.5 M), the colour counts of the cells (0.9 M) and, at every step of the fades, `load_colours` (about 115 k). The steps, one commit each:

1. **The field images a line at a time** (`Cookie::line`): the cell's palette carries the colour and `OPAQUE`, and one conversion of 16 pixels gives the planes and, as plane 6, the mask. The same images byte for byte.
2. **The landing squares** a line of a plane at a time, without divisions.
3. **The colour counts** a byte at a time, then into the two slots of the byte; the open flower counted once.
4. **The veil** a band at a time: the pixels counted by value, each value's colour taken once for the band.
5. **The fades' colours**: the breathing light's table read a set at a time, the system palette filled without a multiply; `load_colours` about 115 → 68 k colour clocks.
6. **The bloom's images** of the flowers blown away half at a time, 20 lines a frame.

The measures, in Copperline from a hard disk, the reference game of 900 s with `DEMO`, main `f6d0b4e` → this branch:

| | stock A1200, Kickstart 3.1 | stock A1200, AROS | 68030, Kickstart 3.1 | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| bloom, skipped fields | 508 → 353 | 509 → 355 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 948 → 947 | 963 → 965 | 82 → 82 | 82 → 82 |
| calm, skipped fields | 127 → 128 | 140 → 142 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 225 → 231 | 227 → 229 | 0 → 0 | 0 → 0 |
| work of a season change, loader open to work done | 3 721 → 3 044 ms | 3 733 → 3 056 ms | | |
| fade in | 910 → 853 ms | 890 → 843 ms | | |
| unpacking and converting a painting | 2 071 → 1 887 ms | 2 079 → 1 894 ms | 864 → 819 ms | 863 → 819 ms |
| picture shown | 8 991 → 8 190 ms | 11 036 → 10 234 ms | 3 731 → 3 610 ms | 4 003 → 3 883 ms |
| free Chip RAM in play | 465 848 → 463 440 | 275 752 → 273 344 | 1 223 472 → 1 223 472 | 1 220 376 → 1 220 376 |

The season change's skipped fields hardly move although its work is 0.68 s shorter: the work is one loop, and a loop counts at most two skipped fields (`Frames::MAX`); the loops of the fades last five to seven fields on the stock A1200, between `load_colours`, the program's colours, the whole copper list rewritten and the petals' chains prepared twice, and the count stops at two for them too. Shortening them below three fields is still to try. The petals skip 6 fields more with Kickstart 3.1 although their loop costs the same, 13 796 → 13 819 µs on average, with the sprites at 6 876 → 6 880: a few loops near the field's edge fall on the other side. Padded to main's times at the start and after the work of every change, a build for measuring only gave the same 231, and 133 in the calm. The executable grows by 2 408 bytes, which in Chip RAM is the RAM lost: 568 of them the field images' lines, 648 the fades' colours, 480 the counts. The prepared petals, about a quarter of the bloom's CPU, are the next cost: their chains are shifted and masked word by word in Rust.

**Status, 21 December 2026: the compiler's code for the 68020, second round**, branch `perf/amiga-llvm-020-2`, on `f6d0b4e`. More of what llc writes for the game, after 0009–0013: eight patches, 0014–0021 (`amiga/llvm-patches/README.md`), each with its lit test, each failing with the llc of main and passing with its patch; all 193 backend tests pass. The Rust code is unchanged. In `build/game/obj/game.s`, main → this branch, the lines of code 65 033 → 60 643, the single-register MOVEMs and the multi-register ones of the prologues 1 896 → 711, the CCR saves around a copy 380 → 118, `and.l #255` and `#65535` 1 885 → 514, `add.l #-1..-8` 56 → 3.

- **0014, the displacement.** An offset beyond 8 bits beside a register that was a constant became an index: `move.l #10672,%d1` and `(0,%a2,%d1)`, 1 668 times. Now `(10672,%a2)`. The first version refused the indexed form outright and llc stopped with `Cannot select` where the displacement form does not fit either: now only when the displacement form takes the address.
- **0015, MOVEQ #0.** A widening after register allocation was a move and `and.l #255` or `#65535`; now `moveq #0` and the move of the byte or the word, also before a load, except into the source itself or into a register the address reads.
- **0016, MOVE.W instead of MOVEM.W.** 0012 had left the word spills and reloads alone: 1 118 MOVEM.W. They are MOVE.W where the flags are dead, a byte register's too.
- **0017, the copy before the compare.** 0001 saved CCR on the stack around a copy between a compare and its branch, 384 times, many in loops; the copy now goes before the compare when nothing in between touches its registers: 142 saves left.
- **0018, constants rematerialised.** A constant was not recomputed but kept in a register across a loop or spilled and reloaded: one-register stores to the stack frame 4 060 → 3 826 and loads 4 349 → 3 951, arguments included. Between a compare and its branch the constant goes before the compare, or keeps CCR as 0001 does; a first version without the move before the compare saved CCR 256 times and was dropped.
- **0019, SUBQ for an add of −1..−8 whose flags are read only for Z and N**: a loop counted down to zero was `add.l #-1` and `bne`.
- **0020, SWAP and CLR.W.** The backend had neither: a shift by 16 was `moveq #16` and a shift by register, which holds a register for the count; in the hottest loop of the petals six shifts by a register that held 16. Now SWAP and CLR.W, SWAP and EXT.L, for 17–24 the same and a shift by the rest.
- **0021, LEA for a pointer.** An add of a constant above 8 wanted a data register: `move.l %a1,%d0`, `add.l #32,%d0`, `move.l %d0,%a1` at each step of a loop, 198 times. Now LEA (d16,An),An or ADDA.L.
- **Left out:** the scaled index, `(d8,An,Xn*4)`: the backend's indexed operand has no scale, and adding one touches every addressing pattern. DBRA: it counts a word, and the loop counters are longs that llc cannot prove below 65 536. `(An)+`: the backend does not form it, and only 16 places in the game have a load or store followed by the step of its pointer. BFEXTU and BFINS: not tried; the hot loops read and write whole words.

The reference game, in Copperline from a hard disk, `DEMO`, skipped fields in the calm, the bloom, the petals and the season change, after each patch (stock A1200; Copperline is deterministic, so each line is one run):

| | stock, Kickstart 3.1 | stock, AROS | unpacked / crunched bytes |
| --- | --- | --- | --- |
| main `f6d0b4e` | 127, 508, 225, 948 | 140, 509, 227, 963 | 282 612 / 139 444 |
| + 0014 displacement | 111, 499, 201, 931 | 115, 497, 199, 958 | 268 320 / 135 564 |
| + 0015 MOVEQ #0 | 95, 481, 180, 927 | 113, 483, 180, 945 | 262 764 / 135 052 |
| + 0016 MOVE.W | 94, 479, 169, 923 | 103, 481, 172, 940 | 260 584 / 135 020 |
| + 0017 copy before the compare | 85, 474, 165, 914 | 109, 474, 165, 937 | 259 856 / 134 900 |
| + 0018 constants | 85, 475, 150, 924 | 101, 479, 159, 940 | 257 864 / 132 764 |
| + 0019 SUBQ for Z and N | 84, 474, 158, 918 | 97, 476, 152, 945 | 257 616 / 132 704 |
| + 0020 SWAP | 80, 463, 146, 908 | 100, 462, 142, 926 | 257 484 / 132 456 |
| + 0021 LEA | 85, 460, 131, 904 | 95, 461, 133, 926 | 254 460 / 131 448 |
| the eight patches, as they are | 81, 458, 129, 900 | 95, 459, 127, 916 | 254 384 / 131 404 |

The last line is 0020 with the widened word shifted by 16 without its widening, found after the 0021 run. A single step moves a phase by up to 10 fields on one ROM, both ways, while the other ROM moves the other way: 0017 in the calm with AROS (+6, −9 with the Kickstart), 0018 in the season change with the Kickstart (+10; +3 with AROS), 0019 in the petals with the Kickstart (+8, −7 with AROS), 0021 in the calm with the Kickstart (+5, −5 with AROS). The plan already saw this drift with the same code ("the flower sheet packed": 127 and 134 in the calm); summed over the two ROMs no step makes a phase worse by more than 3 fields a ROM except 0018 in the season change, +6.5, which 0019–0021 take back. All eight stay.

Main → the eight patches:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields | 127 → 81 | 140 → 95 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 508 → 458 | 509 → 459 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 225 → 129 | 227 → 127 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 948 → 900 | 963 → 916 | 82 → 82 | 82 → 82 |
| calm, round that draws, above 19 ms | 2.4 → 1.0 % | 2.3 → 1.2 % | 0 → 0 % | 0 → 0 % |
| calm, the round's work, average | 10.97 → 10.38 ms | 11.00 → 10.40 ms | 2.89 → 2.71 ms | 2.91 → 2.74 ms |
| season change, from the fade out to the fade in, average of 20 | 6.28 → 6.09 s | 6.34 → 6.12 s | 2.30 → 2.28 s | 2.29 → 2.28 s |
| the first painting shown, from the start | 8.99 → 8.71 s | 11.04 → 10.73 s | 3.73 → 3.69 s | 4.00 → 3.96 s |
| free Chip RAM in play | 465 848 → 494 072 | 275 752 → 303 976 | 1 223 472 → 1 223 472 | 1 220 376 → 1 220 376 |

The executable is 28 228 bytes smaller unpacked, 282 612 → 254 384, and 8 040 smaller crunched, 139 444 → 131 404: on the stock A1200, 28 224 bytes more of Chip RAM free in play. The stack's high-water mark is 6 736 bytes with the Kickstart and 7 920 with AROS, 6 776 and 7 960 in main. The painting unpacked and converted takes as long as before, 2.07 s on the stock A1200: it is the hand-written decoder. The profile of the stock A1200 with the Kickstart, 1 800 fields from the 600th, with 0014–0018: `wait_field` 30.2 % of the time (28 % in main), `prepare_petals` 8.6, `prepare_pair` 5.9, `run_fields` 5.6, `hirahira_unpack` 5.2, `place_banks` 5.1, `draw` 4.2. The hottest loop of `prepare_petals`, which shifts the petals' masks into place, is what 0020 and 0021 shorten: it held a register for `moveq #16`, shifted six times by it, reloaded the variable shift from the stack three times a turn for want of registers, and stepped its pointer through a data register.

After the CPU work of the bloom and the season change (#82) the branch moved onto `aa4978b` and the game was built again with these patches. Main `aa4978b`, built with llc's patches 0001–0013 → this branch:

| | stock, Kickstart | stock, AROS | 68030, Kickstart | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| calm, skipped fields | 128 → 83 | 142 → 92 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 353 → 282 | 355 → 280 | 0 → 0 | 0 → 0 |
| petals, skipped fields | 231 → 137 | 229 → 135 | 0 → 0 | 0 → 0 |
| season change, skipped fields | 947 → 901 | 965 → 928 | 82 → 82 | 82 → 82 |
| calm, round that draws, above 19 ms | 2.2 → 1.0 % | 2.5 → 1.2 % | 0 → 0 % | 0 → 0 % |
| calm, the round's work, average | 10.98 → 10.39 ms | 10.99 → 10.41 ms | 2.89 → 2.71 ms | 2.91 → 2.74 ms |
| season change, from the fade out to the fade in, average of 20 | 5.55 → 5.24 s | 5.59 → 5.27 s | 2.16 → 2.14 s | 2.15 → 2.13 s |
| the first painting shown, from the start | 8.19 → 7.89 s | 10.23 → 9.79 s | 3.61 → 3.55 s | 3.88 → 3.84 s |
| free Chip RAM in play | 463 440 → 491 936 | 273 344 → 301 840 | 1 223 472 → 1 223 472 | 1 220 376 → 1 220 376 |

The executable is 28 508 bytes smaller unpacked, 285 048 → 256 540, and 7 988 smaller crunched, 140 564 → 132 576. The stack's high-water mark is 6 736 bytes with the Kickstart and 7 920 with AROS, 6 776 and 7 960 in main.

CI builds llc again once, for the new patches.

**Status, 21 December 2026: the fades of the season change and the petals in assembler**, branch `perf/amiga-cpu-change`, on `6ea667e`, built with llc's patches 0001–0021. A build for measuring only timed each loop of the season change with the EClock, on the stock A1200 with Kickstart 3.1 and llc's patches 0001–0013. On `aa4978b` the fades' loops that draw lasted 3.0–3.9 fields, not the five to seven written above: 290 of the 348 steps of the 20 changes. The petals' chains were prepared twice in only one loop of the whole game. Of a step, `load_colours` took about 1.9 fields with the program's colours, the whole list written again 0.5, and the sprites 0.5. LLVM's colour loop took more than 300 bytes, past the 68020's 256 of cache with the code in Chip RAM. A loop counts at most two skipped fields (`Frames::MAX`), so a step only skips fewer when it lasts under three fields. The steps, one commit each:

1. **The colours of a fade in assembler** (`hirahira_light` in `call.s`): a whole painting set, the bloom, the sprite banks and each flower bank go through the light at once, into the instructions noted when the program was built (`Program::light_set`, `Program::light_screen`). On the Mac the same work in Rust is the oracle of the tests. `Instruction` is `repr(u8)`, with the value of a `MOVE` at byte 4 of 6.
2. **Only the colour words of the list**: the program counts its shape (`Program::shape`, changed by `rebuild` and `widen_sprites`). In a list written with the same shape, the assembler writes each colour's two values as it writes them into the program (`Display::colour_words`, `Recolour::Written`). A list of another shape is written whole, as before.
3. **The petals' rows in assembler** (`hirahira_petal`): a long word per plane, shifted and masked. `put_rows` stays in Rust on the Mac.
4. **The living colours as the table keeps them** (`living::words`, `Group::Packed`): the assembler takes the components out itself. The system palette puts only its first 64 colours through the light, and black once for the other 192.

A build for checking only compared the assembler with the Rust at every step of the reference game, on the stock A1200 with both ROMs and llc's patches 0001–0013. It checked the program's colours against the light computed in Rust, the list against the whole program, and every petal's rows: 0 differences. 346 and 348 of the 349 steps of colours were written into the list's words.

The measures, in Copperline from a hard disk, the reference game of 900 s with `DEMO`, main `6ea667e` → this branch, both built with llc's patches 0001–0021:

| | stock A1200, Kickstart 3.1 | stock A1200, AROS | 68030, Kickstart 3.1 | 68030, AROS |
| --- | --- | --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| season change, skipped fields | 901 → 834 | 928 → 848 | 82 → 80 | 82 → 80 |
| fade out, average of 20 | 1 030 → 753 ms | 1 032 → 766 ms | 333 → 331 ms | 333 → 331 ms |
| fade in | 798 → 658 ms | 771 → 656 ms | 361 → 360 ms | 360 → 360 ms |
| season change, fade out to faded in | 5 244 → 4 792 ms | 5 270 → 4 850 ms | 2 135 → 2 132 ms | 2 134 → 2 132 ms |
| petals, skipped fields | 137 → 112 | 135 → 114 | 0 → 0 | 0 → 0 |
| bloom, skipped fields | 282 → 256 | 280 → 262 | 0 → 0 | 0 → 0 |
| calm, skipped fields | 83 → 80 | 92 → 82 | 0 → 0 | 0 → 0 |
| free Chip RAM in play | 491 936 → 491 368 | 301 840 → 301 272 | 1 223 472 → 1 223 472 | 1 220 376 → 1 220 376 |
| stack used | 6 736 → 6 768 | 7 920 → 7 952 | 6 736 → 6 768 | 7 920 → 7 952 |

With the four steps and llc's patches 0001–0013, the same measuring build found 117 of the fades' drawing loops lasting one to two fields, 237 two to three, and 25 three or more. A step's colours take about 1.0 field, 0.7 of it the assembler's 424 colours. The calm moved between 64 and 83 with the Kickstart and between 77 and 92 with AROS from one commit to the next, though its own code did not change. As in the rounds before, that is the layout. The executable grows by 644 bytes unpacked, 256 540 → 257 184, and by 148 crunched, 132 576 → 132 724. On the stock A1200 that costs 568 bytes of Chip RAM in play.

Next, in the fades:

- a table of the light per channel, built once per step, instead of three multiplications per colour;
- the light of the system palette in assembler;
- the sprites, half a field in every loop of the change.

**Status, 22 December 2026: the petals drawn straight into their chain**, issue #86. A build for measuring only timed the building of the petals' chain on the stock A1200 with AROS: 4.2 ms a field in the bloom and 3.6 ms with the petals alone, for 8 petals on average; 28 % and 30 % of the CPU of those moments, 4 % of the season change. The petals went into an image of both fields, and the chain copied one row in two of it: now only the rows of the field are drawn, straight into the chain, the same word for word. 3.5 ms and 2.9 ms, and no assembler more.

| reference game, stock A1200, AROS | before | after |
| --- | --- | --- |
| calm, skipped fields | 81 | 75 |
| bloom, skipped fields | 261 | 235 |
| petals, skipped fields | 111 | 80 |
| season change, skipped fields | 827 | 806 |
| free Chip RAM in play | 302 952 | 308 952 |

With the chain built only one field in sixteen, near the most that any rewriting can give, the measuring build went from 280 to 182 skipped fields in the bloom, from 140 to 36 with the petals and from 875 to 715 in the change.

The petals' chains in assembler, beyond the rows, were not started.

**Status, 2 January 2027: the paintings in Huffman codes**, branch `perf/amiga-painting-huffman`, on `70fa9d0a`. In a painting's LZ a token takes a byte but has 6.3 bits of information, and a literal 5: both are now in codes of at most 11 bits, read with one look at a table (`coded.rs`, `coded.s`); distances and lengths, nearly random, stay as they were. The encoder chooses the sequences again with the costs of the codes, four times. The tables, 8 KB, are at the end of the black buffer in which the painting is unpacked, and take no memory. The loop over the sequences is 252 bytes: at 270, past the 68020's cache, a painting cost 0.09 s more.

Measured in Copperline with AROS, both built with llc r2; the start from the floppy at its true speed, the rest the reference game with `DEMO` from a folder of the Mac, averages of its 20 changes:

| | stock A1200 | 68030 |
| --- | --- | --- |
| fingerprint | `8007f19c` → `8007f19c` | `8007f19c` → `8007f19c` |
| the first season read, from power-on | 28.26 → 27.79 s | 24.00 → 23.54 s |
| unpacking and converting a painting | 2 320 → 2 409 ms | 777 → 829 ms |
| season change, fade out to faded in | 6 692 → 6 765 ms | 2 138 → 2 192 ms |
| skipped fields, whole game | 1 175 → 1 167 | 80 → 80 |
| free Chip RAM in play | 330 704 → 344 584 | 1 200 688 → 1 200 688 |

The four gardens take 374 672 bytes instead of 432 138, and disk 1 keeps 123 KB free instead of 66. The title screen appears when it did: the season is read behind it.

Tried for the same paintings and left: the pixels already in planes, 34 % larger, 142 KB that disk 1 does not have; LZMA, 20 % smaller than the plain LZ but 11 times slower in assembler, 9 to 12 s a painting on the stock A1200.

**What remains**, besides steps 5–8:

- the corrected step 1: llc in CI and the two fingerprint gates;
- the 2 or 3 skipped fields of the calm on the 68030 at landing, since the squares are in the blitter: drawing the two new squares could be moved to the next round only in that round, but then they would not appear with the pair;
- the worst case below 20 ms on the 68030: compose the cells with less work per line (the m68k backend saves many registers on the stack), or move the flowers that fall after a bloom onto the free sprites as well; measure with the data cache on as SetPatch leaves it on a real Kickstart; then the confirmation in WinUAE;
- **on the hires screen** the calm without skips on the 68030 and the pair on time in the bloom and in the petals are there ("Kickstart 3.1 and our own buffer swap", above); what remains are the skips of the bloom, about 170 in a game, and the data cache to be measured on a real board;
- on the stock A1200, `FMODE` and `BLTPRI` measured on a real machine (in Copperline `BLTPRI` does not help), and the calm without skips: the average is 10 ms, but the round that draws still goes over 19 ms in about one case in seven, above all while a new pair enters the field ("The stock A1200, fifth round", above); with AROS about 30 late pairs in the season change, where the task wakes up late; fewer `ReadEClock` calls per field; the dual playfield, if the user chooses it;
- the painting change without the 0.44 s pause (0.9 s on the 68030, 2.2 s on the stock A1200, since 16 December 2026): the painting is now unpacked by lines, and the lines can be spread over the fields while the old one fades out; since ADR 0033 the washi card covers it on the stock A1200, and the change lasts as long as in main;
- the animations of step 5: the flowers that fall after a bloom, on sprites reused vertically or in the field if there are too many (the petals and the bloom with the palette are there, on the `feat/amiga-bloom` branch); at the end of the wave the discs in the tone of the veil stay for a few tenths of a second, until the cells are recomposed 4 at a time;
- on the stock A1200, the images of the pair: since the second disk the pair reads its frames where they are and a new image costs only the copper words, but the merged bank is still made in the moment and goes through a chain;
- the second disk on a real machine: `pr_WindowPtr` at −1 while looking for `HiraHiraExtra:`, a disk taken out of DF1: during play, and the speed of a real drive while DF0: reads the next season; then the frames of the resting flowers and the stems on the same disk ("Future design: the resting flowers and the stems on disk 2", above);
- the sprites with Kickstart 3.1: `HSTART` and `VSTART` are the same as with AROS and the sprites fall in the right place; still to try are `VideoControl` for the bank and `ChangeExtSpriteA`, to write less by hand, and whether with the Kickstart the `UCopList` holds the whole copper program without the jump (with AROS it does not, and the game must work with both);
- the per-flower banks: the mid-line switch in WinUAE and on a real machine (measured only in Copperline); the lines without a point, which keep the merged bank (removing the fallback would need wider cells, or narrower open flowers); the late pair after a skipped field on the 68030, since the plan is redone before the chains;
- the bare machine on a real A1200: the start from the Workbench (not tried: there is no Workbench disk in the tests), the keyboard's handshake with a real keyboard, the floppy at its true speed with disk 2, where the reads of a season take a good part of it and the game keeps the system meanwhile ("The bare machine", above);
- the cost of the sound on the stock A1200, an open item of ADR 0031, accepted with it: the calm skips 76 fields more than without with the Kickstart and 66 with AROS, against about 30 aimed at, the petals about 45 more and the season change about 100, and with AROS the change has 6 late pairs against 3 ("Status, 19 December 2026: the sound", above). What is left is mostly Paula's DMA in the lines the game draws, not the engine's time: ways to try are fewer channels playing in the calm (the ambience on the effects' channel only, or the pads held by one channel), lower rates for the pads where 1 % more blur is acceptable, and a real A1200 to see whether Copperline's Chip RAM timing is the real one;
- the service ema on the stock A1200: with it open, since it keeps drawing, the calm skips about 4.5 times the fields (ADR 0035); a cost per band rather than the dearest of late could start fewer bands that do not fit;
- the loader on the stock A1200: from the floppies the game's picture comes 4.1 s later than in main with the Kickstart and 5.9 s with AROS, of which about 1.5 s the larger executable, the sound file read first, 0.7 s opening the loader and 1.3 s its painting and fades; with AROS the season's read takes 2.2 s longer, not from the blitter (the same with no bobs), the task's priority (the same at −1) or the theme (the same without `HiraHira.snd`): perhaps the filesystem's buffers, with 34 KB of Chip RAM left while the loader is open. To be found, then measured on a real machine;
- the living colours (ADR 0037): their time on the stock A1200, 0.4 ms a field served instead of the 0.1 aimed at, most of it probably waiting for the bus, to be understood on a real machine;
- Chip RAM on the stock A1200 ("Chip RAM on the stock A1200", above): the loader's sections from the floppies read before the sound file, or in one read with the head, to win back its 0.8 s; the stack's peak, 944 bytes higher; still to try, the question's card and the painting under the ema (`Under`, 11.5 KB) allocated only while they are needed, and the landing squares' solid colours drawn without an image ("the flower sheet packed", above); the few fields more of the calm since the sheet is packed;
- menu, pause and settings (step 7).

## 11. Risks and open points

| Topic | Note |
| --- | --- |
| Minimum expansion | measured at step 4: a stock A1200 plays, at about 12 frames per second with the 20-pixel cells, 11 with the sprites, and with the right game time (section 10). On the hires screen the game is built for the 68020 and on the stock A1200 it opens the screen with about 100 KB of Chip RAM free; with the blitter the work of the calm is about 40 ms per field, twice the budget, and there the game runs slower than real time ("The blitter"). Optimisations are decided on the 68020 |
| Cost of drawing | on the hires screen the game runs at about 25 rounds per second instead of 50, with the field at 12.5 (section 10): the code of the m68k backend is slow with the data cache off; the c2p is already in assembler. Before, measured at step 4: with 8 bitplanes the blitter was not enough, and the CPU composed the field (section 4); on the hires screen with 6 interleaved planes the blitter does the cells and the ema, in parallel with the CPU (section 10, "The blitter"). Big blooms and the end-of-season wave stay above 20 ms, up to 40 ms with the 20-pixel cells |
| 160-colour paintings | to be approved: the previews of the four seasons were generated with the converter of step 2. On the hires screen the paintings have 32 colours per band with the copper: spring in Copperline is the same, pixel for pixel, as the converted painting, and nearly the same as the studio preview |
| 4-channel music | needs rearranging: 3 channels for the music and 1 for the effects |
| A second code base | there is none any more: with the choice of Rust the core is the same as on the other platforms |
| Rust on m68k | the nightly's LLVM backend gets things wrong; with our seven patches the probe and the game pass (section 8). The game found three new ones: more will come, and the fingerprint in Copperline is the gate. The patches have to be reapplied at every nightly |
| The AROS ROM | the reference is now Kickstart 3.1, and the game must work with both (section 10, "Kickstart 3.1 and our own buffer swap"). With AROS `ChangeScreenBuffer` cost 3 ms per field on the 68030 and 10 on the stock A1200, with the Kickstart it did not copy the `UCopList` again: the game now swaps buffers itself in the system's copper lists. Two behaviours seen with the AROS ROM and worked around in the game, perhaps no longer needed without `ChangeScreenBuffer` but not retried: the second buffer of the screen was born with a black copper list, and `LoadRGB32` changes only the list of the buffer shown. The palette is therefore loaded twice after the full steps of the fades. For the sprites, four more: `ChangeExtSpriteA` locks up the machine, `AllocSpriteDataA` gives neither data nor attached sprites, `VideoControl` does not apply the sprite bank, and `DxOffset` and `DyOffset` are zero; the sprites are therefore done with a `UCopList` and chains written by the game (section 4). With little Chip RAM `OpenScreen` and `AllocScreenBuffer` free the same block twice and the machine stops; the game now leaves enough memory. `FMODE` is not in the View's lists, but it is in those of the ViewPort's `DspIns` |
| The bare machine | the game takes the machine from the system in the calm (ADR 0030): the exit is written by hand, and a mistake there leaves the system without its interrupts or its keyboard. Every exit was tried in Copperline with both ROMs, including going back to the CLI and typing in it; the start from the Workbench and a real machine are still to be tried. `HiraHira SYSTEM` is the way back to system calls only |
| Copperline is young | born in June 2026: the important measures are confirmed in WinUAE |
| The ROM | to play with a real Kickstart you need a bought ROM, for example with Cloanto's Amiga Forever. Neither the ROM nor its path go into the repository: `make` takes it from the `KICKSTART` environment variable |

### The title screen, 26 December 2026

The koi pond (ADR 0039), `pond.rs` and `pond/screen.rs`, measured in Copperline with the AROS ROM:

| | stock A1200 | 68030 |
| --- | --- | --- |
| Chip RAM free with the pond open | about 800 KB | about 1.6 MB |
| fields skipped while it is still | 0 | 0 |
| the koi's chains, at most, in a field | 7 ms | 1.8 ms |

The water packed: 80 948 bytes at 640 × 512 with the error spread, 76 992 with an ordered dither, 52 995 without, 21 721 at 320 × 256 doubled, the one chosen. From the floppy the pond is there 20 s after the machine is turned on, of which 13 go before the game's first instruction; 32 s as long as its pictures were at the end of `HiraHira.dat`. The reference game, which skips the pond, is unchanged on both machines. Disk 1 has about 8 KB left. Still to be tried: a real mouse pointer in the way, on a real machine; Kickstart 3.1.

## 12. Checks and corrections against the approved plan

Checked on the web on 15 December 2026:

| Claim | Outcome |
| --- | --- |
| bebbo's `m68k-amigaos-gcc` | right. The repository moved from GitHub to Codeberg and to `franke.ms/git`; the image used contains the AmigaPorts build with GCC 16.2 |
| Rust: no AmigaOS target, experimental m68k backend, Hunk format | right: there is only `m68k-unknown-none-elf`, tier 3; the probe and the game found seven backend errors, six fixed by us |
| Frank Wille's ptplayer, public domain | right: version 6.4 of 26 June 2024 on Aminet, "released into the public domain", with a C header |
| vasm and vlink with a non-commercial licence | **corrected**: the November 2026 licence allows free use, forbids modified versions and training models; the sources can no longer be downloaded from the authors' site |
| vAmiga: A500 only, without AGA | **partly corrected**: it emulates the A500, A1000 and A2000, with OCS and ECS; no AGA |
| FS-UAE: little developed | **corrected**: it is active, with 3.2.35 stable and 5.0 in testing in December 2026 |
| WinUAE for accuracy, debugger and profiling | right; in addition, since 6.1.0 it runs natively on macOS for Apple Silicon |
| Amiberry for everyday use | replaced by Copperline at the user's suggestion; Amiberry is also available through Homebrew (`brew install --cask amiberry`, 8.5.0) |
| settings in `ENVARC:HiraHira.prefs` | **corrected**: they are read from `ENV:` and saved to `ENV:` and to `ENVARC:` |
| 6 ticks every 5 frames | right: 50 × 6 / 5 = 60 |
| reference game with seed 2026 and 20 000 ticks | right: it is the core's test `the_same_seed_and_buttons_replay_the_same_game`, with the buttons from the xorshift with seed 11 |
| field of 120×240 pixels with 20×20 cells | **corrected** on the `feat/amiga-hires` branch: 240×480 with 40×40 cells, on 640×512 interlaced. Right before: 6 columns × 12 visible rows, with the full-screen painting cropped to 4:3. For a few hours, with the whole 16:9 painting between the bands, the cells were 16×16 and the field 96×192 |
| WHDLoad at step 8 | removed: with system calls only it is not needed |
