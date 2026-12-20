# 38. HiraHira on the MSX2+: the V9958 in YJK, C and assembler, assets from Rust

## Status

Proposed on 20 December 2026. It is a draft from the night's study, made while the user slept, and nothing in it is accepted. The decisions that are the user's are under "To decide"; the rest follows from them and from the proof of concept in `msx/`. Plan: `docs/plans/msx-port.md`.

## Context

The user asked for a conversion of HiraHira for "MSX2++", "VDP 9978 or whatever it's called".

**"MSX2++" is not a standard.** It names either of two things:

- the 1chipMSX/OCM/SM-X FPGA machines (OCM-PLD firmware), which are MSX2+ machines with a V9958-compatible VDP and a turbo Z80;
- HRA!'s FPGA successor to the turbo R, with the V9968 VDP: the V9958 plus a sprite mode of 16 sprites per line in 15 colours per dot. Its status and name were contested during 2026, and upstream openMSX does not emulate it.

**The V9978**, Yamaha's VDP for an "MSX3" announced in 1990, was never produced. It became the V9990 of the GFX9000 cartridge. HRA! now reuses the name for a future FPGA chip.

As on the Amiga (ADR 0024), the goal is the same game: the same rules, the same blossoms, the seasons' paintings. Rust compiled the core on the 68030 with our LLVM patches. For the Z80 there is no backend in rustc or in upstream LLVM.

The proof of concept of 20 December 2026 boots in openMSX on C-BIOS's MSX2+, at 60 and 50 Hz, from a 128 KB ASCII16 MegaROM. It shows:

- SCREEN 11, with the spring painting in YJK and the field through washi paper inside the kakejiku;
- the ema with the title in EB Garamond;
- ten blossoms converted from the Amiga's full-colour cells and drawn by the command engine;
- eight cherry petals falling as sprites, at one step per frame.

The PSG plays a tune. The screen equals the converter's expected screen. The frame's work (petals and tune) takes 1.8 ms of 16.7; a masked blossom takes 4.5 ms and a plain cell 1.7 ms (plan, section 9).

## Decision (proposed)

- **The baseline machine is an MSX2+ with the V9958,** 128 KB of VRAM and a Z80 at 3.58 MHz. The same ROM runs on the turbo R, on the OCM/SM-X FPGA machines and on V9968 machines, which are V9958-compatible.
- **The screen is SCREEN 11,** 256 × 212:
  - the painting in YJK with YAE, with 16 luminances and chroma shared by four pixels;
  - the field 6 × 12 cells of 16 × 16 from (32, 10);
  - the ema on the right.
- **The blossoms are drawn by the command engine.** Each is two `LMMM` copies from page 1 of the VRAM: a mask with `AND`, then a colour with `OR`. Groups the blossom covers entirely are YJK. The rim pixels are palette pixels that keep the painting's chroma bits.
- **The language is C with SDCC 4.6** for the rules, the menus and the scores, and **Z80 assembler** (`sdasz80`) for what runs every frame: sprites, VDP commands, unpacking, the music player. The rules of `hirahira_core` are rewritten in C, deterministic as in Rust. They are checked against the Rust core with the reference games, on the Mac and in openMSX, with the fingerprint of ADR 0025.
- **The assets come from `hirahira_assets`,** `hirahira-assets msx`, in Rust and tested at 100%. The paintings are reduced for pixels 8/7 wide and encoded in YJK in Oklab. The blossoms come from the Amiga's full-colour cells. The palette is chosen with k-means, and the texts come from EB Garamond.
- **The medium is an ASCII16 MegaROM.** Bank 0 holds the code in page 1, and the data banks are switched into page 2.
- **The emulator is openMSX with the free C-BIOS.** No system ROM of a real machine is used, and none, nor its path, goes into the repository. The proof's check compares the screenshot with the converter's screen and measures the times in emulated time (`make -C msx check`).
- **The work goes under `msx/`,** like `amiga/`, and the converters under `crates/hirahira_assets/src/msx/`.

## To decide

1. **Which machine "MSX2++" means:**
   - the V9958 baseline (recommended);
   - HRA!'s MSX2++ with the V9968 only;
   - the GFX9000's V9990.
2. **The screen:**
   - SCREEN 11 (recommended);
   - SCREEN 12, with smoother skies but no palette pixels;
   - SCREEN 8, which would also run on the MSX2.
3. **The language:**
   - C and assembler with the core rewritten in C (recommended);
   - first a Rust probe on a forked LLVM Z80 backend, as on the Amiga: some 10 GB of disk to build it, an uncertain result;
   - all in assembler.
4. **The falling pair:**
   - hardware sprites OR-ed in two or three layers;
   - whole YJK cells copied with `HMMM`;
   - the pair at 30 Hz.

   Masked blossoms every frame cost too much.
5. **The music:**
   - MSX-MUSIC (OPLL) for the music and the PSG for the effects (recommended);
   - PSG only;
   - SCC on the cartridge.
6. **The medium:**
   - a MegaROM of 256–512 KB, for flash cartridges (recommended);
   - a disk.
7. **50 and 60 Hz:**
   - both, with 6 ticks every 5 frames at 50 Hz (recommended);
   - 60 Hz only.
8. **The field's look:**
   - the painting through washi paper, as in the proof;
   - the desktop's dark veil;
   - plain paper.
9. **The V9968's mode 3 sprites** as a later enhancement, and whether to support the openMSX forks that emulate it.

## Consequences

- **Positive:**
  - one ROM for every MSX2+ and newer machine;
  - the paintings keep their softness in YJK;
  - the assets come from the same Rust code as the Amiga's, and the screen can be checked pixel by pixel against the converter;
  - the toolchain is one Homebrew package (`sdcc`) plus openMSX.
- **Negative:**
  - the rules exist in two languages, Rust and C, and the C must be kept equal by tests;
  - on a 3.58 MHz Z80 the work of a frame must be counted: the falling pair, the bloom and the season change will be spread over frames or done by sprites;
  - 16 palette colours are shared by rims, inks, petals and sprites;
  - the times are emulated, and must be confirmed on real hardware.
- **Not done:**
  - the Rust probe on the Z80, for lack of disk space and time;
  - the V9968 and the V9990 in an emulator;
  - any real machine.
