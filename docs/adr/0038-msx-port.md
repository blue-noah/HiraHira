# 38. HiraHira on the MSX2++: the V9968 on SCREEN 8, sprites of mode 3, game and assets in Rust

## Status

Accepted on 22 December 2026. Proposed on 20 December and revised on 21 December with the user's decisions; on 22 December, after the Rust probe on the Z80, the user chose the last open one, the language. Plan: `docs/plans/msx-port.md`.

## Context

The user asked for a conversion of HiraHira for "MSX2++", "VDP 9978 or whatever it's called". The study of 20 December 2026 found two meanings of the name:

- the OCM/SM-X FPGA machines, which are MSX2+ machines with a V9958;
- HRA!'s MSX2++, whose VDP is the **V9968**.

The Yamaha V9978 was never produced; it became the V9990. The study recommended the V9958 as a baseline. The user chose the V9968 instead.

**What the V9968 adds to the V9958** (V9968 Technical Data Book, MIT):

- an extended mode, opened by unlocking the extended registers, with 256 KB of VRAM per bank;
- a palette of 256 entries chosen from 32 768 colours (`EPAL`), which also gives SCREEN 8 256 colours of our choice;
- **sprite mode 3:** 64 sprites, 16 per line, 15 colours per dot, each sprite with one of 16 palette sets, scaling and flips.

At power-up it is a V9958, VDP ID 2. Unlocked and in its extended mode it says ID 3. It is built into the machine at port 98h, or it is a second VDP on a cartridge at port 88h.

**The emulator.** Upstream openMSX does not emulate the V9968. buppu3's fork does: GPL-2.0, branch `msx2pp`, commit `aea339bed`. `msx/tools/openmsx-v9968.sh` builds it on macOS and makes C-BIOS machines with the V9968 from the fork's own files, at 60 and 50 Hz.

**The proof of concept of 21 December 2026** runs on that emulator. For the comparison it was one C source in two 128 KB ASCII16 MegaROMs, SCREEN 11 and SCREEN 8 with the extended palette; after the decision it is SCREEN 8 alone. It shows:

- the spring painting through washi paper in the kakejiku, and the ema with its texts;
- ten blossoms drawn by the command engine;
- the falling pair and eight petals as sprites of mode 3.

The PSG plays a tune. The screen equals the converter's, pixel by pixel, at 60 and 50 Hz. On a V9958 the ROM shows a message and stops.

**The comparison of the two screens** (plan, section 4), the reason for decision 3:

| | SCREEN 11 (YJK + YAE) | SCREEN 8, extended palette |
| --- | --- | --- |
| ΔE from the painting in full colour, spring, up close / from afar | 1.64 / 0.73 | **0.95 / 0.45**, with 141 colours |
| the other seasons, up close | 1.51–1.74 | **0.81–1.10** |
| artefacts | YJK chroma streaks on edges: the silk, the blossoms' rims | dithering grain |
| one blossom drawn by the command engine | 3.8 ms, two `LMMM` (`AND`, `OR`) | **2.0 ms, one `LMMM` `TIMP`** |
| blossom colours | YJK inside, 13 palette colours for all rims | any of the 141, every pixel |
| colours for the sprites | 15 palette sets of their own | the same 256 entries as the painting: 7 sets take 112 of them |

## Decision

1. **Decided: the V9968 is the only video target.** It is supported both built in (port 98h) and as a cartridge (port 88h, a second VDP). The proof uses 98h; finding 88h is part of the game.
2. **Decided: at the start the extended registers are unlocked.** Port 4 is written with bit 7 = 0, then R#21 with V58 = 0. If the VDP does not then say ID 3, a message says so, as the proof does.
3. **Decided: the screen is SCREEN 8 with the extended palette.** The user first chose SCREEN 11, after a comparison test against SCREEN 8 with the extended palette. The comparison recommended SCREEN 8, and the user agreed:
   - closer to the painting in every season, and without the streaks of YJK;
   - blossoms in any colour at any x;
   - a blossom in half the time.

   The cost is the palette, shared with the sprites. The blossoms' pixels weigh 16 times in its choice, so that they keep their colour: their ΔE is 1.8–2.0, against about 3 with no weight and 2.8–2.9 on SCREEN 11. SCREEN 11 is no longer in the converter or the proof.
4. **Decided: the falling pair and the petals are sprites of mode 3.** Each blossom has its own palette set of 15 colours, the petals one more. The proof draws them.
5. **Decided: the game is in Rust,** compiled for the Z80 by rust-z80 (llvm-z80), with Z80 assembler for the hot loops and the hardware. The user chose it on 22 December 2026, after the probe (blue-noah/HiraHira#94), which had recommended C with SDCC.
   - The rules are `hirahira_core` itself, not a second copy in C. The probe ran it unchanged in openMSX, with the reference game's fingerprint `8007f19c`.
   - It was too slow: 19.7 ms per tick on average against a frame of 16.7 ms, and 1.2 s at worst. Since 22 December 2026 the core finds the groups in one pass, with masks of a byte per row: 3.6 ms on average, 94 ms at worst, and the Amiga is faster too (blue-noah/HiraHira#108).
   - The toolchain is pinned to one commit, and every update of it must give the same fingerprint, because llvm-z80 has open miscompilations (#179, #183).
   - The proof of concept stays in C with SDCC 4.6: it is a proof of the hardware, and the game does not grow from it.
6. **Decided: the music is on the OPLL (MSX-MUSIC), the effects on the PSG.** A fallback plays everything on the PSG.

   HRA!'s **Y8960** sound cartridge is an optional enhancement when it is detected:
   - per-channel stereo pan;
   - the effects on its second SSG;
   - the OPLL-X or OPLL-P preset banks.
7. **Decided: an ASCII16 MegaROM.** Bank 0 holds the code in page 1, and the data banks are switched into page 2.
8. **Decided: both 50 and 60 Hz.** The core runs at 60 ticks per second; at 50 Hz it runs 6 ticks every 5 frames.
9. **Decided: the field is the painting through washi paper.**
10. **Decided: a Z80 at 3.58 MHz.** The times are counted for it.
11. **The assets come from `hirahira_assets`,** `hirahira-assets msx`, in Rust and tested at 100%. It makes:
    - the painting and its palette, the blossoms and the texts;
    - the sprites' sheet and palette sets;
    - the expected screen;
    - the ΔE measures.
12. **The emulator is the openMSX fork with the free C-BIOS.**
    - No system ROM of a real machine is used, and none, nor its path, goes into the repository.
    - Nothing of the fork, the V9968's demos or the Y8960's manual is copied into the repository.

## Consequences

- **Positive:**
  - one set of rules for every platform, checked by the same fingerprint;
  - full-colour falling pair and petals, 16 sprites per line: the hard part of the V9958 plan (sprites OR-ed in layers, 8 per line) is gone;
  - on SCREEN 8, the paintings are closer to the desktop's. The drawing is simpler, and a palette fade of the whole screen costs one palette write;
  - the screen and the measures are checked by `make -C msx check` against the converter, on the V9968 at 60 and 50 Hz.
- **Negative:**
  - the V9968 is rare: FPGA cartridges and MiSTer. Only a fork of openMSX emulates it, whose own to-do list still has the timing of CPU and command conflicts and the collisions of mode 3;
  - on SCREEN 8 every sprite set takes 16 colours from the painting, and each season needs its own palette;
  - the port at 88h means the VDP's port is not fixed: all VDP I/O through `OUT (C)`, and the second VDP's frame interrupt through H.KEYI;
  - the Y8960 has no known emulator. openMSX emulates its parts separately: PSG, FM-PAC, MSX-AUDIO, SCC and SFG. Its ports overlap those of the built-in PSG and MSX-MUSIC;
  - Rust on the Z80 depends on a young fork of LLVM and rustc, which has to be built and has known miscompilations;
  - its code is larger and slower than SDCC's: the one function compared, `find_clears`, came out about three times the size.
- **Not done:**
  - the search for groups within a frame, or hidden by the animation;
  - the V9968 at 88h;
  - the Y8960;
  - any real machine.
