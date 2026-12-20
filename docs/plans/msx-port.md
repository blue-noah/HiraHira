# Plan: HiraHira on the MSX2+ ("MSX2++")

The user's request of 20 December 2026: a conversion of HiraHira for "MSX2++", "VDP 9978 or whatever it's called". This plan is the night's study and the first proof of concept, made while the user slept; nothing in it is decided yet. The decisions that are the user's are listed in section 1 and in ADR 0038, which is Proposed.

**In short.**

- **What "MSX2++" is.** It is not a standard. Today the name means two things. The first is the 1chipMSX/OCM family of FPGA machines, also called "MSX++": MSX2+ machines with a V9958-compatible VDP and a faster Z80. The second is Takayuki Hara's (HRA!) FPGA successor to the turbo R, announced in 2025–2026, whose VDP is the **V9968**: a V9958 with a new sprite mode of 16 sprites per line in 16 colours. Its name and status are contested (section 2). The **V9978** that the user remembers was Yamaha's VDP for an "MSX3" (1990). It was never sold, and it became the V9990 of the GFX9000 cartridge.
- **The recommended target:** an **MSX2+ with the V9958**, on SCREEN 11. That is 256 × 212 with the painting in YJK, thousands of colours, and the rims of the blossoms and the letters in the 16-colour palette. It runs on every MSX2+, every turbo R, every OCM/SM-X FPGA machine and, since the V9968 is compatible with the V9958, on HRA!'s MSX2++. The V9968's sprites can be an enhancement later. The V9990 is not recommended (section 4).
- **The toolchain:** C with **SDCC 4.6**, and the hot paths in Z80 assembler (`sdasz80`). The rules of `hirahira_core` are rewritten in C and checked against the Rust core with the reference games. The assets are made by our Rust `hirahira_assets`, as for the Amiga. **Rust on the Z80 is not ready**: there is no Z80 target in rustc, and the LLVM Z80 forks serve the eZ80 of the TI calculators. The few Rust-on-Z80 experiments stop at "hello world" (section 6).
- **The proof of concept works.** It is in `msx/`. A 128 KB ASCII16 MegaROM boots in openMSX on C-BIOS's MSX2+, at 60 and 50 Hz. It shows:
  - the spring painting in YJK;
  - the field of washi paper in the kakejiku;
  - the ema with "HiraHira" in EB Garamond;
  - ten blossoms converted from the Amiga's full-colour cells, drawn at run time by the command engine;
  - eight cherry petals falling as hardware sprites, one step per frame.

  The PSG plays a tune in the yo scale. The screen is the converter's expected screen. The petals and the tune take 1.8 ms a frame; a masked blossom takes 4.5 ms and a plain cell 1.7 ms (section 9).

![The proof of concept in openMSX, C-BIOS MSX2+, 60 Hz](msx/poc-msx2plus.png)

## 1. Decisions for the user

| # | Decision | Recommendation | Alternatives |
| --- | --- | --- | --- |
| 1 | Which machine is "MSX2++" | the V9958 MSX2+ as the baseline, which every newer machine runs | HRA!'s MSX2++ with the V9968 as the only target; the GFX9000 (V9990) |
| 2 | The screen | SCREEN 11: YJK painting, palette rims (section 8) | SCREEN 12 (finer painting, no palette pixels); SCREEN 8 (256 fixed colours, also on the MSX2) |
| 3 | The language | C with SDCC and assembler for the hot paths; the core rewritten in C and checked against Rust | a Rust probe first, as on the Amiga (section 6); all assembler |
| 4 | The falling pair | hardware sprites in two layers, or whole YJK cells copied with HMMM (section 8) | masked blossoms every frame, which costs too much (section 9) |
| 5 | The music | MSX-MUSIC (OPLL) for the music, the PSG for the effects | PSG only, which every MSX has; SCC on the cartridge |
| 6 | The medium | an ASCII16 MegaROM of 256–512 KB, played from a flash cartridge on real machines | disk (MSX-DOS), which C-BIOS boots only from its newer versions |
| 7 | 50 or 60 Hz | both; the core runs at 60 ticks per second, at 50 Hz 6 ticks every 5 frames as on the Amiga | 60 Hz only, like the Japanese machines |
| 8 | The field's look | the painting through washi paper, as in the proof | the painting through the desktop's dark veil; plain paper |

## 2. What "MSX2++" means today

The name has no specification of the MSX Association behind it; it is used for two things.

**1chipMSX, OCM-PLD and the "MSX++" machines.** These are FPGA machines running KdL's OCM-PLD firmware: the 1chipMSX, the Zemmix Neo, the SX-1, the SM-X, the SX|2, the SX-lite and the SX-E. The firmware is at version 3.9.2, released on 29 June 2025.

- **The machine.** They are MSX2+ machines with a V9958-compatible VDP. The Z80 runs at 3.58 MHz, at 5.37 MHz ("Turbo Pana") or at custom speeds from 4.10 to 8.06 MHz. 8.06 MHz is the speed at power-up; it comes from a 10.74 MHz CPU that is slowed down.
- **No extended VDP.** No source was found for a "VDP++" or a 16-sprites-per-line mode in OCM-PLD itself.

**HRA!'s MSX2++.** It is a what-if successor to the turbo R, on FPGA, led by Takayuki Hara with the support of Kazuhiko Nishi.

- **Its parts, as announced:** an "R80" CPU, 4 MB of RAM, a Y8960 sound chip and the **V9968** VDP. A Geo3D geometry coprocessor is also announced.
- **Its status is unstable.** In March 2026 the project was announced as cancelled, and Nishi asked people to stop using the names MSX2++ and MSX2#. The project was rebooted by October 2026. HRA!'s roadmap is: MSX2++ with the V9968, then an "MSXturboR+" with a "V9978", a new FPGA chip that only reuses Yamaha's old name.
- **The V9968 has the V9958's screen modes, plus:**
  - sprite mode 3: 16 sprites per line, 64 planes, 15 colours plus transparent per dot, each sprite with one of 16 palettes, patterns from 16 × 16 to 16 × 128, scaling;
  - palettes of 16 out of 32 768 colours, and SCREEN 8 with 256 of 32 768;
  - 256 KB of VRAM in expansion mode;
  - new commands: rotate and scale (`LRMM`), `LFMC` and `LFMM`;
  - an interrupt at the end of a command.
- **Where it exists.**
  - It exists as a Tang Nano 20K cartridge and as an RP2350 cartridge, and in a MiSTer core.
  - **Upstream openMSX does not emulate it**; three forks do.
  - The licence is unclear: the repository says MIT, while the RTL header forbids commercial use without permission.

**The Yamaha V9978.** Yamaha and ASCII announced it in 1990 for the "MSX3", with bitmaps up to 768 × 240 and up to 32 768 colours. It was never produced. Without its compatibility with the older VDPs it became the **V9990**, the E-VDP-III, sold in the Sunrise GFX9000 cartridge.

So "VDP 9978" today means either the chip that never was or HRA!'s future one. The concrete "MSX2++" target with a new VDP is the V9968.

## 3. The targets compared

| | V9938 (MSX2) | **V9958 (MSX2+)** | V9968 (HRA!'s MSX2++) | V9990 (GFX9000) |
| --- | --- | --- | --- | --- |
| Bitmap screens | 256 × 212 at 16 of 512 (SCREEN 5), 256 at 256 fixed (SCREEN 8), 512 × 212 at 16 or 4 | as V9938, plus **YJK**: 19 268 colours (SCREEN 12), 12 499 + 16 palette colours (SCREEN 10/11) | as V9958; palettes from 32 768 | 256 × 212 up to 32 768 colours (B1, BD16), up to 640 × 480, YJK/YUV too; tiles P1 (two layers) and P2 |
| Palette | 16 of 512 (3 bits per channel) | the same | 16 of 32 768, 16 palette sets for the sprites | 64 of 32 768 |
| Sprites | mode 2: 32, 8 per line, 16 × 16, one colour per line, 3/7/15 by OR-ing | the same | **mode 3: 64, 16 per line, 15 colours per dot**, up to 16 × 128, scaled | P modes: 125, 16 per line, 16 × 16, 15 colours; B modes: two 32 × 32 cursors |
| VRAM | 128 KB | 128 KB | 128 KB, 256 KB extended | 512 KB |
| Scrolling | vertical (R#23), adjust (R#18) | plus horizontal by the pixel (R#26/27) | the same | X and Y by the pixel, two layers in P1 |
| Command engine | in SCREEN 5–8: `HMMM`, `LMMM`, `HMMV`... | in all screens (`CMD` bit) | plus rotate/scale; faster mode optional | its own blitter |
| Where | every MSX2 | every MSX2+, turbo R, 1chipMSX/OCM/SM-X | FPGA cartridges and MiSTer, few | rare cartridges and clones (Powergraph, GFX-NINE, TRH9000) |
| openMSX | yes | yes, C-BIOS MSX2+ | forks only | `-ext gfx9000`, less complete |

**Speed of the command engine** (map.grauw.nl, bytes per frame in screens 5–12, 50/60 Hz):

- with sprites on and 212 lines: `HMMM` 3552 / 2784, `HMMV` 7040 / 5632, `LMMM` 1232 / 976, `LMMV` 1696 / 1344, `YMMM` 4192 / 3168;
- `HMMM` with the sprites off: 4384 / 3616, and with the screen blanked: 4512 / 3776.

Our own measures agree with these (section 9).

**The CPU.**

- **The Z80.** It runs at 3.58 MHz with one wait state at each opcode fetch: `OUTI` takes 18 T-states, `OTIR` 23 per byte.
- **The turbo R's R800** runs at 7.16 MHz, with many one-cycle instructions and a multiplier. It is about 4× a Z80 by one account and "like a 28.6 MHz Z80" by another, but only from RAM. The VDP's I/O ports are slowed for it: at least about 62 cycles between two accesses.
- **Turbo Z80s:** the Panasonic FS-A1WSX switches to 5.37 MHz, and the OCM machines run up to 8.06 MHz.
- **The VRAM.** The V9938 and the V9958 need 15 T-states between VRAM accesses in the bitmap screens, so `OTIR` is safe even with the screen on. openMSX checks it in our proof (section 9).

**RAM:**

- the MSX2+ has at least 64 KB with a memory mapper;
- the turbo R has 256 KB (FS-A1ST) or 512 KB (FS-A1GT);
- C-BIOS MSX2+ in openMSX has 512 KB.

**Sound.**

- **The PSG** (AY-3-8910 / YM2149, 1.79 MHz): three square-wave channels, noise and an envelope. It is the only sound every MSX has.
- **MSX-MUSIC** (YM2413, OPLL): 9 FM channels, or 6 plus 5 drums, with 15 fixed instruments and one of our own. It is optional in the MSX2+ standard, but built into nearly all MSX2+ machines and every turbo R, and into C-BIOS MSX2+ (port 7Ch).
- **On cartridges:** the SCC (5 wavetable channels), MSX-AUDIO and the MoonSound (OPL4).

**Storage.**

- **MegaROMs.** ASCII16 has 16 KB banks switched at 6000h and 7000h, up to 2 MB. ASCII8 and Konami have 8 KB banks, and Konami SCC adds the SCC.
- **Disks:** 720 KB.
- **On real machines** homebrew ROMs run from flash cartridges, such as the MegaFlashROM SCC+ SD and the Carnivore2.

## 4. The recommendation

**The baseline is the MSX2+ with the V9958, on SCREEN 11; the code is written so that the V9968's sprites can come later.** The reasons:

- **The machines that exist.** The V9958 is in every MSX2+ and turbo R. The OCM/SM-X FPGA machines are what most people play homebrew on today, and they are MSX2+ machines. HRA!'s MSX2++ is compatible with it. One ROM runs on all of them.
- **YJK is made for HiraHira's paintings.** The seasons' paintings are soft and painterly, with large areas of close colours. YJK keeps their thousands of colours, at the cost of colour shared by four pixels; that does not show in a watercolour, as the proof shows. On SCREEN 5 (16 colours) or SCREEN 8 (256 fixed) a painting would need heavy dithering.
- **YAE gives what YJK lacks.** The sharp edges of the blossoms and the letters are drawn as palette pixels, which keep the colour of the painting's other pixels in the same group (section 8).
- **The V9968 is an enhancement, not a base.** Its sprite mode 3 would give the falling pair and the petals their full colours. But the hardware is rare, its name and its licence are unsettled, and upstream openMSX does not emulate it. When it settles, the same game can use mode 3 sprites where it finds them, if the V9968 can be told apart from a V9958 at start: not checked yet.
- **The V9990 is not recommended.** The cartridge is rare and has its own video output. It has nothing in common with the V99x8, so it would need a second renderer. Its blitter has no published speed and is called slow in the forums. HiraHira would look better on it, as a 15-bit bitmap with 125 sprites, but for very few players.
- **On a plain MSX2 (V9938)** the game could run on SCREEN 8, with the painting reduced to 256 fixed colours and dithered. That is possible later, not now.

**How HiraHira looks on each.**

| | The painting | The field and the scroll | The blossoms | The falling petals |
| --- | --- | --- | --- | --- |
| V9938, SCREEN 8 | 256 fixed colours, dithered: grainy | the paper in fixed colours | 16 × 16 in 256 colours, fine | sprites with one colour per line |
| **V9958, SCREEN 11** | YJK, soft and close to the desktop's; at most 16 luminances, the rest dithered | the painting through the paper, silk and rods | inner groups in YJK, the rims in 11 palette colours | sprites in palette colours, one colour per line, two shades |
| V9968 | as V9958, palettes from 32 768 | as V9958 | as V9958, the falling pair in mode 3 sprites | 15 colours per dot, 16 per line: the desktop's petals |
| V9990 | 15-bit, the best | a tile layer over the bitmap | 15 colours each, as sprites too | 125 sprites |

## 5. The proof of concept

In `msx/`, like `amiga/`, and `crates/hirahira_assets/src/msx/`.

| File | What it does |
| --- | --- |
| `msx/Makefile` | `make poc`, `make run`, `make check`, `make clean` |
| `msx/poc/crt0.s` | the cartridge header ("AB"), page 2 on the cartridge's slot with `ENASLT`, the C data |
| `msx/poc/main.c` | SCREEN 11, the loading, the blossoms and the texts by the command engine, the petals and the tune |
| `msx/poc/vdp.s` | `OTIR` to the VRAM, the petals' step in assembler, `mark()` for the measures |
| `msx/tools/poc.tcl` | the openMSX script of `make check`: screenshots, tune, times |
| `crates/hirahira_assets/src/msx/` | `scene` (the screen, the painting, kakejiku and ema), `yjk` (YJK and YAE), `sheet` (blossoms, texts, palette, petals), `mod` (the data banks, `assets.h`, `expected.png`) |

```sh
brew install sdcc            # SDCC 4.6.0; openMSX (21.0 or 22.0) brings C-BIOS
make -C msx poc              # msx/build/hirahira-poc.rom, 128 KB ASCII16
make -C msx run              # in openMSX, C-BIOS MSX2+ at 60 Hz; MACHINE=C-BIOS_MSX2+_EU for 50 Hz
make -C msx check            # screenshots, tune, times; the screen compared with the converter's
```

**The ROM.**

- **Bank 0** holds the code: 2.4 KB of 16. It sits in page 1 for the whole run.
- **Banks 1–4** hold the data, switched into page 2. They are the painting, 256 × 212 = 54 272 bytes, and the sheet, 256 × 44 = 11 264 bytes, together exactly 64 KB.
- **No system ROM is used.** C-BIOS is free and comes with openMSX. No ROM of a real machine is used, and none, nor its path, goes into the repository.

**What it does.**

1. **The screen.** It sets SCREEN 11 by the VDP's registers, not the BIOS: G7 with `YJK` and `YAE` in R#25, 212 lines, 60 or 50 Hz as the BIOS says (MSX ID at 002Bh). It loads the palette.
2. **The loading.** With the screen off, it copies the painting into page 0 and the sheet into the last 44 rows of page 1, with `OTIR`.
3. **The blossoms and the texts.** It draws ten blossoms in the field, the next pair in the ema and the two texts, with two `LMMM` each from page 1: the mask with `AND`, then the colour with `OR` (section 8).
4. **The petals.** It puts the eight petals' patterns, eight turns of a cherry petal, and their colours, light above and deep below, into the sprite tables at F000h–FA7Fh of page 0, as SCREEN 8 has them.
5. **Every frame,** after `HALT`:
   - the petals move, in 8.8 fixed point, swaying with a sine table and turning every 8 frames;
   - their 33 attribute bytes go to the VRAM;
   - the PSG's two voices step: the melody and the bass, plucked by lowering the volume one step every four frames.

**What was checked.**

- **The screen is the converter's.** `make check` takes openMSX's raw screenshot without sprites, cuts the 256 × 212 out of the border at (36, 14) and compares it with `expected.png`, the converter's own decoding of the same bytes after the same `AND` and `OR`: 0 different pixels. openMSX's DAC is a few levels brighter than our linear 5-to-8-bit mapping, at most 10 of 255, so the comparison allows 4%. Without that tolerance the pixels differ only in brightness, never in place: at (36, 14) every pixel is within 3%.
- **Sprites in the YJK screens take the palette's colours.** It shows in the screenshots: the petals are the palette's pinks.
- **No VRAM access is lost.** openMSX ran with `too_fast_vram_access real`, and its callback counted 0 accesses too fast, with `OTIR` at 23 T-states and the screen on.
- **The tune is in the recording.** `build/tune.wav` has the PSG playing from the start of the proof.
- **Both machines work:** C-BIOS_MSX2+ (60 Hz) and C-BIOS_MSX2+_EU (50 Hz).

![The converter's expected screen, without sprites](msx/poc-expected.png)

## 6. The toolchain

**Rust, as on the Amiga, is not possible today.**

- **No backend.** Upstream LLVM and rustc have no Z80 backend.
- **The LLVM forks serve the eZ80.** jacobly0's fork had its last commit in December 2023; the continuation is CE-Programming's `z80` branch, active in December 2026, which serves the TI-84 Plus CE. Whether it emits plain Z80 code without eZ80 instructions is not documented. z88dk 2.5 (November 2026) brings "a preview of llvm-z80".
- **What Rust on the Z80 has reached:**
  - **An LLVM backend of one's own** (tinycomputers.io, December 2025): `core` does not compile; a `no_std` program compiled to Thumb IR and moved to the Z80 gave a 39-byte "hello world"; `compiler_builtins` needed 169 GB of RAM.
  - **Rust to C with Eurydice, then SDCC** (February 2026): a small program, with a subset of Rust.
  - **z80_babel** (2022): Rust to AVR IR, then to C with llvm-cbe, then to SDCC, as far as an MSX ROM, but without `core`.
- **A probe like the Amiga's** (compile `hirahira_core` and play the reference game) would mean building a forked LLVM. It needs some 10 GB of disk and hours: not possible tonight, with 10 GB free. It is option (b) of decision 3.
- **Even if it compiled,** the core would run on a 3.58 MHz Z80 with 16-bit registers, and its `u32` xorshift and its loops would cost far more than in C written for the Z80.

**C with SDCC, and assembler, is the way that works today.**

- **SDCC 4.6.0** (June 2026, `brew install sdcc`) compiles C11 for the Z80, also for the R800. Since 4.2 its calling convention passes arguments in registers (`__sdcccall(1)`): the first 8-bit argument in A, 16-bit in HL, the second in L or DE, the result in A or DE. Its assembler, `sdasz80`, links with the C, which is why it was chosen over sjasmplus, which is not in Homebrew.
- **Its code is slow.** With the petals' step in C the frame's work took 2.9 ms in a first version and 4.5 ms in a second, SDCC keeping the locals on IX. With the same loop in assembler, the petals and their VRAM write take 1.3 ms and the whole frame 1.8 ms. So:
  - **in assembler:** what runs every frame or per pixel: the sprites, the VDP's commands, the unpacking, the music player;
  - **in C:** what runs once per tick or per event: the rules, the menus, the scores.
- **z88dk 2.5** has an MSX target with ROM output and its own libraries. It is a heavier framework than we need. **MSXgl** 1.6.0 (November 2026) is complete (VDP, PSG, MSX-MUSIC, SCC, players, mappers), but its licence is CC BY-SA 4.0. Under our proprietary licence (ADR 0006), share-alike code cannot go into the game, so it is a reference to read, not a dependency.

**The rules in C, checked against Rust.**

- **The port.** `hirahira_core` is about 1 600 lines without tests, deterministic, without allocations, `no_std`. Its comments already speak of being "easy to rewrite on Amiga and MSX".
- **The C core is checked as the Amiga's Rust core was:**
  - on the Mac, the C core compiled for the host plays the reference game (seed 2026, 20 000 ticks), and its fingerprint must be Rust's;
  - in openMSX, the ROM plays it by itself and writes the fingerprint where the script reads it.
- **The differences between C and Rust** (overflow, signed shifts, `%` with negatives) are caught by many more seeds than one.

**The emulator.**

- **openMSX** is installed: 21.0 here, 22.0 in Homebrew. Its C-BIOS 0.29 machines boot cartridges only; the MSX-DOS machines are in C-BIOS 0.33 and later, in openMSX's main branch.
- **Running it from a script:**
  - with `-script`, the Tcl commands `screenshot -raw [-no-sprites]`, `debug set_bp`, `machine_info time`, `record start -audioonly` and `after time`;
  - `set vsync off` is needed when the display sleeps, otherwise openMSX waits for it and stops;
  - `set renderer none` runs without a window, but then takes no screenshots.
- **Checks still to do:** the V9968 with one of the openMSX forks; the measures on a real MSX2+ or on an SM-X.

## 7. The assets

`hirahira-assets msx <painting> <blossom cells> <out>`, in `crates/hirahira_assets/src/msx/`, tested at 100% like the rest.

**The painting.**

- **The crop.** It is cut to the shape of the MSX screen: 256 pixels each 8/7 as wide as tall, by 212 lines. At 5.37 MHz per pixel against 6.14 for a square pixel on NTSC, that is about 1.38 : 1. It is reduced with Lanczos in linear light, with the Amiga's resampler.
- **The paper.** The field is covered with washi paper at 62%, as the desktop covers it with its veil.
- **The scroll and the ema** are painted on top: the silk of the season around the field, the lacquered rods and the ema's wood.
- **The encoding** is YJK with YAE, group by group:
  - the chroma is searched around the group's mean, ±3 on J and K;
  - each pixel then takes the best of the 16 even luminances, measured in Oklab;
  - the error goes on to the next pixels at half Floyd–Steinberg.

**The blossoms.**

- **The source** is the Amiga's full-colour cells, `assets/build/amiga/cells/blossoms-<season>.png`. They are the desktop's rigs reduced and outlined, so the MSX has the same flowers.
- **The cell.** Each blossom is reduced from 40 to 16 pixels with the exact area.
- **The coverage.** A pixel belongs to the blossom from half coverage.
- **Each blossom becomes a stamp, a mask and a colour:**
  - groups of four pixels covered entirely become YJK, over the field's mean colour;
  - the other covered pixels become palette pixels with the YAE bit;
  - the palette has transparent black, two inks, two petal pinks and 11 rim colours, chosen with the Amiga's k-means in Oklab among the rim pixels of the six blossoms.

**The texts** are EB Garamond, with the Amiga's rasteriser, squeezed by 7/8 for the wide pixels, in two inks, palette pixels only.

**The petals** are drawn in the code: an ellipse narrowing at one end, with the cherry's notch, in eight turns over half a circle, 16 × 16 at one bit per pixel.

**`expected.png`** is the screen the proof must show, decoded with openMSX's formula:

```text
R = Y + J    G = Y + K    B = (5Y − 2J − K + 2) / 4
```

clamped between 0 and 31 (`yjk2rgb` in openMSX's `BitmapConverter.cc`).

**For the game,** the same pieces will make:

- four paintings per arena;
- the six blossoms of each season in all their frames: the six of the sheet and the sway frames;
- the frost, the digits and the fonts, as on the Amiga.

The paintings will be packed with an LZ whose decoder fits in Z80 assembler. The Amiga's LZ (`pack.rs`) or ZX0 are both candidates; the Amiga's has the advantage that its encoder and its tests are already ours. A painting is 54 KB raw, about 3½ banks; packed, four seasons should fit in 256 KB with the rest.

## 8. The screen per mode

**SCREEN 11 (V9958), the proof and the recommendation.** 256 × 212. All coordinates are in `crates/hirahira_assets/src/msx/scene.rs`.

| Piece | Where | Note |
| --- | --- | --- |
| Field | 6 × 12 cells of 16 × 16, 96 × 192 from (32, 10) | x on a multiple of 4: each cell is whole YJK groups |
| Kakejiku | silk 3 pixels around the field, rods 3 rows above and below, 4 pixels past the silk | in the painting |
| Ema | 84 × 96 from (156, 40), roof 8 rows | title, machine, next pair at (188, 84); score and level to come |
| VRAM page 0 | the screen, 0–D3FFh; the sprite tables F000h–FA7Fh | |
| VRAM page 1 | the painting kept clean (rows 0–211), the sheet (rows 212–255) | the clean painting is for erasing cells, not yet in the proof |

**How a blossom is drawn over YJK.** A YJK group shares its colour, J and K, across its four bytes, in their three low bits. A blossom that covers a group entirely brings its own chroma. A blossom that covers only part of a group must leave the chroma bits alone: its pixels become palette pixels, `colour << 4 | 08h`, with the three low bits of the byte under them. The command engine does it in two copies:

```text
LMMM mask   → screen, AND    (00h: the whole group is the blossom's; 07h: a rim pixel; FFh: the painting)
LMMM colour → screen, OR     (YJK bytes; palette index and YAE bit; 00h)
```

The same two copies serve the letters. The operation is idempotent, so drawing a blossom again over itself changes nothing, which the proof uses to measure it.

**The falling pair** cannot be drawn that way every frame. Two masked blossoms and the erasing of their old place cost about 11 ms of a 16.7 ms frame (section 9). The ways out, decision 4:

- **Hardware sprites.** Each blossom is two or three sprites OR-ed together (3 or 7 colours per line), for 4 to 6 of the 8 per line. The petals must then stay off the pair's lines, or flicker. On the V9968 there is mode 3, with 15 colours per dot.
- **Whole cells.** The pair is drawn as two whole YJK cells, the painting under them included, made for each column and row: `HMMM` copies a cell in 1.7 ms. Erasing it means copying the clean painting from page 1, again with `HMMM`.
- **At 30 Hz.** The pair moves every second frame, with the drawing spread over two.

**SCREEN 12** is the same layout with 32 luminances instead of 16, so smoother skies, but every pixel is YJK. The blossoms' rims would bleed their colour into the painting's group, unless the field is flat paper.

**SCREEN 8** (V9938) is the same layout in 256 fixed colours (3-3-2), the painting dithered. The sprites have 16 fixed colours, not the palette.

**V9990, B1 at 256 × 212, BD16** is the same layout in 15 bits. The blossoms are sprites of P1, or a tile layer over the bitmap.

## 9. The measures

In openMSX 21.0, C-BIOS MSX2+ (60 Hz) and C-BIOS MSX2+_EU (50 Hz), Z80 at 3.58 MHz, emulated time between two calls to `mark()` (`make check`, `build/timing.txt`):

| Work | 60 Hz: mean / max | of a 16.65 ms frame | 50 Hz: mean / max | of a 19.93 ms frame |
| --- | --- | --- | --- | --- |
| Loading 64 KB into the VRAM, screen off, `OTIR` | 488 ms | | 488 ms | |
| A frame's work: petals and tune | 1.81 / 2.69 ms | 16.2% | 1.81 / 2.69 ms | 13.5% |
| of which the 8 petals (assembler step, 33 bytes to the sprite attributes) | 1.30 / 1.32 ms | 7.9% | 1.30 / 1.32 ms | 6.6% |
| of which the tune, two PSG voices in C | 0.50 / 1.39 ms | 8.4% | 0.51 / 1.39 ms | 7.0% |
| One blossom 16 × 16, `LMMM` `AND` + `LMMM` `OR`, sprites on | 4.51 / 4.61 ms | 27.7% | 4.04 / 4.20 ms | 21.1% |
| One cell 16 × 16, `HMMM` | 1.74 / 2.01 ms | 12.1% | 1.52 / 1.52 ms | 7.6% |

- **The command engine runs while the CPU works.** The times of the blossom and of the cell are spent waiting for the VDP, and can be spent on the rules instead.
- **`LMMM` takes 2.6 times as long as `HMMM`.** That agrees with Grauw's measures (976 against 2784 bytes a frame at 60 Hz). Our blossom moves 512 bytes, with two command set-ups, in 4.5 ms; Grauw's speed would give 8.7 ms per 512 bytes of `LMMM` alone. The difference has not been explained; it may come from openMSX or from which pixels the `AND` and the `OR` skip.
- **What the numbers say for the game:**
  - the petals and the music fit easily;
  - the core's tick in C has still to be measured;
  - the falling pair must not be masked blossoms every frame (decision 4);
  - the bloom of a chain, with many cells at once, will be spread over frames, as on the Amiga.
- **The same loop in C,** before it moved to assembler, took 2.9 and 4.5 ms for the frame's work, in two versions. SDCC keeps the locals on IX; the petals in assembler are two to three times faster.

## 10. Phases

| Phase | What | How it is checked |
| --- | --- | --- |
| 0 (done) | the study and the proof of concept | `make -C msx check`: the screen equal to the converter's, the times |
| 1 | decisions 1–8 with the user; ADR 0038 accepted | |
| 2 | the core in C: rules, random, pairs, chains; on the Mac and in openMSX | the reference game's fingerprint equal to Rust's, many seeds |
| 3 | the game screen: the field drawn from the core, the falling pair (decision 4), the ema with score and next pairs, the digits | screenshots against the converter's; times per frame |
| 4 | controls: keyboard and joystick (`GTSTCK`/`GTTRIG` or the PSG's ports), 60 ticks per second, 6 every 5 frames at 50 Hz | the reference game played by its buttons |
| 5 | the four seasons of the garden: packed paintings, the season change (a wave of the palette, or a fade by YJK luminance), the bloom and the petals of a chain | the season change in openMSX at 50 and 60 Hz |
| 6 | music and effects: PSG, then MSX-MUSIC (decision 5), from the desktop's music rearranged | recordings from openMSX |
| 7 | menu, question before quitting, high scores (SRAM on the cartridge or none) | as on the desktop |
| 8 | real machines: an MSX2+ or a turbo R, and an SM-X, from a flash cartridge | |
| 9 (optional) | the V9968: mode 3 sprites for the falling pair and the petals, detected at start | an openMSX fork with the V9968, then the hardware |

## 11. Risks

| Risk | Note |
| --- | --- |
| The Z80 is slow | 3.58 MHz; the rules in C and the drawing must share 16.7 ms. The chains of a big bloom may need several frames, hidden by the animation. The turbo R's R800 and the 8 MHz FPGA machines have time to spare |
| The core in two languages | the C core can drift from Rust: the reference games on many seeds, on the Mac and in openMSX, at every change of `hirahira_core` |
| The YJK's 16 luminances | the smooth skies of SCREEN 11 band without dithering; with dithering they are grainy at 16 levels. SCREEN 12 has 32 levels but no palette pixels |
| 16 palette colours | shared by the blossoms' rims, the inks, the petals and the sprites: the six blossoms of a season must agree on 11 colours. A palette per season, changed at the season change, helps; line interrupts could split it |
| Sprites, 8 per line | the falling pair and the petals compete on the same lines |
| "MSX2++" is not settled | HRA!'s project was cancelled and rebooted in 2026, and its name was disowned by Nishi in March; the baseline does not depend on it |
| openMSX's accuracy | the times are emulated; Grauw and MSXgl found openMSX "a little too optimistic" about VRAM timing. They must be confirmed on a real machine |
| The V9968's licence | the RTL forbids commercial use without permission; it matters only if we ship its emulation, not for a ROM that uses it |
| C-BIOS | cartridges only in openMSX 22.0; a disk version needs C-BIOS 0.33+ or a real BIOS, which never goes into the repository |
| MSXgl's licence | CC BY-SA 4.0: not usable in the proprietary game (ADR 0006) |

## 12. Sources

Checked on the web on 20 December 2026.

- MSX2++ and the V9968:
  - HRA!'s project: [note.com, 1 October 2026](https://note.com/tallsnow/n/n26bbd5604819?hl=en) and [note.com, 11 October 2026](https://note.com/tallsnow/n/ne5645f24d983?hl=en);
  - Nishi's posts: ["cancelled projects, don't keep using the names"](https://x.com/nishikazuhiko/status/2035294526248829278) and ["MSX2++ spec is fixed"](https://x.com/nishikazuhiko/status/2032663456156102858);
  - the V9968: [features, HRA!'s note, 2 November 2025](https://note.com/thara1129/n/n7f9f293e6066?hl=en), [Programmer's Manual (screen modes), English](https://andresdepedro.com/msx/v9968_programmers_manual_screen_mode_EN.pdf), [the cartridge](https://github.com/hra1129/V9968_Cartridge), [the MiSTer core](https://github.com/muhanpong/MSX1_MiSTer/releases/tag/v9968-20261124a) and [the commands](https://www.msx.org/forum/msx-talk/hardware/v9968-programmers-manual-translated-to-english).
- OCM-PLD and the "MSX++" machines: [msxpp quick reference](https://github.com/cayce-msx/msxpp-quick-ref/wiki), [CPU speeds](https://github.com/cayce-msx/msxpp-quick-ref/wiki/cpu-speeds).
- V9938: [Wikipedia](https://en.wikipedia.org/wiki/Yamaha_V9938), [MSX2 Technical Handbook, VDP](https://konamiman.github.io/MSX2-Technical-Handbook/md/Chapter4a.html) and [its commands](https://konamiman.github.io/MSX2-Technical-Handbook/md/Chapter4b.html).
- V9958: [Technical Data Book](https://app.unpkg.com/@nataliapc/mcp-openmsx@1.2.13/files/resources/video/V9958_Technical_Data_Book.md), [Wikipedia](https://en.wikipedia.org/wiki/Yamaha_V9958).
- V9978 and V9990: [MSX FAQ, turbo R and MSX3](https://faq.msxnet.org/msxtr.html), [V9990 Programmer's Manual](https://unpkg.com/@nataliapc/mcp-openmsx@1.2.13/resources/video/V9990_Programmers_Manual_Banzai.html), [GFX9000 FAQ](https://faq.msxnet.org/gfx9000.html).
- The command engine's speed: [map.grauw.nl](https://map.grauw.nl/articles/vdp_commands_speed.php).
- VRAM timing: [map.grauw.nl](https://map.grauw.nl/articles/vdp_tut.php), [MSXgl's measures](https://aoineko.org/msxgl/index.php?title=VRAM_access_timing).
- Z80 and R800 timings: [map.grauw.nl](https://map.grauw.nl/resources/z80instr.php), [the R800](https://en.wikipedia.org/wiki/R800), [openMSX's turbo R VDP I/O](https://github.com/openMSX/openMSX/blob/master/doc/internal/turbor-vdp-io.txt).
- Sound:
  - the PSG: [msx.org](https://www.msx.org/wiki/PSG_Registers);
  - MSX-MUSIC: [msx.org](https://www.msx.org/wiki/MSX-MUSIC) and [the YM2413 on Wikipedia](https://en.wikipedia.org/wiki/Yamaha_YM2413);
  - the MSX2+ standard: [msx.org](https://www.msx.org/wiki/MSX2+);
  - C-BIOS MSX2+: [its machine configuration](https://github.com/openMSX/openMSX/blob/master/Contrib/cbios/C-BIOS_MSX2+.xml).
- Mappers: [msx.org](https://www.msx.org/wiki/MegaROM_Mappers).
- openMSX: [22.0](https://github.com/openMSX/openMSX/releases/tag/RELEASE_22_0), [the manual's commands](https://openmsx.org/manual/commands.html), [C-BIOS in openMSX](https://github.com/openMSX/openMSX/blob/master/Contrib/README.cbios); YJK: `yjk2rgb` in [BitmapConverter.cc](https://github.com/openMSX/openMSX/blob/master/src/video/BitmapConverter.cc).
- Toolchains:
  - LLVM Z80 forks: [jacobly0/llvm-project](https://github.com/jacobly0/llvm-project), [CE-Programming/llvm-project](https://github.com/CE-Programming/llvm-project);
  - compilers and assemblers: [z88dk 2.5](https://github.com/z88dk/z88dk/releases/tag/v2.5), [SDCC](https://sdcc.sourceforge.net/), [sjasmplus](https://github.com/z00m128/sjasmplus/releases), [MSXgl](https://github.com/aoineko-fr/MSXgl);
  - Rust on the Z80: [an LLVM backend](https://tinycomputers.io/posts/rust-on-z80-from-llvm-backend-to-hello-world.html), [three paths](https://tinycomputers.io/posts/three-paths-to-rust-on-custom-hardware.html), [z80_babel](https://github.com/MartinezTorres/z80_babel).

Not verified:

- an authoritative MSX2++ specification;
- whether the Yamaha V9978 was ever sampled;
- the V9990 blitter's speed;
- whether CE-Programming's LLVM emits plain Z80 code;
- which LLVM is z88dk's "llvm-z80 preview";
- the FS-A1WX's turbo;
- the R800's real speed-up (4× or 8× depending on the source);
- every time of section 9 on a real machine.
