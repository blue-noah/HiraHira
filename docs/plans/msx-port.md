# Plan: HiraHira on the MSX2++ (V9968)

The user's request of 20 December 2026 was a conversion of HiraHira for "MSX2++", "VDP 9978 or whatever it's called". The night's study looked at the targets and made a first proof of concept on the V9958. On 21 December 2026 the user decided: **the V9968 of HRA!'s MSX2++ is the only video target,** and after a comparison of two screens, **SCREEN 8 with its extended palette.** This plan records:

- those decisions;
- the comparison of the two screens, kept as the reason for the choice;
- the proof of concept on the V9968, with sprites of mode 3;
- what remains open.

ADR 0038 holds the decisions.

**In short.**

- **The target.** The V9968 is the V9958 with an extended mode:
  - 256 KB of VRAM per bank;
  - a palette of 256 entries from 32 768 colours;
  - **sprite mode 3:** 16 sprites per line and 15 colours per dot.

  It is built into the machine at port 98h or is a second VDP on a cartridge at port 88h. The machine has a Z80 at 3.58 MHz and runs at 50 and 60 Hz; the game is an ASCII16 MegaROM.
- **The screen is SCREEN 8 with the extended palette,** decided on 21 December 2026 after a comparison with SCREEN 11, YJK (section 4):
  - **Closer to the painting.** Even with only 141 of its 256 colours for the painting, SCREEN 8 was closer in all four seasons: ΔE 0.81–1.10 against 1.51–1.74 up close, and 0.38–0.52 against 0.67–0.74 from afar.
  - **No streaks.** It has none of the YJK streaks on the edges.
  - **Faster blossoms.** It draws a blossom in 2.0 ms instead of 3.8.
  - **The cost:** the painting shares the 256 entries with the sprites' colours.

  The palette then gave the blossoms more weight, so that they are no paler than the cells: their ΔE fell from about 3 to 1.9, for 0.1 more on the painting (section 4).
- **The sprites of mode 3 work.** The falling pair and eight petals are sprites with a colour of their own in every dot; moving them takes 1.8 ms a frame.
- **The emulator.** buppu3's fork of openMSX emulates the V9968; `msx/tools/openmsx-v9968.sh` builds it and makes the machines. The proof equals the converter's screen, pixel by pixel, at 60 and 50 Hz. On a V9958 the ROM shows its message and stops.
- **Still open:**
  - the search for groups, longer than a frame (section 8);
  - finding the V9968 at port 88h;
  - finding the Y8960 sound cartridge's slot (section 10).

![The proof on SCREEN 8 with the extended palette, V9968 in openMSX, 60 Hz](msx/poc-v9968-screen8.png)

## 1. Decisions

| # | Decision | State |
| --- | --- | --- |
| 1 | The V9968 is the only video target, built in (98h) or on a cartridge (88h, a second VDP) | decided, 21 December 2026 |
| 2 | At the start the extended registers are unlocked; if the chip does not become VDP ID 3, a message | decided; done in the proof |
| 3 | The screen: **SCREEN 8 with the extended palette**, after a comparison with SCREEN 11 (YJK and YAE) | decided, 21 December 2026 (section 4); done in the proof |
| 4 | The falling pair and the petals are sprites of mode 3 | decided; done in the proof (section 5) |
| 5 | The language | decided, 22 December 2026: Rust, with assembler for the hot loops (section 8); the proof is in C and assembler |
| 6 | The music on the OPLL, the effects on the PSG; a fallback on the PSG alone; the Y8960 as an optional enhancement | decided (section 10) |
| 7 | An ASCII16 MegaROM | decided |
| 8 | Both 50 and 60 Hz | decided; both checked |
| 9 | The field: the painting through the season's dark veil, as on the Amiga (washi paper until 23 December 2026) | decided |
| 10 | A Z80 at 3.58 MHz | decided |

## 2. What "MSX2++" means

The name has no specification of the MSX Association behind it. It is used for two things.

**1chipMSX, OCM-PLD and the "MSX++" machines.** These are FPGA machines running KdL's OCM-PLD firmware (3.9.2, June 2025): the 1chipMSX, the Zemmix Neo, the SX-1, the SM-X and others. They are MSX2+ machines with a V9958-compatible VDP and a Z80 at up to 8.06 MHz, without an extended VDP.

**HRA!'s MSX2++.** It is a what-if successor to the turbo R, on FPGA, led by Takayuki Hara with the support of Kazuhiko Nishi.

- **Its parts:** an "R80" CPU, 4 MB of RAM, the Y8960 sound chip and the **V9968** VDP.
- **Its status is unstable.** In March 2026 the project was announced as cancelled and Nishi asked people to stop using the name. It was rebooted by October 2026.
- **Where the V9968 exists:** as a Tang Nano 20K cartridge, as an RP2350 cartridge and in a MiSTer core.

**The Yamaha V9978** was announced in 1990 for the "MSX3" and never produced; without its compatibility with the older VDPs it became the **V9990** of the GFX9000 cartridge. HRA!'s roadmap reuses the name for a future FPGA chip.

So the concrete "MSX2++" with a new VDP is the V9968, and that is what the user chose.

## 3. The V9968

From the V9968 Technical Data Book (HRA!, `hra1129/V9968_Cartridge`, MIT; English edition, checked on 21 December 2026).

**Two modes.**

- **At reset it is a V9958:** compatible mode (V58 = 1 in R#21), 128 KB of VRAM, the V9958's 16-colour palette, VDP ID 2 in S#1.
- **R#20 and R#21 are locked at reset.** Port 4 (base + 4: 9Ch or 8Ch) unlocks them when written with bit 7 = 0. The same port also reads and clears the frame, line and command-end interrupt flags.
- **The extended mode, R#21 = 3Ah (V58 = 0).** The table addresses get A17, and R#14 four bits, so a bank is 256 KB. The bank registers R#28–R#30 reach the whole 4 MB. The new commands (`LRMM`, `LFMC`, `LFMM`) work, and S#1 says ID 3. Port 4 and the ID are how a program knows it has a V9968.

**R#20, the new mode bits:**

| Bit | Name | What it does |
| --- | --- | --- |
| 0 | HS | high-speed mode; its effect on the times is "to be confirmed" in the book |
| 1 | SVNS | sprites not moved by the vertical scroll |
| 2 | ILNS | line interrupt not moved by the vertical scroll |
| 3 | **SP3** | **sprite mode 3**, in every graphic screen |
| 4 | **EPAL** | **the extended palette** |
| 5 | FIL | flat interlace |
| 6 | CEIE | an interrupt at the end of a command |
| 7 | S16 | 16 sprites per line in modes 1 and 2 |

**The extended palette (EPAL = 1).**

- 256 entries of 5 bits per channel, written to port 2 as three bytes, red, green and blue, from the entry in R#16, which counts on to 255.
- On SCREEN 8 each byte becomes a palette index, so the screen has 256 colours of our choice.
- On SCREEN 10–12 the YJK colours are as on the V9958; the YAE palette pixels take entries 0–15, now in 5 bits.
- With EPAL = 0 SCREEN 8 keeps its fixed 3-3-2 colours, and its sprites the fixed 16 colours.

**Sprite mode 3 (SP3 = 1).**

- **64 sprites, 16 per line.** Each has 8 bytes of attributes:
  - Y and X of 10 bits;
  - the pattern's height, 16 to 128;
  - the size on the screen, scaled freely;
  - flips and translucency;
  - a **palette set** of 16 entries;
  - the pattern's tile.
- **A pattern has 4 bits per dot,** code 0 transparent, so a sprite has 15 colours per dot.
- **The patterns are tiles of a sheet** laid out like SCREEN 5, 256 dots and 128 bytes a line, from the address of R#6.
- **The VRAM's layout.** In SCREEN 7 and above SP3 makes the VRAM flat, where it is otherwise interleaved between the two DRAMs. The program sees the same addresses, but data written before SP3 is switched appears scrambled after, so the proof sets SP3 before it loads anything.

**Two VDPs.** As a cartridge the V9968 is at 88h–8Ch, beside the machine's own VDP at 98h. Its frame interrupt is not the one H.TIMI sees: it is handled in H.KEYI, and cleared through its own port 4.

**Not established in the book** (marked "to be confirmed"):

- what HS changes in the times;
- the CPU's access windows during the display;
- the arbitration between the CPU and a running command.

## 4. The screen: SCREEN 8 with the extended palette

**Decided on 21 December 2026.** The user first chose SCREEN 11, YJK, after a comparison with SCREEN 8 with the extended palette. The comparison was made the same day, with both screens in the converter and in the proof, from the same painting, cells and C source. It recommended SCREEN 8, and the user agreed. SCREEN 11 was then taken out of the converter and the proof; the comparison stays here as the reason.

**SCREEN 11 (YJK and YAE)**, as in the study of 20 December:

- groups of four pixels share their colour (J, K), each pixel with one of 16 luminances;
- palette pixels (YAE) give the sharp rims of the blossoms and the letters;
- a blossom is two `LMMM` copies, a mask with `AND` and the colour with `OR`.

On the V9968 its palette has 5 bits per channel: black, two inks and 13 rim colours.

**SCREEN 8 with the extended palette**: one byte a pixel, an index into the 256 entries.

- **Shared with the sprites.** The sprites of mode 3 take their colours from the same entries: 7 sets, the six blossoms' and the petals', are entries 144–255.
- **The painting's entries.** Entry 0 is left out as the transparent colour of the command engine's `TIMP` copies. Entries 1 and 2 are the inks; 3–143 are 141 colours, chosen with the median cut and k-means in Oklab among the painting's and the blossoms' pixels.
- **Dithering.** The painting is dithered at half Floyd–Steinberg, as on SCREEN 11 and on the Amiga.
- **The blossoms' weight.** Each blossom pixel counts 16 times when the palette is chosen (see "The blossoms' colours" below); the comparison was made before this weight, with each pixel counted once.
- **Drawing.** A blossom or a text is one `LMMM` copy with `TIMP`.

**The measure** is the Amiga's quality study's (`docs/plans/amiga-quality.md`).

- **ΔE** is the distance in Oklab × 100; about 2 is barely visible between two flat areas.
- **The reference** is the screen in full colour before it is encoded: the painting cropped and reduced, with the veil, the kakejiku and the ema. That is the desktop's painting at the MSX's size.
- **Up close** is pixel by pixel. **From afar** is after both images are blurred alike, a 3 × 3 binomial kernel in linear light, where the dithering blends.
- The converter writes the table in `build/assets/quality.txt`.

Spring, mean / 95th percentile:

| Screen | Whole, up close | Whole, from afar | Field, up close | Field, from afar |
| --- | --- | --- | --- | --- |
| SCREEN 11, YJK and YAE | 1.64 / 2.88 | 0.73 / 1.36 | 1.39 / 2.45 | 0.66 / 1.11 |
| **SCREEN 8, 141 colours + inks** | **0.95 / 1.97** | **0.45 / 1.02** | **0.85 / 1.48** | **0.36 / 0.66** |
| SCREEN 8, 253 colours + inks (no sprite sets) | 0.84 / 1.65 | 0.36 / 0.74 | 0.78 / 1.32 | 0.29 / 0.53 |

The four seasons, whole screen, mean, up close / from afar:

| Screen | Spring | Summer | Autumn | Winter |
| --- | --- | --- | --- | --- |
| SCREEN 11 | 1.64 / 0.73 | 1.74 / 0.73 | 1.74 / 0.74 | 1.51 / 0.67 |
| SCREEN 8, 141 colours | 0.95 / 0.45 | 1.07 / 0.51 | 1.10 / 0.52 | 0.81 / 0.38 |

![The field's lower part, × 4: SCREEN 11; SCREEN 8 with the palette of the comparison; SCREEN 8 with the blossoms weighted](msx/screen11-screen8-field.png)

**What the numbers and the pictures say.**

- **SCREEN 8 is closer to the painting in every season,** by about 40% up close and from afar, even with 112 entries given to the sprites. Giving the painting all 253 colours would gain only 0.1 more.
- **YJK streaks.** Its chroma, shared by four pixels, streaks wherever colours meet within a group: the silk's edge, the blossoms' rims, the trees' branches. SCREEN 8 has none; its loss is the dithering's grain, which blends from afar.
- **The blossoms on the screen.** On SCREEN 8 a blossom's pixels can be any of the 141 colours, at any x. On SCREEN 11 only the groups it covers whole are YJK; the rest share 13 rim colours with all six blossoms, and a cell must start at an x that is a multiple of 4.
- **The command engine** (section 11): a blossom costs 2.0 ms on SCREEN 8 and 3.8 ms on SCREEN 11. A plain `HMMM` cell costs the same on both, 1.4 ms.

**What SCREEN 8 costs.**

- **Shared entries.** The painting shares the 256 entries with the sprites: each sprite set takes 16. With the six blossoms of a season and the petals that is 112. The colours of a blossom drawn into the bitmap come from the painting's 141.
- **A palette per painting.** The season change loads 432 bytes of palette with the picture. In exchange, a fade of the whole screen is one palette write, which YJK cannot do.
- **The grain** of the dithering in flat areas.

**The recommendation, which the user accepted: SCREEN 8 with the extended palette.** It is closer to the desktop, simpler to draw on and faster. Its one real cost, the shared palette, is already paid in these numbers.

![The proof on SCREEN 11 at the comparison, V9968 in openMSX, 60 Hz](msx/poc-v9968-screen11.png)

**The blossoms' colours.** In the comparison the SCREEN 8 blossoms looked a little paler than on SCREEN 11 and on the desktop, most of all the yellow forsythia. The cause was the palette:

- **Not the dithering.** The blossoms are not dithered: each pixel takes the nearest colour.
- **Not the field's veil.** The veil darkens the painting, not the blossoms drawn over it. Only the partly covered pixels at a blossom's edge are laid over the field's mean colour, as on SCREEN 11.
- **The palette.** The six blossoms have about 750 pixels against the painting's 54 272. k-means, counting each pixel once, gave them few colours of their own, and the nearest ones were greyer: the forsythia lost chroma (ΔC −0.7 × 100) and its ΔE was 3.2, against 2.4 on SCREEN 11.

The fix is in the converter: each blossom pixel counts 16 times when the palette is chosen (`BLOSSOM_WEIGHT`). The measure is the blossoms' covered pixels on the screen, against the cells in full colour over the painting, up close, mean / 95th percentile; `quality.txt` now has it:

| Season | Blossoms, counted once | Blossoms, counted 16 times | Painting, whole, up close / from afar, before → after |
| --- | --- | --- | --- |
| Spring | 2.78 / 6.10 | **1.84 / 3.81** | 0.95 / 0.45 → 1.02 / 0.49 |
| Summer | 2.88 / 6.03 | **1.89 / 4.00** | 1.07 / 0.51 → 1.16 / 0.53 |
| Autumn | 3.27 / 6.30 | **1.97 / 4.13** | 1.10 / 0.52 → 1.21 / 0.58 |
| Winter | 3.07 / 7.20 | **1.85 / 3.95** | 0.81 / 0.38 → 0.85 / 0.40 |

- **The blossoms are now closer than on SCREEN 11,** which gave 2.8–2.9. The spring forsythia went from 3.2 to 2.0, its chroma loss from −0.7 to −0.3.
- **The painting costs 0.04–0.11 more,** and stays well ahead of SCREEN 11's 1.51–1.74.
- **The weights tried:** 4 gave the blossoms 2.2–2.7, and 32 gave 1.7–1.8 for twice the painting's cost.

## 5. The sprites of mode 3

**The sheet.** The proof's patterns are one row of 16 × 16 tiles at VRAM 20000h, in the 128 KB the extended mode opens: 16 lines of 128 bytes.

- **Tiles 0–5 are the season's six blossoms,** from the same 16 × 16 cells as the bitmap's. Each has its own palette set of 15 colours, chosen with k-means in Oklab among its dots; the rims are over the field's mean colour.
- **Tiles 6–13 are the cherry petal in eight turns** over half a circle. It is shaded in four pinks from light above to deep below, in a set of its own.

**The palette sets** are 9–15 (entries 144–255), the last ones, so that the painting keeps the first 144.

**The attributes** are at FA00h, 8 bytes a sprite, ended by Y = 216.

- **The falling pair** is sprites 0 and 1. It falls a line a frame down the field's third column, from the top to the blossoms already there, and starts again.
- **The petals** are sprites 2–9. They sway down the screen, turning every 8 frames.
- **Every frame,** after `HALT`, the pair's two Y bytes and the petals' Y, X and tile are written, then the 81 bytes go to the VRAM with `OTIR`. The petals' step is in assembler.

**What it gives the game.**

- **No mode 2 workarounds.** The V9958 plan's hardest choice is gone: OR-ing two or three sprites per blossom for 3–7 colours, with 8 sprites per line.
- **The budget.** A pair, the next pair and a dozen petals fit in 16 per line; a bloom's flying petals can use the rest of the 64.
- **Scaling** could make the bloom grow and the frost shrink without new patterns.
- **Translucency** (25–75%) could make the ghosts of the desktop.

## 6. The proof of concept

In `msx/`, like `amiga/`, and `crates/hirahira_assets/src/msx/`.

| File | What it does |
| --- | --- |
| `msx/Makefile` | `make poc`, `make run`, `make check`, `make clean` |
| `msx/poc/crt0.s` | the cartridge header ("AB"), page 2 on the cartridge's slot with `ENASLT`, the variables zeroed, the C data |
| `msx/poc/main.c` | the V9968's unlocking and check, SCREEN 8 with the extended palette, the loading, the blossoms and the texts by the command engine, the sprites of mode 3 and the tune |
| `msx/poc/vdp.s` | `OTIR` to the VRAM, the petals' step in assembler, the message by the BIOS, `mark()` for the measures |
| `msx/tools/poc.tcl` | the openMSX script of `make check`: screenshots, tune, times, the refusal on a V9958 |
| `msx/tools/openmsx-v9968.sh` | builds the openMSX fork and makes the V9968 machines (section 7) |
| `crates/hirahira_assets/src/msx/` | `scene` (the screen, the painting, kakejiku and ema), `epal` (the extended palette and the painting on SCREEN 8), `sheet` (the blossoms and the texts for `TIMP` copies), `sprites` (mode 3), `measure` (ΔE), `mod` (the data banks, `assets.h`, the expected screen, `quality.txt`) |

```sh
brew install sdcc                                    # SDCC 4.6.0
msx/tools/openmsx-v9968.sh ~/openmsx-v9968           # prints OPENMSX=… OPENMSX_HOME=…
export OPENMSX=… OPENMSX_HOME=…                      # as printed
make -C msx poc      # build/hirahira-poc.rom
make -C msx run      # on the V9968 at 60 Hz; MACHINE=C-BIOS_MSX2+_EU_V9968 for 50 Hz
make -C msx check    # on the V9968, the screen compared with the converter's; the refusal on a V9958
```

**The ROM** is 128 KB.

- **Bank 0** holds the code, in page 1 for the whole run: 4.8 KB of 16, with the sprites' sheet and the palettes.
- **Banks 1–4** hold the data, switched into page 2: the painting, 256 × 212 = 54 272 bytes, and the sheet, 256 × 44 = 11 264 bytes, exactly 64 KB.
- **No system ROM is used.** C-BIOS is free and comes with openMSX. No ROM of a real machine is used, and none, nor its path, goes into the repository.

**What it does.**

1. **The V9968.** It writes port 9Ch with bit 7 = 0 and R#21 = 3Ah (V58 = 0), then reads the ID in S#1. If it is not 3, it puts SCREEN 0 by the BIOS, prints "HiraHira needs the V9968 (MSX2++)." and stops.
2. **The screen.** By the VDP's registers, not the BIOS:
   - **R#20 = 18h (SP3 and EPAL), first,** since SP3 changes the VRAM's layout;
   - **G7** without YJK, colour 0 shown as a colour rather than the border's (TP, bit 5 of R#8);
   - 212 lines, at 60 or 50 Hz as the BIOS says (MSX ID at 002Bh);
   - the palette, 144 entries, then the sprites' 112 from entry 144.
3. **The loading.** With the screen off, it copies with `OTIR`:
   - the painting into page 0;
   - the sheet into the last 44 rows of page 1;
   - the sprites' sheet to 20000h.
4. **The blossoms and the texts.** It draws ten blossoms in the field, the next pair in the ema and the two texts, from page 1, one `LMMM` copy with `TIMP` each.
5. **Every frame,** after `HALT`:
   - the pair and the petals move, and their attributes go to the VRAM;
   - the PSG's two voices step.

   Every 16 frames a blossom is drawn again over itself, and a cell is copied with `HMMM`, to measure the command engine.

**What was checked** (`make check`, with the fork, on C-BIOS_MSX2+_V9968 at 60 Hz and C-BIOS_MSX2+_EU_V9968 at 50 Hz):

- **The ID.** The VDP is ID 3 and R#20 is 18h during the run.
- **The screen is the converter's.**
  - `make check` takes openMSX's raw screenshot without sprites and cuts the 256 × 212 out of the border, at (32, 14).
  - It compares the result with `expected.png`, the converter's decoding of the same bytes after the same copies: **0 different pixels** at both rates.
  - openMSX's DAC is a few levels brighter than the converter's linear 5-to-8-bit mapping, so the comparison allows 4%.
- **No VRAM access is lost.** openMSX ran with `too_fast_vram_access real`, and its callback counted 0 accesses too fast.
- **The tune is recorded,** in `build/poc-tune.wav`.
- **A V9958 is refused.** On C-BIOS_MSX2+ (V9958) the ROM reads ID 2 and shows its message in SCREEN 0.

## 7. The emulator

**Upstream openMSX does not emulate the V9968.** buppu3's fork does, in its branch `msx2pp`. The proof was checked at commit `aea339bed` ("Fix the sprite rendering issue on SCREEN6 and SCREEN7").

- **What it emulates:**
  - the lock on port 4 and V58;
  - the extended palette and SCREEN 8 with it;
  - sprite mode 3 with its palette sets, scaling, flips and translucency;
  - the flat layout under SP3;
  - S16, CEIE and the bank registers.
- **Its `timing` option.** 0, the default, gives the V9968's own VRAM timing. 1 gives the V9958's timing while HS = 0.
- **Its own to-do list still has** a command delayed by one slot when it meets the CPU's access, and a test of the collisions of mode 3.

**The build** (`msx/tools/openmsx-v9968.sh <folder>`) does four things:

1. It clones the fork at that commit into `<folder>/openMSX`.
2. It raises `-fconstexpr-steps` in `build/main.mk`, which Apple's clang needs for `VDPAccessSlots.cc`.
3. It builds the release flavour.
4. It writes into `<folder>/home` two machines made from the fork's own C-BIOS machines, with the V9958 changed for the V9968 and its five ports: C-BIOS_MSX2+_V9968 (60 Hz) and C-BIOS_MSX2+_EU_V9968 (50 Hz).

It needs Xcode's tools and Homebrew's SDL2, SDL2_ttf, Tcl/Tk, libpng, FreeType, GLEW, Ogg, Vorbis and Theora. It prints `OPENMSX` and `OPENMSX_HOME` for make.

**The licences.**

| What | Licence | In the repository |
| --- | --- | --- |
| openMSX and buppu3's fork | GPL-2.0 | no: the script clones it; the machines are made from its files on the user's disk |
| webBlueMSX+ (blueMSX+ for the browser) | GPL-2.0-or-later | no: `scripts/build-msx-player.sh` clones it; the site publishes it with its source (`docs/plans/site.md`, section 6) |
| C-BIOS | its own free licence (BSD style), shipped with openMSX | no |
| The V9968 Technical Data Book | MIT (the repository's licence) | no: read and cited |
| The V9968's RTL | MIT in the repository, but its header forbids commercial use without permission | no; it matters only to whoever ships the chip |
| HRA!'s and others' V9968 demos | no licence | never; run only locally to check the emulator |
| The Y8960's application manual | not stated | no: read and cited |
| Our ROM | ours (ADR 0006) | the sources |

## 8. The toolchain

**The proof is in C with SDCC 4.6 and Z80 assembler.** **The game is in Rust,** decided by the user on 22 December 2026 (decision 5), with assembler for the hot loops.

- **Rust on the Z80.** Upstream LLVM and rustc have no Z80 backend; rust-z80, with llvm-z80, is a fork that has. The probe of 21 December 2026 (blue-noah/HiraHira#94) built it at `09f8570` (LLVM 23.1.5) on Apple Silicon:
  - `hirahira_core` runs unchanged in openMSX, and the reference game's fingerprint is `8007f19c` at opt-levels 2, s, z and 3;
  - the code is 19 376 bytes at opt-level 2 and 14 719 at z, of which the core is about 16 KB;
  - a tick takes 19.7 ms on average, against a frame of 16.7 ms; 1 622 ticks of 20 000 pass a frame at 60 Hz, and the worst takes 1.2 s. 70% is `Board::group_from`: `CellMask` has 32-bit words, and a variable shift is a loop on the Z80. C would pay the same for the same masks;
  - Rust and SDCC 4.6 call each other both ways;
  - llvm-z80 has open miscompilations, #179 and #183. Neither touches the core.
- **The core made fit for the Z80** (22 December 2026, blue-noah/HiraHira#108): groups found in one pass, masks of a byte per row. A tick takes 3.6 ms on average and 94 ms at worst; 543 of 20 000 pass a frame, nearly all when the blossoms have settled and the groups are searched.
- **The ROM in Rust** (22 December 2026, blue-noah/HiraHira#109): `msx/hirahira-msx`, 16 411 bytes of code in the 32 KB of pages 1 and 2. The start, the ports and the BIOS calls are in assembler (`start.s`), the rest in Rust. `make -C msx core-check` plays the reference game in openMSX and wants the fingerprint `8007f19c`, then wants the refusal on a V9958.
- **The first playable ROM** (22 December 2026, blue-noah/HiraHira#115, #116): `make -C msx play`, 128 KB, 18.8 KB of code.
  - **The screen.** Page 1 of the VRAM has a clean copy of the painting: a cell is drawn with an `HMMM` of its background and a `TIMP` copy of its blossom. Only the cells that change are drawn. The falling pair is two sprites, which slide from row to row.
  - **The time.** The BIOS's interrupt counts the frames; the loop plays 60 ticks a second, 6 every 5 frames at 50 Hz. The time over 4 frames is let go: only the longest searches for groups take so much, with nothing moving.
  - **The check.** `make -C msx game-check` plays the reference game through the ROM's controls: score 1840, 455 pairs, 20 seasons and the field are the Mac's, and all 72 cells in the VRAM are right, at 60 and 50 Hz. The 333 s of the game take 335.
  - **The work of a frame,** in that game: 11.6 ms on average, 6.5 ms the median; 22% pass a frame, nearly all while the blossoms settle or go.
- **In CI** (22 December 2026) the `msx` job plays `core-check`, `game-check` at 60 and 50 Hz and `game-check-88` on Linux without a screen (`xvfb`), with the same times as on the Mac. It runs when `msx/`, the core, the converter or its images change.
  - **openMSX is built from source once,** in 12 minutes, and kept in the Actions cache (7 MB). GitHub drops a cache after 7 days without use, or when all of them pass 10 GB; the next run then builds it again.
  - **The Rust for the Z80 is downloaded,** by CI and by the Macs, from the releases of [blue-noah/rust-z80-builds](https://github.com/blue-noah/rust-z80-builds): rust-z80 has none, and building it here took 66 minutes. The sources are built as they are. The Mac's build makes the same game ROM, byte for byte, as the compiler built by hand before.
  - **openMSX is never published,** as a file of the repository or an artifact: it is GPL-2.0.
- **The toolchain is pinned** in `msx/tools/rust-z80.sh`, by the release's tag and SHA-256: rust-z80 `09f8570`, and the runtime of llvm-z80 23.1.7. Every update must pass `make -C msx core-check`.
- **SDCC 4.6.0** (`brew install sdcc`) compiles C11 for the Z80. Since 4.2 it passes arguments in registers (`__sdcccall(1)`): the first 8-bit argument in A, 16-bit in HL, the second in L or DE, the result in A or DE. Its assembler, `sdasz80`, links with the C.
- **Its code is slow.** The petals' step in C took two to three times as long as in assembler. So:
  - **in assembler:** what runs every frame or per pixel: the sprites, the VDP's commands, the unpacking, the music player;
  - **in Rust:** what runs once per tick or per event: the rules, the menus, the scores.
- **The rules are the core itself.** The reference game (seed 2026, 20 000 ticks) in openMSX must give the fingerprint it gives on the Mac.
- **Not usable:** MSXgl, which is complete but CC BY-SA 4.0 and so cannot go into the proprietary game (ADR 0006). z88dk 2.5 is a heavier framework than we need.

**The VDP's port** (phase 7, 22 December 2026). The proof uses 98h, fixed. The game looks at 98h first (unlock at 9Ch, ID 3 in S#1), then at 88h (unlock at 8Ch); if neither answers, the message, on the machine's own VDP.

- **Every access** goes through `OUT (C)` / `IN (C)` from the port it found. At 98h a frame takes 0.06 ms more on average (11.61 ms instead of 11.55).
- **The frames of a V9968 at 88h** are counted in H.KEYI, in Rust: port 8Ch says whether the interrupt is its own and clears it, so the V9968's S#0 and R#15 are left alone. Then the code that was in H.KEYI goes on. The machine's own VDP is not touched: its interrupt, H.TIMI and JIFFY go on as before.
- **The interrupt's routines are in page 1** (section 12.0.0): they are there whatever bank is in page 2. The transfers still turn the interrupts off, because the routines talk to the VDP too.
- **The check:** `make -C msx game-check-88`, with the fork's extension `HRA_V9968` beside a V9958; also at 50 Hz and beside a V9938. Not checked on real hardware.
- **A trap of the toolchain:** a routine's address taken apart into bytes comes out with the same byte twice. It must be written as a whole.

## 9. The assets

`hirahira-assets msx <paintings folder> <blossom cells folder> <out>`, in `crates/hirahira_assets/src/msx/`, tested at 100% like the rest. Everything is deterministic.

**The painting.**

- **The crop.** It is cut to the shape of the MSX screen: 256 pixels, each 8/7 as wide as it is tall, by 212 lines. It is reduced with Lanczos in linear light, with the Amiga's resampler.
- **The dress.** The dark veil of the season covers the field (section 12.0.5), the silk of the season goes around it, then the lacquered rods and the ema's wood.
- **The palette:** entry 0 left out and the two inks, then 141 colours by median cut and k-means in Oklab, over the painting's pixels and the blossoms' pixels counted 16 times (section 4).
- **The encoding:** nearest in Oklab, the error at half Floyd–Steinberg.

**The blossoms.**

- **The source.** The cells are the Amiga's full-colour cells (`assets/build/amiga/cells/blossoms-<season>.png`), reduced from 40 to 16 pixels with the exact area. A pixel belongs to the blossom from half coverage.
- **In the bitmap,** the nearest of the painting's colours for each covered pixel, 0 elsewhere, for `TIMP`.
- **As sprites,** 15 colours per blossom (section 5).

**The texts** are EB Garamond, with the Amiga's rasteriser, squeezed by 7/8 for the wide pixels, in the two inks.

**The outputs:**

- `data.bin`, the data banks;
- `assets.h`, the layout, the palettes and the sprites for the C code;
- `expected.png`, the screen decoded through the palette;
- `quality.txt`, the measures of section 4.

**For the game,** the same pieces will make:

- four paintings per arena, each with its palette;
- the six blossoms of each season in all their frames, as bitmap stamps and as sprites with their sets;
- the frost, the digits and the fonts, as on the Amiga.

The paintings are not packed: see phase 6, below.

## 10. The sound

**Decided:**

- the music on the OPLL (YM2413, MSX-MUSIC: 9 FM channels, or 6 and 5 drums), built into nearly every MSX2+ and into C-BIOS's machines at port 7Ch;
- the effects on the PSG (port A0h);
- a fallback that plays music and effects on the PSG alone, when no OPLL is found.

The proof plays two PSG voices, 0.5 ms a frame in C.

**As built** (`msx/hirahira-msx/src/sound.rs`, `crates/hirahira_assets/src/msx/sounds.rs`):

- The converter composes the music with the desktop's own composer, 512 beats a season, and turns the desktop's cues into notes: 4 KB of data for the four seasons. The ROM only reads them.
- On the OPLL the chords have an instrument of ours, which rises in two seconds and fades slowly, on two sets of three channels that take turns; the melody has the guitar for the koto (spring and autumn), the flute (summer) and the vibraphone for the celesta (winter).
- On the PSG alone the first channel has the melody, the second the chord's notes one a beat, the third the effects.
- The effects are the turn, the landing, the frost, the season's chord and the eight links of a chain. The shift of the pair, and with the PSG's noise the gust and winter's sleigh bells, came later (#136). The ambience (#137) is four phrases a season, played by the PSG when no effect sounds: the birds and the distant bell are tones, a cricket is a tone in pulses, the wind and the cicada are its noise, which is brighter and rougher than the desktop's.
- One call a frame from the loop, `sound::frame`: 0.3 ms at 60 Hz, 0.4 at 50 Hz on average, 1.8 at most in 99 frames of 100. A new season's tune takes 8 ms, once. When the search of the groups holds the loop for several frames a note may start late; the tempo makes up for it.
- `make -C msx sound-check` records both and compares every note and the tempo with the desktop's music.

**The Y8960 is an optional enhancement.** It is HRA!'s sound cartridge, the successor to the Y8950 of MSX-AUDIO (application manual, October 2026). In one cartridge it has:

- two SSGs (YM2149);
- the OPLL-EX: a YM2413 with four preset banks, OPLL, OPLL-X (YM2423), OPLL-P (YMF281) and VRC7, chosen per channel;
- the OPL2 with the ADPCM of the Y8950;
- the OPM (YM2151);
- the SCC;
- a digital stereo mixer with a pan for every channel;
- four timers;
- a system controller.

**What the game would use, when it finds one:**

- **Stereo.** The pan of each OPLL channel (registers 50h–58h: 1 left, 128 centre, 255 right) and of each SSG channel (28h–2Ah, 2Ch–2Eh).
- **The second SSG for the effects** (registers 10h–1Fh), so that the effects never take a channel from the music.
- **The OPLL-X or OPLL-P preset banks** for a channel (registers 40h–48h, bits 1–0: 0 OPLL, 1 OPLL-X, 2 OPLL-P, 3 VRC7). A tune would be arranged once and gain another set of instruments.

**Finding it.**

1. Write 80h to port 40h; the system controller answers 7Fh on a read of 40h.
2. Write the device ID 02h to port 41h; a Y8960 answers FDh on a read of 41h.
3. Its blocks are off at power-up. They are enabled through its memory-mapped I/O in its slot: 7FF6h bit 0 for the OPLL, 7FFFh bit 1 for the SSG.

**Open questions:**

- **Which slot.** The system controller says that a Y8960 is there, not in which slot. The memory-mapped I/O at 7FF0h–7FFFh works only in page 1 of that slot, and our ROM runs in page 1. The writes go through the BIOS's `WRSLT`, or through code copied into RAM in page 3. The slot is found by scanning: 7FFFh is the only byte there that reads back.
- **The ports overlap.** The Y8960's OPLL answers at 7Ch–7Dh like the built-in MSX-MUSIC, and its SSGs at A0h–A2h like the built-in PSG. With its I/O ports enabled, writes would reach both chips. The way out is to leave its I/O ports off and write it through its memory-mapped mirrors:
  - 7FF4h–7FF5h for the OPLL;
  - 7FF0h–7FF1h for the SSGs.

  The music player then switches page 1 to the cartridge once a frame, from RAM.

## 11. The measures

openMSX fork `aea339bed`, C-BIOS MSX2+ with the V9968, Z80 at 3.58 MHz, V9968 timing. The figures are emulated time between two calls to `mark()` (`make check`, `build/poc-timing.txt`).

| Work | Time | of a frame, 60 Hz (16.66 ms) | of a frame, 50 Hz (19.87 ms) |
| --- | --- | --- | --- |
| Loading 64 KB of data, 2 KB of patterns and the palettes, screen off | 470 ms | | |
| A frame's work: sprites and tune, mean / max | 2.28 / 3.17 ms | 13.7% / 19.0% | 11.5% / 15.9% |
| of which the pair and the 8 petals, 81 bytes of attributes | 1.78 ms | 10.7% | 8.9% |
| of which the tune, two PSG voices in C | 0.50 ms | 3.0% | 2.5% |
| One blossom 16 × 16 by the command engine, `LMMM` with `TIMP` | 2.01 ms | 12.1% | 10.1% |
| One cell 16 × 16, `HMMM` | 1.36 ms | 8.1% | 6.8% |

At the comparison, SCREEN 11 took 3.79 ms for a blossom, with two copies (`AND` and `OR`), 22.8% of a frame at 60 Hz, and 498 ms to load.

- **The V9968 is faster than the V9958.** In the same emulator family it does the command engine's work in less time: on the V9958 the masked blossom took 4.51 ms and the `HMMM` cell 1.74 ms. Its times are the same at 50 and 60 Hz.
- **The sprites of mode 3** cost 0.5 ms a frame more than the 8 petals of mode 2: twice the attribute bytes, plus the pair.
- **The command engine runs while the CPU works.** The blossom's and the cell's times are spent waiting for the VDP and can be spent on the rules instead.
- **What the numbers say for the game:**
  - the sprites and the music fit easily;
  - a blossom laid in the field costs 2 ms;
  - a bloom of many cells will be spread over frames, as on the Amiga;
  - the core's tick takes 3.6 ms on average; the search for groups, up to 94 ms, needs the animation in the frame's interrupt, or to be spread over frames (section 8).

## 12. Phases

| Phase | What | How it is checked |
| --- | --- | --- |
| 0 (done) | the study and the proof on the V9958 | |
| 1 (done) | the decisions of 21 December; the proof on the V9968: the comparison of two screens, then SCREEN 8 alone, sprites of mode 3, the refusal | `make -C msx check` on the V9968, 60 and 50 Hz |
| 2 (done) | the Rust probe on the Z80; the language is Rust; ADR 0038 accepted | the reference game's fingerprint in openMSX |
| 3 (done) | the core fit for the Z80; the pinned toolchain and a ROM in Rust | the reference game's fingerprint, many seeds, on the Mac and in openMSX; the time per tick |
| 4 (done) | the game screen: the field drawn from the core, the falling pair as sprites, the ema with score and next pairs, the digits | screenshots against the converter's; times per frame |
| 5 (done) | controls: keyboard and joystick, 60 ticks per second, 6 every 5 frames at 50 Hz | the reference game played by its buttons |
| 6 (done) | the four seasons: paintings with their palettes, the season change, the bloom and its petals; the frames on time | the reference game's 20 seasons in openMSX at 50 and 60 Hz: 0 wrong cells in 42 looks; screenshots of the four seasons |
| 7 (done) | the V9968 at 88h: the port found at the start, the frame interrupt in H.KEYI | the reference game with the V9968 as a second VDP, 60 and 50 Hz |
| 8 (done, but for the Y8960) | music and effects: OPLL and PSG, the PSG fallback; then the Y8960 (#96) | `make -C msx sound-check`: the notes and the tempo of recordings from openMSX, 60 and 50 Hz; the Y8960's parts one by one |
| 9 (done, but for the SRAM) | menu, question before leaving, best scores of the session (section 12.1) | `make -C msx game-check`: the menu run, with the keyboard, at 60 and 50 Hz |
| 10 | real hardware: a V9968 cartridge or a MiSTer, from a flash cartridge | |

### Phase 6: the seasons, the bloom and the frames on time

**The data is not packed.** A season is a page of the VRAM as it is, 64 KB: the painting and under it the sheet. With the palettes and the sprites the four seasons take 304 KB, so the ROM is 512 KB, which an ASCII16 MegaROM can be. Packing would only add a decoder and its time.

**The code** is 31.1 KB of the 32 that pages 1 and 2 hold: what comes next, the sound first, needs room made or code in another bank.

**The season change.** The next season loads in the hidden page 3 (or 1) of the VRAM, 256 bytes in each quiet frame. At the change the palette fades to the paper's colour in seven steps, precomputed in the ROM, the screen is copied from the new page and drawn again, and the new palette comes out: about 0.75 s, during which the game waits. Leaving a game brings spring back in the same way, for the menu.

**What moves is a sprite.**

- A group in bloom becomes sprites, which swell, then burst one after the other with the times of ADR 0032, growing and fading with the V9968's scaling and translucency. Each lets go of one or two petals in its own colours, 12 at most in flight.
- The blossoms that fall slide as sprites too, instead of jumping from cell to cell.
- So the cells can be drawn late without being seen: a queue, and two copies of the command engine a frame.

**The search of the groups** is spread by the core over the ticks in which the field waits at rest before it (`board.rs`, `Search`): the same games, on every platform.

**The measures,** the reference game in openMSX at 60 Hz, from the first ROM (phases 4 and 5) to this one:

| | before | after |
| --- | --- | --- |
| frames over 1/60 s | 3796 of 17 441, 22% | 706 of 19 833, 3.6% |
| a frame, mean / median | 11.6 / 6.5 ms | 11.5 / 10.5 ms |
| ticks over 1/60 s | 543 of 20 003 | 34 of 20 003 |
| the longest tick | 102 ms | 41 ms |

At 50 Hz 780 of 16 531 frames, 4.7%, are over 1/50 s. The longest frames, but for the changes of season, are those in which a group is found: 30 to 40 ms, against up to 140 before. What is left over 1/60 s is mostly the tick that finds a group and counts its points, and frames with many petals in which something else happens. The median is higher because a quiet frame now loads a part of the next season.

### 12.0. The code over 32 KB

22 December 2026. With the seasons, the menu and the sound the code is 34.9 KB, over the 32 KB of pages 1 and 2.

- **What is done.** The code is linked in one piece from 0x4010. What passes 0xC000 is kept in the ROM's last bank, and `start.s` copies it into the RAM of page 3 at the start. The variables follow, from 0xD000: the limit is 36.8 KB. Nothing in the code knows of it. The ROM is 512 KB.
- **What was tried.** The whole code compiled for size fits (32,150 bytes), but 37% of the reference game's frames are late, against 9.4% now at 60 Hz; compiling only the functions of every frame for speed did not give the time back.

### 12.0.0. Code in another bank

23 December 2026. The limit was the layout's, not the machine's: the Z80 sees 64 KB, but page 2 can have any bank of the ROM.

- **The far code.** The menu and Hana-fubuki, 4.3 KB that never run during a game, are linked for page 2 in the last bank, after the 4 KB for the RAM: 12 KB of room. `far_call` (`start.s`) puts that bank in page 2, calls the routine and puts the other code back.
- **What it calls** must be in page 1. `msx/tools/place.py` works it out from the compiler's object: it follows the references from the far modules and from the interrupt's routines, and puts what it finds first, 5.2 KB. It stops the build if the other code reaches the far one without `far_call`.
- **What is left.** The other code went from 35.7 to 31.6 KB, of 36.8. The reference game's times did not change: 1210 late frames of 19 871, against 1208.
- **A trap.** The menu took `&mut Screen` through a struct: the compiler lost the screen's fixed address (section 12.0.2) and the other code grew by 3.8 KB. The menu now needs no `Screen`.

**The fast commands.** R#20 bit 0, HS, makes the V9968's command engine faster. Late frames go from 6.1% to 5.5% at 60 Hz, from 5.1% to 4.9% at 50 Hz, from 7.2% to 6.9% with the V9968 on a cartridge; the longest season change from 1.09 to 0.89 s. In the emulator only.

### 12.0.1. The sprites between two frames

22 December 2026. A player saw a copy of the falling pair stay on the screen for a moment. A frame that was late, 9% of them, wrote the sprites while the picture was being drawn, so the pair showed both where it had been and where it was.

- **Two tables of attributes,** at FA00h and FE00h of page 0. The game writes the hidden one when a frame's work ends. The frame's interrupt (H.TIMI, or H.KEYI for a V9968 on a cartridge) shows it, only while the beam is out of the picture: S#2, bit 6.
- **The cells wait** until the sprites that cover them show.
- **The check:** `game-check` fails if the tables change inside the picture.
- **A trap of the toolchain:** every static starts at zero, whatever value the source gives it.

### 12.0.2. The falling pair's motion, and fixed addresses

22 December 2026. The pair now moves as on the Amiga and on the desktop (#134).

- **The motion** (`motion.rs`): a spring for the shifts and one for the turns, in 16 bits, with the desktop's 22 rad/s and 0.6 of the critical damping; a sudden jump down shrinks at every tick. The pair is born from the bud, its blossoms turn with it, sway at 0.8 Hz and lean towards where they go.
- **The squares** of where the blossoms will land show outside the pair. They are sprites, two at most.
- **The drawings** are those of the Amiga's sheet, reduced: 11 frames for each blossom and the square. A season's patterns take 16 KB of VRAM, from 20000h; the interrupt changes R#6 with the season. The angles of 3° are left out: they do not show on 16 dots.
- **The living colours** (`living.rs`, ADR 0037): the V9968 has one palette for the whole screen and 31 levels a channel, so the Amiga's bands and its ±3% in 24 bits are not possible. The converter gives each colour that is almost only the garden's (34 to 44 of them a season) the light of the height where its pixels are, and writes the changes of a ten-second wave in the order of time, 224 to 452 a season, each of one level a channel at most. The game only sends them, two a frame at most, in the frames that draw nothing. The light moves by about 2% to 4% of its mean and goes down the screen; the field, the ema and the blossoms stand still. The late frames of the reference game stay at 5.6%; the longest change of season, in which what is left of the next season is loaded, takes 0.25 s more.
- **Hana-fubuki** (`splash.rs`, ADR 0036): the garden's drawings take a second or so to go into the VRAM, in the black. Now they take five, under a storm of 26 petals that turns around the title and paints the ensō, with the season's music from the start; a key cuts it short. The converter draws the picture, in its own palette, and the place of every stamp: 60 KB of the ROM, whose data now fills 28 of the 29 banks it can have. The storm is worked out by the Z80, 30 times a second. The Amiga's theme came later (12.7); the variant for the change of season is not here, which on the Amiga is never seen either: the mist stays.
- **The end of a list of sprites** is Y = 216 with its two high bits. The game wrote only the low byte: where a petal had been hidden below the screen the list did not end, and old sprites, among them a copy of the pair, could show again. In the reference game it happened in 2,888 frames of 19,867. `game-check` now looks at it.

**Fixed addresses.** The first version made 34% of the frames of the reference game late. Looking at the pair only when it changes, and shorter divisions, took it to 27%. A sample of the program counter showed no single culprit: a field reached through a pointer or on the stack costs the Z80 40 cycles or more, one at a fixed address 13 to 16. `Screen` and `Game` are now in statics: there is one of each, so the compiler sees that every call has the same pointer, and writes the addresses in the instructions. Nothing else changed.

| The reference game at 60 Hz | Before the motion | First version | Less repeated work | Fixed addresses |
|---|---|---|---|---|
| late frames | 10.2% | 34% | 27% | 5.2% |
| a frame, mean | not measured | 15.2 ms | 13.3 ms | 10.3 ms |
| a tick, mean | not measured | 3.5 ms | 3.4 ms | 2.8 ms |
| code | 35,140 bytes | 38,669 bytes | 38,120 bytes | 31,157 bytes |

At 50 Hz the late frames go from 9.6% to 4.8%, and with the VDP at 88h from 13% to 6.1%. The code fits again in the 32 KB of pages 1 and 2; the way out of 12.0 stays for what will come. The compiler also expands a 16-bit division in place, about 1,200 cycles: where a result is short, `sprites.rs` finds it a bit at a time.

`sound-check` now takes the tempo from the median of the slopes between the starts of the notes: in summer it finds only eight, and an effect over one of them bent the line it fitted. The beats themselves, timed in `play_beat`, are right: 66.01 a minute for 66.

### 12.0.3. The mount and the border

23 December 2026 (#149). The kakejiku and the ema were flat colours, much poorer than the Amiga's.

- **The mount** (`crates/hirahira_assets/src/msx/mount.rs`) is the Amiga's in half the dots: woven silk with a gold hairline, lacquered rods with knobs, grained wood, a gabled roof with cord and bow, washi paper under the score, niches for the next pairs, a shadow on the painting. It is part of the painting: the Z80 does nothing more, and the times are the same.
- **What it costs.** It shares the painting's 141 colours: in spring the painting is 1.12 from the full colour instead of 1.02 (ΔE, Oklab × 100), the field 0.89 instead of 0.87.
- **The border** is dark wood, R#7 = 28h. The data book says that with the extended palette R#7 is one of its entries, but the emulator takes one of SCREEN 8's 256 fixed colours. The number is chosen for both: as a fixed colour it is dark wood, and entry 28h is the painting's colour nearest to it, which the living colours leave still. On real hardware the border should then follow the season's palette.

### 12.0.4. The bloom on 32 dots

23 December 2026 (#150). The blossoms that burst were 16 dots enlarged up to 34, and the squares showed.

- **Two halves.** A pattern is always 16 dots wide, so a blossom that bursts is two sprites of 16 × 32. Only while it bursts, 6 frames: the swelling before it keeps the small drawing. If the list is full, the old one stays.
- **The room.** The 128 tiles of a season were 120 used. The square of the landing is now one for all, the proof's petals are out of the game's sheet, and the 24 tiles of the halves fit: 2 are left.
- **The times** did not get worse: late frames are 4.9% at 60 Hz, 4.4% at 50 Hz and 6.0% with the V9968 at 88h.

### 12.0.5. The dark veil

Chosen on 23 December 2026 over the washi paper, whose light tones were near those of the pale blossoms.

- **The veil** is the Amiga's (`backdrop::veil`), denser at the corners and along the rims, in the `veil` colour of the season and blended on the 8-bit channels. Blended in linear light, spring and winter stayed too light.
- **The words of the field** (the menu, the question, the best scores) are light, with a dark shadow of one dot; without it the small ones were lost on the cherry tree. The best scores have light digits of their own, in the menu's sheet; the ema keeps the dark ones.
- **The palette** gives two more entries to the inks, so the painting has 139 colours of its own instead of 141.
- **The cost** is 74 bytes of resident code. The frames take the same time.

### 12.1. The menu

`msx/hirahira-msx/src/menu.rs`, 22 December 2026.

- **Where.** On the veiled field, empty then, with a blossom sprite beside the chosen row; the ema keeps the title. The texts are EB Garamond stamps in a sheet of 256 × 38 bytes, in the rows of page 0 of the VRAM between the painting and the sprites' attributes, and in the ROM after the seasons.
- **The menu:** Play, Scores, and the sound, on or off.
- **The question.** Esc in a game asks "Leave the game?" and stops the game; the field is hidden. The blossom starts on "Yes", as on the desktop; Esc, or N, stays. The joystick asks from the pause (12.4).
- **The scores.** The ten best of the session, in RAM; a game without points is not kept. A game ends only when the player leaves it, since a season that is over starts another. Saving them to SRAM needs another mapper and is a later step.
- **The keys.** Up and down, the space bar or Return, Esc; on the joystick in port 1 the first button chooses and the second goes back. An arrow held moves again after 24 frames, then every 10, and stops at the ends; the other keys count once, and a game starts when they are let go.

### 12.2. The growing garden and the rare blossom

27 December 2026, issue #172: the rules of ADR 0041 and 0042, as on the desktop.

- **The rules** are `Rules::endless` of the core, with four kinds at the steady pace. `make -C msx game-check` plays two games of 20 000 ticks: the reference game on `Rules::default`, and one with these rules, whose score, pairs, season and field are those of the core's own test on the Mac.
- **The plants** are six sprites on the lower rod of the scroll, the season's blossoms on 6 to 10 dots: a faint bud, half open, open. They catch up with the garden frame after frame; a plant changes size four times.
- **The rare blossom** is drawn dot by dot by the converter (`crates/hirahira_assets/src/msx/rare.rs`): the desktop's eight petals of four colours, reduced to 16 dots, become grey. Its tile and its pollen's take the two that were left; its four colours take the place, in the last sprite set, of the pinks that only the proof used, and its whites are the frost's. The painting keeps its 139 colours.
- **Its birth.** `Game::meeting` says from the start of the gust where it will be, so that what falls above rests on it. When the gust ends it opens from a bud in nine steps, also while it falls, as a sprite of its own, and lets go of three grains of pollen; then it is drawn in its cell. The two bells and the climbing koto are the desktop's; the koto starts when the chord of the group ends, because the PSG plays one phrase at a time.
- **The sprites that do not move** (the plants, and the petals when none flies) are no longer sent at every frame, but once to each of the V9968's two tables when they change.
- **The cost,** in the reference game at 60 Hz, which has no garden: a frame takes 10.9 ms on average instead of 10.6, and 6.2% are over 1/60 s instead of 4.9%. With the garden 10.8 ms and 9.4%: chains and petals are more frequent in it. The code is 36.3 KB of the 36.8 there is room for.

### 12.3. The timeline

`make -C msx timeline` prints when each phase of the start and of a game comes, what it takes of the memory, and the frames skipped, a line each: `HH <milliseconds from the power on> <phase> [key=value ...]`, as the other versions do. On the MSX the ROM has no log: at each phase it calls `mark`, a routine that only returns, and openMSX's script (`msx/tools/timeline.tcl`) stops there and looks at the clock and the memory of the emulated machine. So what is measured is the published ROM, and the telemetry costs it a call a phase.

On 27 December 2026, at 60 Hz with C-BIOS, whose start takes the first 3.8 s:

| Milliseconds | Phase |
| --- | --- |
| 3794 | the ROM's first code: 512 KB, of which 36.3 of code, 4.4 of far code and 448 of drawings and sounds |
| 4309 | the loader's picture, 70 KB later |
| 4340 | the first note |
| 9909 | spring is in the VRAM, and the loader ends |
| 10225 | the menu |

The change of season takes 0.54 s. In the first 6000 ticks of the reference game 40 frames out of 5945 are skipped, 0.7%: a frame that takes more than 1/60 s is nearly always made up for by the next. The code in RAM and the variables take 7.4 KB, the stack leaves 2.1 KB that it never touches, and of the 256 KB of the VRAM half a KB is free.

### 12.4. The pause and the keys

P pauses and resumes, as on the desktop: the field, which the pause hides, says "Paused" and "Press P to resume" for as long as it lasts, with the key's name from the keymap (`hirahira_controls`), and the music plays on 12 dB lower. Esc or Q ask from there too whether to leave, and a "No" goes back to the pause. M switches the sound wherever one is, and in the menu left and right change the sound's row. The joystick has two buttons and both turn the pair, so it does not pause; the browser player has touch buttons for P and Esc.

The keys are tables made at compile time from the keymap (`msx/hirahira-msx/src/keys.rs`), and nothing else reads the keyboard. They are tested twice:

- on the Mac and in CI, `crates/hirahira_assets/tests/msx_keys.rs` presses every key of the keymap on the tables: a key without a meaning fails, and so does a meaning without a key;
- `make -C msx keys-check` presses each of them, and each contact of the joystick, in the ROM, and reads what it does. Its first run found that the key that asks whether to leave, still held, could answer the question at once.

Four rows of the keyboard at every tick instead of two, and two more at every frame, cost 0.7 ms a frame when read in a loop. With each row's code apart they cost nothing that can be measured: 10.9 ms a frame, as before.

**The joystick pauses too** (#175). Its two buttons turn the pair, one each way, so together they are free: pressed together they pause, and together again they resume, by the same rule as on the Amiga (`hirahira_controls::Together`).

- The first button turns the pair at once, without a delay. The second one turns it back by itself, then the game pauses. If both go down in the same tick nothing turns. Against a wall the first turn may push the pair a column away, and that stays.
- They are together within 8 ticks, 133 ms. Later the second button is an ordinary turn, and the first can stay held.
- The game goes on only when both are up, so what resumes does not turn the pair.
- In the pause the second button alone, held for 16 frames, asks "Leave the game?". The wait tells it from the start of both buttons. The card says all this under the key.
- In the question the first button counts when it is let go, and only if the other has not gone down meanwhile: it is also the start of both, and must not lose a game.
- With the joystick untouched the look costs one comparison a tick: 558 frames of 19,872 are late in the reference game, from 543. Before that shortcut they were 645.
- `make -C msx keys-check` plays a game with the joystick alone, through the pause, the question, the menu, the settings and the scores.

### 12.5. The settings, today's garden and the tables

The menu has the desktop's rows but Quit: Play, Today, Settings, Scores. The settings are the number of blossoms, the pace, the sound and the ambience. The scores have a table for each number of blossoms and one for today's garden, which left and right turn, and the points are counted from one full field to the next (ADR 0027), as on the desktop. All of it lasts until the MSX is switched off. For today's garden and its date, ADR 0044.

- **The texts** no longer fit in the 38 rows that are free under the screen. They are in three sheets, and one at a time is in the VRAM: the menu's, with the words of a game, stays there; that of the settings and the scores and that of the day are loaded when their pages open. The ROM's 512 KB are now full, but for 4 KB of drawings and 1 KB in the far bank.
- **The code.** All of it is in the far bank, with the opening of the screen, which runs once: 35.4 KB of code in sight, 1.4 KB free, less than before.
- **A bug that the check found:** the time that the player waits makes the seed of the endless games, and it changed the day's too, after it was made.

### 12.6. The wind

About every twelve seconds a gust comes from the left, as on the desktop. It bends the blossom at the top of each column and the plants of the garden, a column after the other, and carries three petals across the picture.

- **The bent blossoms** are six more stamps in the season's sheet, in the places that were free: the pair's frame that leans by 15°. Only the tops bend, two copies each: the whole field, with 72 cells, would keep the command engine busy for more than a second.
- **The time.** Counted in ticks, at every frame, the gusts cost 0.55 ms a frame, and 1558 frames of 19,833 were late in the reference game. Now they are counted in the frames that have nothing else to do, and only then they draw: 11.23 ms a frame, from 10.94, and 1298 late, from 1093. Most of what is left is the flight of the petals.
- **Left out, until 12.11:** the desktop's leaves, specks and snow that cross the air without a gust. Petals in flight are the dearest thing in a frame, and there would always be some. The water and the light were there already, in the palette (ADR 0037).

### 12.7. The loader's theme

Hana-fubuki now has the Amiga's theme instead of the first season's music (#142): slow, in D major's pentatonic, with a flute, the wind, and ten bells that rise as the ensō closes. The season takes over when the screen goes to the paper, or when a key cuts the storm short.

For the player of the music it is a fifth season, whose first cues are the bells. Each phrase of the melody ends on E, A or B, which are in every season's key. It takes 1,792 bytes of the ROM, in a hole the data already had.

### 12.8. What the core asks at every tick

At every tick the core moved the pair down a row, looked whether it fitted, and most times threw the result away. Now it looks only at the two cells under the pair, and moves it when it falls. A frame of the reference game goes from 11.23 to 11.01 ms, and the late ones from 1298 of 19,838 to 1148 of 19,865, for about 220 bytes of code. The fingerprint is the same.

### 12.9. The late frames

A profile of only the late frames showed most of them to be late by one or two milliseconds, and two causes in common.

- **The petals** cost up to 3 ms while they fly. In a frame in which something happens, a shift, a turn, a landing, they now wait for the next: a sixtieth of a second does not show, a late frame does.
- **The search for the groups** (`Groups::add_rows`, in the core) did all its work in one loop over three arrays, more than the Z80 has registers for. It is now a pass for each array, and a function for the blossoms: a tenth of the time.

| At 60 Hz | Before | After |
|---|---|---|
| the reference game: a frame, mean | 11.01 ms | 10.73 ms |
| late frames | 1148 of 19,865 | 543 of 19,880 |
| the garden people play: a frame, mean | 10.78 ms | 10.45 ms |
| late frames | 1796 of 19,786 | 650 of 19,875 |
| code | 36,487 bytes | 36,654 bytes |

What is left, dearest first: `Groups::collect` when a group blooms, the squares under the pair (`look_at_pair`), the pair's shift in the core. Each is at most 1.2 ms of a late frame. Of the 36,848 bytes of code 194 are free: the next thing to add needs something moved to the far bank first.

### 12.10. One megabyte, and scores that stay

27 December 2026 (ADR 0048, #191).

**The ROM is 1 MB,** 64 banks. Banks 0 and 1 have the code, 2 to 30 the data, 54 the code for the RAM, 55 the far code, 56 to 63 are blank: two sectors of a flash. `tools/place.py` now also sends to the far bank what only the far code reaches.

| | 512 KB | 1 MB, with the saving |
| --- | --- | --- |
| free for the code of pages 1 and 2 and of the RAM | 194 bytes | 954 |
| free in the far bank | 1,009 | 1,276 |
| free for data | about 7 KB | 368 KB |
| the ROM compressed by gzip | 196 KB | 198 KB |
| a frame of the reference game, and the late ones | 10.73 ms, 543 of 19,880 | the same |
| the first picture and the menu, from power-on | 4,313 and 10,207 ms | 4,316 and 10,207 ms |

**The saving,** in openMSX, which has the flash's times: 52 ms for a record, 655 ms when the other sector is erased first, once in 128 records. `make -C msx keep-check` turns the MSX on eight times: on an ASCII16, on an ASCII16-X, with a record cut short, with a full sector and another not quite erased, with nothing but junk. Not tried on a real cartridge.

### 12.11. What crosses the air

Cherry petals in spring, golden specks in summer, red and yellow leaves in autumn, snow in winter: up to eight at a time, all the time, over the whole picture.

- **The Z80 works out nothing.** `hirahira_assets::msx::air` makes the flights: 256 steps a season, each the eight sprites as the V9968's table wants them, 16 KB a season. The game copies a step from the ROM to the VRAM, 64 bytes, every fourth frame. After the last step comes the first, without a jump: 17 seconds.
- **A season begins with an empty air.** Another 16 KB have the entrance: the same steps, with each flight hidden until it comes in from an edge.
- **Behind the tablet.** The flights fade as they come near the score and the next pairs, and are hidden there: it is in the data, and costs nothing. A petal of a gust fades and ends before it.
- **The drawings** are the season's petals and the pollen, already in the VRAM with their colours.
- **Only in frames with nothing else to do**, neither drawing nor a move of the pair. First the step was taken in every frame, by way of the RAM: 670 frames of 19,871 were late, from 558. When only one of the two conditions was asked they were still about 700.
- **The copies to the VRAM** (`rom_out`, `sprites_out`) now go by sixteen `OUTI` in a row, 19 T-states a byte, instead of `OTIR`, 23. It is worth 0.14 ms a frame, for 118 bytes.
- **Looked at frame by frame**, 55,000 of them through the four seasons: no jump, nothing that comes at once in mid-air. The first try blinked at the start of every season, which no picture had shown. In the pause no sprite is left, in the menu only the marker.

| The reference game, at 60 Hz | Before (12.10) | With both buttons (12.4) | With the air |
|---|---|---|---|
| a frame, mean | 10.73 ms | 10.75 ms | 10.79 ms |
| late frames | 543 of 19,880 | 558 of 19,872 | 466 of 19,875 |

The list has 36 sprites left for the blossoms that fall and the group in bloom, from 44. 224 KB stay free for data.

## 13. Risks

| Risk | Note |
| --- | --- |
| The V9968 is rare and young | FPGA cartridges and a MiSTer core; the MSX2++ project was cancelled and rebooted in 2026. The game runs nowhere else; the V9958 machines only see the message |
| One emulator, a fork | buppu3's fork is the only one checked. Its to-do list has the CPU–command conflicts and the collisions of mode 3; the data book leaves HS and the CPU's access windows to be confirmed. Every time here must be confirmed on the hardware |
| The shared palette on SCREEN 8 | every sprite set takes 16 colours from the painting: 7 sets leave 141. More sprite colours, fewer painting colours; line interrupts could change sets by band, like the Amiga's copper |
| The grain of SCREEN 8 | the dithering's grain shows in flat areas up close; a painting of other seasons or arenas may need more colours, or fewer sprite sets |
| The port at 88h | checked only in the fork: the game drives only the VDP it found, but on the hardware the player must look at the cartridge's output |
| The Y8960 has no emulator | no emulator of it is known. openMSX emulates its parts separately (PSG, FM-PAC, MSX-AUDIO, SCC, SFG), but not its OPLL-EX banks, its pans, its second SSG or its system controller. Its ports overlap the built-in PSG's and MSX-MUSIC's |
| The Z80 is slow | 3.58 MHz; the rules and the drawing must share 16.7 ms. The chains of a big bloom may need several frames, hidden by the animation |
| The language | rust-z80 is a young fork with known miscompilations and larger code than SDCC's; the toolchain is pinned and every update must give the reference fingerprint |
| openMSX's accuracy | the times are emulated; Grauw and MSXgl found openMSX "a little too optimistic" about the V9958's VRAM timing |
| The V9968's licence | its RTL forbids commercial use without permission; it matters to whoever ships the chip, not to a ROM that uses it |
| MSXgl's licence | CC BY-SA 4.0: not usable in the proprietary game (ADR 0006) |

## 14. Sources

Checked on the web on 20 and 21 December 2026.

- MSX2++ and the V9968:
  - the [V9968 Technical Data Book](https://github.com/hra1129/V9968_Cartridge/tree/main/doc/manual), English Markdown edition, commit `48d867f`: chapters 2 (ports, palette, LockExtReg), 3 (R#20, R#21, banks), 6 (sprite mode 3), 7 (palette), 10.8 (two VDPs), 11 (VRAM layout and timing);
  - [the V9968 cartridge](https://github.com/hra1129/V9968_Cartridge) (MIT);
  - the openMSX fork with the V9968: [buppu3/openMSX, branch msx2pp](https://github.com/buppu3/openMSX/tree/msx2pp);
  - HRA!'s project: [note.com, 1 October 2026](https://note.com/tallsnow/n/n26bbd5604819?hl=en) and [note.com, 11 October 2026](https://note.com/tallsnow/n/ne5645f24d983?hl=en); the V9968's [features, 2 November 2025](https://note.com/thara1129/n/n7f9f293e6066?hl=en);
  - Nishi's posts: ["cancelled projects, don't keep using the names"](https://x.com/nishikazuhiko/status/2035294526248829278) and ["MSX2++ spec is fixed"](https://x.com/nishikazuhiko/status/2032663456156102858);
  - [the MiSTer core](https://github.com/muhanpong/MSX1_MiSTer/releases/tag/v9968-20261124a).
- The Y8960: its application manual (October 2026), chapters 1, 3 (I/O and memory map), 4 (SSG), 5 (OPLL-EX) and 10 (system controller).
- OCM-PLD and the "MSX++" machines: [msxpp quick reference](https://github.com/cayce-msx/msxpp-quick-ref/wiki), [CPU speeds](https://github.com/cayce-msx/msxpp-quick-ref/wiki/cpu-speeds).
- V9938 and V9958: [MSX2 Technical Handbook, VDP](https://konamiman.github.io/MSX2-Technical-Handbook/md/Chapter4a.html) and [its commands](https://konamiman.github.io/MSX2-Technical-Handbook/md/Chapter4b.html); [V9958 Technical Data Book](https://app.unpkg.com/@nataliapc/mcp-openmsx@1.2.13/files/resources/video/V9958_Technical_Data_Book.md).
- V9978 and V9990: [MSX FAQ, turbo R and MSX3](https://faq.msxnet.org/msxtr.html), [GFX9000 FAQ](https://faq.msxnet.org/gfx9000.html).
- The command engine's speed on the V9958: [map.grauw.nl](https://map.grauw.nl/articles/vdp_commands_speed.php); VRAM timing: [map.grauw.nl](https://map.grauw.nl/articles/vdp_tut.php), [MSXgl's measures](https://aoineko.org/msxgl/index.php?title=VRAM_access_timing).
- Z80 timings: [map.grauw.nl](https://map.grauw.nl/resources/z80instr.php).
- Sound: [the PSG](https://www.msx.org/wiki/PSG_Registers), [MSX-MUSIC](https://www.msx.org/wiki/MSX-MUSIC), [the YM2413](https://en.wikipedia.org/wiki/Yamaha_YM2413).
- Mappers: [msx.org](https://www.msx.org/wiki/MegaROM_Mappers).
- openMSX: [the manual's commands](https://openmsx.org/manual/commands.html), [C-BIOS in openMSX](https://github.com/openMSX/openMSX/blob/master/Contrib/README.cbios); YJK: `yjk2rgb` in [BitmapConverter.cc](https://github.com/openMSX/openMSX/blob/master/src/video/BitmapConverter.cc).
- Toolchains: [jacobly0/llvm-project](https://github.com/jacobly0/llvm-project), [CE-Programming/llvm-project](https://github.com/CE-Programming/llvm-project), [z88dk 2.5](https://github.com/z88dk/z88dk/releases/tag/v2.5), [SDCC](https://sdcc.sourceforge.net/), [MSXgl](https://github.com/aoineko-fr/MSXgl); Rust on the Z80: [an LLVM backend](https://tinycomputers.io/posts/rust-on-z80-from-llvm-backend-to-hello-world.html), [three paths](https://tinycomputers.io/posts/three-paths-to-rust-on-custom-hardware.html), [z80_babel](https://github.com/MartinezTorres/z80_babel).

Not verified:

- an authoritative MSX2++ specification;
- what HS changes on the real V9968;
- the Y8960 on any emulator or hardware;
- whether CE-Programming's LLVM emits plain Z80 code;
- every time of section 11 on real hardware.
