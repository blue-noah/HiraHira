# 24. Amiga 1200: Rust with system calls, 640×512 interlaced at 64 colours with the copper, Copperline

## Status

Accepted on 15 December 2026 for step 2 of the plan `amiga-port.md`: toolchain and "hello AGA", tested in Copperline with the AROS ROM. The Rust probe on m68k failed because of errors in LLVM's m68k backend; repeated with four fixes of our own to the backend, it succeeded (plan, section 8). Revised the same day: the user chose all in Rust, option (c) of the plan, and the first playable version is in `amiga/hirahira-amiga`. C remains the way out. Revised again the same day for the hardware sprites and the palette with their bank, and then for the bloom with the palette and the petals. Revised again, on the branch `feat/amiga-hires`, for the user's choice of the 640×512 PAL hires interlaced screen at 64 colours, with the copper reloading the painting's colours in bands, the compressed chunky paintings and the interlaced hires sprites: the 256-colour lowres is no longer a goal and stays on the branch `feat/amiga-bloom`. Revised, on the same branch, for the interleaved bitplanes and the blitter that draws the field and the ema, approved by the user. Revised finally on 16 December 2026: the reference for the measurements is a real Kickstart 3.1, the AROS ROM must still be enough, and the game swaps buffers by itself in the system's copper lists, without `ChangeScreenBuffer`; the playfield stays single. Revised the same day for the landing squares, which the user wanted in the field drawn by the blitter, freeing sprites 1 and 7, for `FMODE` with the Kickstart, and for the per-flower colour banks. Revised on 19 December 2026 for the optional second disk with the extra animation frames, and for the falling pair read by the sprite DMA where its frames are. Extends ADRs 0002, 0003 and 0006.

## Context

HiraHira must run on an expanded Amiga 1200, with the same games as the other platforms: the same seed and the same buttons give the same field (ADR 0003). It needs:

- a language and a compiler for the 68030 that produce AmigaOS Hunk executables;
- a way of using the AGA chipset that stays clean towards the system;
- a resolution and a palette that can hold the garden paintings;
- an emulator for everyday tests on the Mac and for CI.

The Rust game uses wgpu, winit and cpal, which do not exist for AmigaOS. The core, on the other hand, is `no_std`, without allocations and without dependencies, and could compile for m68k.

## Decision

### Language and compiler

**Since 15 December 2026, Rust.** The game is a `no_std` crate outside the workspace, `amiga/hirahira-amiga`, which uses `hirahira_core` and `hirahira_garden` as they are, for `m68k-unknown-none-elf`:

- nightly rustc with `-C save-temps` leaves the bitcode after LTO; our llc compiles it, the nightly's LLVM with seven patches to the m68k backend (`amiga/llvm-patches/`), with the "large" code model; ld from GNU binutils and vlink make the Hunk executable;
- the AmigaOS libraries are called through hand-written bindings, library base plus LVO, through a function in GNU assembler (`src/call.s`). No libnix: `_start` is ours;
- the assets are on disk, in `HiraHira.dat` next to the executable, and are read one season at a time, the next one while playing (since 16 December 2026; before, they went into the executable, which on the stock A1200 sits in Chip RAM, and with the AROS ROM they left 21 KB free with the screen open: plan, section 5);
- **two disks** (since 19 December 2026): disk 1, `hirahira.adf`, boots and plays alone; disk 2, `hirahira-extra.adf`, volume `HiraHiraExtra`, is optional and holds extra animation frames in one file, `HiraHira.ext`, a container with a table of contents by season and kind of section (`crates/hirahira_assets/src/amiga/extras.rs`), today the sway frames of the falling pair. After the first season the game looks for it next to the executable and then on the volume, with the process's requesters off, and reads one season of it at a time while playing, like disk 1; if it is not there, or the disk goes away, the game plays without it and never waits or asks. Disk 1 stays in its drive, because the game reads it during play, and there is no disk swapping: with a single drive, disk 2 is usable only with the game copied to the hard disk (plan, section 10, "Status, 19 December 2026: the second disk and the swaying pair");
- the gate is the fingerprint of the reference game in Copperline, `8007f19c`, from the probe (`make rust-probe-patched`) and from the game (`make game-demo`), with and without disk 2;
- if the backend got something wrong in a way that can be neither worked around nor fixed, we go back to the C described below.

Until 15 December 2026, and as the way out:

- **C99** with the GNU extensions that the NDK headers need (`-std=gnu99`), compiled by **bebbo's amiga-gcc** (Stefan Franke). We use the AmigaPorts build with GCC 16.2, packaged by Stefan Reinauer in the image `docker.io/stefanreinauer/amiga-gcc:gcc-v16.2-20261201`, **pinned by digest** in the `Makefile`. The image also contains:
  - vasm and vlink by Volker Barthelmann and Frank Wille;
  - the NDK 3.2 and libnix;
  - the amitools, useful in step 8 for the disks.
- The image exists **only for amd64**. On the Mac it runs emulated by podman or docker, and for compiling C that is enough.
- `make amiga`, in the `amiga/` folder, launches the container with docker or podman. In CI it compiles in the same container.
- We compile for the 68020, like the stock A1200, and optimise for the 68030 (`-m68020 -mtune=68030`). We use libnix, without ixemul.
- **Rust no, for now** (superseded: above). The feasibility probe of step 2 compiled `hirahira_core` as it is for `m68k-unknown-none-elf`, with the nightly of 13 December 2026 and LLVM 23.1.7. The result was a 10 KB Hunk executable that starts and finishes, but plays a different game: the fingerprint is `367c0065` instead of `8007f19c`. The m68k backend produces wrong code in two places, described in the plan, section 8: a `move.l` that changes the flags between a compare and the branch, and a `0xFFFF` constant loaded with `movea.w`, which sign-extends it. It cannot be worked around in our code: it happens in any `select`. `make rust-probe` repeats the probe, and it is the gate for going back to Rust.
- **The probe with our llc.** Bisecting further turned up two more errors: `divu.l` and `divs.l` encoded wrongly, and the index lost in stack addresses. With all four fixed by local patches in `amiga/llvm-patches/`, which are not proposed to LLVM, the nightly's llc with only the M68k target compiles rustc's bitcode, and the game gives `8007f19c` with every `opt-level` tried (`make rust-probe-patched`). The plan recommends moving to all in Rust, with llc in CI; until the user decides, the above holds.

### The operating system

- **System calls only.** An Intuition screen with `OpenScreenTags`, the palette with `SA_Colors32` and `LoadRGB32`, drawing with the graphics.library functions, input from IDCMP. Multitasking stays on, the exit is clean by construction and WHDLoad is not needed.
- The joystick fire button is read with `ReadJoyPort` from lowlevel.library, if it is there. Otherwise the fire bit of port A of CIA-A is read, without writing it.
- Before opening the screen, if the chipset is not in AGA mode, we call `SetChipRev(SETCHIPREV_BEST)`, the public function that C:SetPatch calls at boot. It is needed with the AROS ROM booted without a system disk: there the chipset stays in ECS mode, and a screen with 6 to 8 bitplanes appears black.
- We ask the display mode database whether `PAL_MONITOR_ID | LORES_KEY` reaches 8 bitplanes, instead of looking at the chipset. That way one day it will be enough to ask for an RTG mode.

### The screen

The user's choice of 15 December 2026, which replaces the 320×256 lowres at 256 colours (left on the branch `feat/amiga-bloom`, no longer a goal):

- **640×512 PAL hires interlaced, 6 bitplanes, 50 fields per second.** The pixel is 16/15 of its height wide, as in lowres, and the painting fills the screen cropped to 4:3. Earlier corrections: 320×192 between two black bands, then 320×256.
- **The cells are 48 pixels wide and 40 high, the flowers 40×40:** the field of 6×12 cells is 288×480, from (128, 16), and each flower sits 4 pixels inside its cell; the ema is 140×188 from x = 442. Before, the cells were 40×40 and the field 240×480: with 48 pixels, at least 9 empty pixels remain between two neighbouring flowers, where the copper can switch the sprite bank mid-line, and a cell row is three whole words, which the blitter copies without masks. The layout is in `crates/hirahira_assets/src/amiga/layout.rs`, shared by the tool and the game.
- **The kakejiku, the ema and the veil under the field are in the painting,** as before.
- **The flowers** have a 2-pixel outline on the shaded side, right and bottom.
- **64 colours at 24 bits, and the copper:** 0–2 ink and paper; 3–23 the 21 colours of the season's flowers; 24–31 the bloom; 32–47 group A and 48–63 group B of the painting. The screen is divided into 16 bands of 32 rows; the painting has 17 sets of 16 colours, and a `UCopList` reloads one group while the other is shown: at band *k* it loads set *k* + 1 into the group that the next band will use, in 4 rows. The 24-bit colours go through `BPLCON3`: first the bank and the high halves, then `LOCT` and the low halves. The converter chooses each set for the two bands it lives in, with a grouped k-means, and dithers with Floyd and Steinberg at half strength in Oklab, among the colours valid row by row; in the 4 reload rows the group that changes is not used (`crates/hirahira_assets/src/amiga/copper.rs`).
- **The copper with the AROS ROM:** the `UCopList` contains only a jump (`COP2LC` and `COPJMP2`) to one of two copper lists of our own, in Chip RAM. AROS copies the `UCopList` into the tail of the BitMap's copper list, which has room for about 570 instructions: the 723 of the program overran it and corrupted memory. There are two lists so that the colours change without tearing: we write the one that is not shown and the jump goes there with the next buffer. That way a fade acts on all 64 colours and on all bands together, and no band is left halfway.
- **The paintings** are chunky, one byte per pixel, compressed with an LZ of our own on bytes and nibbles (`crates/hirahira_assets/src/amiga/pack.rs`, `no_std` decoder in `amiga/hirahira-amiga/src/unpack.rs`): at the season change they are decompressed row by row into a 64 KB ring, each row is converted to planes with a merge c2p (`planar.rs`) in the hidden buffer, and the blitter copies the painting into the other buffer, and, in planar form into the game's Chip RAM, the parts under the field and under the ema; only the part under the debug panel stays chunky. The flower sheets and the digits are compressed chunky too. Everything fits on an 880 KB ADF; what does not, the extra animation frames, goes on the optional second disk.
- **The game is compiled for the 68020** (`target-cpu=M68020`), and runs on the stock A1200, 68EC020 at 14 MHz with 2 MB of Chip RAM only: optimisations are measured and decided there, with the Copperline profile `amiga/a1200-stock.toml` next to `a1200.toml`. On the stock A1200, after the game and the screen, about 54 KB of Chip RAM remain with the AROS ROM and 244 KB with Kickstart 3.1 (since 16 December 2026, with the per-flower banks in the executable: it was 83 and 273).
- **The bitplanes are interleaved** (`SA_Interleaved`): in a row the 6 planes come one after the other, and the system writes the modulo into the copper list. The c2p, the exporter and the decompression do not change.
- **The field and the ema are drawn by the blitter**, with system calls: a cell is copied from the shown buffer, or redone from the painting under the field with a blit with the flower's mask, on all 6 planes together; the same for the two parts of the ema and the digits. The blits of a frame go to the system in one queue with a single `QBlit`; the node's routine starts them one after the other in the blitter interrupt, the CPU meanwhile prepares colours and sprites, and waits for the end signal only before swapping buffers. `BLTPRI` stays off: on the stock A1200 in Copperline it does not shorten the wait and it slows the CPU down.
- **The buffer swap without `ChangeScreenBuffer`.** With the AROS ROM it cost about 3 ms per field on the 68030 and 10 on the stock A1200; with Kickstart 3.1 it did not copy the `UCopList` into the system's lists again, and the jump to the list with the new colours did not reach the screen. In the lists of the long and the short field, the game looks for where the instructions of its ViewPort begin (`CopLStart` and `CopSStart` of the `DspIns`, filled in by both ROMs), finds the `MOVE`s of the bitplane pointers and of the jump, and rewrites their values: each list keeps its own row, so the parity is right even when a round skips a field. It writes after the blit queue and outside the rows in which the copper reads them, and if the system rebuilds the lists it finds the places again. Not in our own list: the copper reaches it too late, at the first row of the screen, to write twelve pointers before the bitplanes start reading. The second buffer still comes from `AllocScreenBuffer`.

### The hardware sprites

The sprites are hires (`SPRES`), 64 pixels wide, and the screen is interlaced: each data chain is prepared for the coming field, with the even or odd rows of the image, and the game reads the parity from `VPOSR`. The core stays at 60 ticks per second, 6 ticks every 5 fields; the field changes at 25 Hz, once every two fields, the sprites every field. The pair moves by half a hires pixel horizontally, 35 ns with the `SH0` bit of `SPRxCTL`, and by one screen row, half a field row, vertically. If a field opens with the other parity (a skipped field, or the interlace that repeats a parity with AROS) and redoing the chains does not fit before the dummy row, which on the stock A1200 never does, the chains ready for the other parity are shown: for that field the pair and its banks sit one row of the interlaced frame off, instead of a field late (19 December 2026). In the season change the whole chains go into the variant the channel does not show before the vertical blank, and after it only the pointer changes.

| Channel | Bank | What |
| --- | --- | --- |
| 0 | even, 225–227 | Intuition's pointer, empty |
| 2 and 3, 4 and 5, attached | odd, 241–255 | the falling pair, 80 pixels wide: two attached strips of 64, 128 pixels in all |
| 1 and 7 | odd | free, for the per-flower colour banks and one more layer |
| 6 | even, 237–239 | the bloom's petals |

**The per-flower banks** (16 December 2026): each flower of the season, the six places and the frost, has its own bank of 15 colours at 24 bits, chosen by the exporter on the full-colour cells (`sprites-<season>.hhb`, `crates/hirahira_assets/src/amiga/banks.rs`), with the frames already in the four planes of the attached sprites. The copper loads the 7 banks into colours 64–175 after the field, once per field, and the pair points `BPLCON4` (`OSPRM`) at its flower's bank. If the two flowers are different, the copper changes `BPLCON4` row by row: at the first row of the lower flower, and on the rows that have both flowers, in the gap between them, at a point of the 8-hires-pixel grid at least one pixel from both, then it goes back to the left flower's bank at the start of the next row (`sprites::plan`); the new bank shows from pixel `4 × at − 248` of a wait at colour clock `at`, measured in Copperline with the VCD capture of the registers. The exporter saves the first and the last drawn pixel of each row of each frame. The changes sit in blocks outside the list, in separate Chip RAM within a single 64 KB page: at each place of the list (the start of each band) a jump with `COP2LC`/`COPJMP2` goes to the block or to the return, and the game rewrites only the low half of the address; the blocks are written before the vertical blank, in the area the copper does not read, and if the sprite chains arrive late the banks wait for the beam to pass the pair. The game decompresses only the frame that the pair shows, and the one that will come, with time moving forward: all the season's flowers decompressed, 40 KB, do not fit in the Chip RAM of the stock A1200 with AROS. Only the rows where two different flowers leave no point (they touch, or the gap has no free colour clock: flowers open or turned by 30° and 60°, mid-rotation) make the pair take the merged bank from 240, chosen when the pair is born among the fixed colours of the two flowers: the fallback, the only moment when the game chooses colours during play, now in less than 1 % of the fields with the pair. `BPLCON4` is `0x00EF` at the top of the list only as long as there is no pair. Through the system: `GetSprite`, `pointerclass` 64 wide; by hand, as before, the chains in Chip RAM and the channel pointers in the copper list. **The falling pair has no chain** (19 December 2026): its frames are unpacked at the season change into Chip RAM as the DMA reads them, the rows of each field and sprite one after the other with the end after them, and the copper points the channel at the first row of the piece and writes its control words, without the dummy row; a newborn pair cut by the top of the field, a new frame, a sway frame or a move cost four words in the two lists instead of a whole chain. The chain stays for the merged bank and for the petals. With Kickstart 3.1 the system leaves the sprites 16 wide (`FMODE` `$3`) even with the 64-wide pointer: our list then writes at the top `FMODE` with the bits for 64-wide sprites and the system's bitplane bits.

**The landing squares** (16 December 2026) are in the field, no longer on sprites 1 and 7: the landing cell is always empty, and the square is one more content of the empty cell, in the logic of the changed cells and of the double buffer. A cookie-cut blit writes the two whole words of the cell with A the mask, B the solid colour of the flower's light tone and C the planar painting in Chip RAM, all 6 planes; the word shared with the neighbouring cell is restored from the painting and receives the square with C from the screen. Two masks, for even and odd columns, and one solid colour per place, 8.6 KB of Chip RAM. Horizontal sides of 2 rows and vertical sides of 2 hires pixels. The square cells are composed first, within the limit of 6 cells per frame, at 25 Hz.

### Emulators

- **Copperline** is the main emulator:
  - it is written in Rust, licensed GPL-3.0-or-later, and active: 1.4.0 is from 12 December 2026;
  - it emulates OCS, ECS and AGA at the colour clock, the A1200 with 030 and the accelerator's RAM;
  - it starts with the included AROS ROM, without files to obtain;
  - `--run` starts an executable from the build folder, and without a window (`--exit-on-return`, `--expect-screenshot`, `--native-screenshots`) it gives CI the program's exit code and a pixel-by-pixel comparison of the screen. The screen captured on the Mac and on Linux is identical.
  - `amiga/a1200.toml` describes the reference machine.
- **WinUAE** stays the second reference for accuracy. Since 6.1.0 of 8 December 2026 there is also a native application for macOS on Apple Silicon, in the release of `reinauer/WinUAE`.
- **A real A1200** for the final test, in step 8.
- Rejected:
  - Amiberry, the plan's first choice: it runs on macOS (8.3.0 is on this Mac), but Copperline adds the windowless test, with the exit code and the screen comparison, which we use in CI;
  - FS-UAE, which is active, with 3.2.35 stable and 5.0 in testing, but adds nothing to Copperline and WinUAE;
  - vAmiga, which emulates A500, A1000 and A2000 with OCS and ECS, without AGA.

## Licences

The Amiga code base is separate from the Rust game, but the principle of ADR 0006 holds: only our own code and libraries that allow a proprietary program go into the executable. The build tools may have other licences, as long as they do not end up in the program.

| Component | Licence | Where it is | Consequence |
| --- | --- | --- | --- |
| GCC, binutils | GPL-3.0; libgcc with the GCC Runtime Library Exception | in the image | the compiler does not infect the program; the exception covers the linked libgcc |
| libnix | public domain | linked into the executable | no obligations |
| Hyperion's NDK 3.2 | proprietary, freely distributable for development | headers and stubs, in the image | the headers are needed to compile; the NDK is not redistributed |
| vasm, vlink | the authors' licence, November 2026: free use, commercial included; distributing modified versions and using them to train machine learning models is forbidden | in the image | the executables they produce are ours. The sources can no longer be downloaded from the authors' site: we take them only from the image |
| Frank Wille's ptplayer | public domain | not used yet | it can be included in the executable without obligations |
| Pillow | HPND | only in the provisional converter | build tool |
| Copperline | GPL-3.0-or-later | on the Mac and in CI | tool. If one day the site embeds Copperline's web player, the page will have to carry the licence and the link to the sources; the game stays a separate program that the emulator loads |
| AROS ROM | AROS Public License 1.1 | inside Copperline | for the tests and for a possible web player; the real Kickstarts cannot be redistributed |
| WinUAE | GPL-2.0 | tool | — |
| Rust nightly, Debian | MIT/Apache, various | image of the Rust probe | build tools |

## Rejected alternatives

- **Rust for all the Amiga code.** There is no AmigaOS target. `m68k-unknown-none-elf` is tier 3, needs the nightly and `-Z build-std`, and today it generates wrong code (above). The Hunk format has to be produced by hand: vlink converts from ELF, but the backend addresses `.rodata` with 16-bit PC-relative offsets, so code and constants must be in the same hunk.
- **A Rust core linked to the C as a static library.** It is the most attractive option, because determinism would come by construction. But besides the backend error, mixed linking is not solved: bebbo's ld crashes on rustc's ELF archive, and vlink rejects some Hunk objects of libnix and libgcc in the image.
- **Programming the chipset directly**, taking over the system, with our own copper lists and blitter. It would be faster, but it needs more assembler, the exit has to be written by hand and the game would not run on AROS, on RTG cards or without WHDLoad. It stays the escape route for the hot spots, in step 4, if the system calls cannot sustain 50 frames per second.
- **320×256 lowres at 256 colours,** the earlier choice, on the branch `feat/amiga-bloom`: the painting had 160 colours without the copper, but the pixel is coarse and the 20-pixel flowers lose their details. The user chose the 640×512 interlaced, which flickers a little on thin horizontal lines.
- **HAM8.** It does not combine with cell drawing and the fixed palette of the flowers.
- **The `UCopList` with the whole copper program.** It is the clean way, but with the AROS ROM it overruns the BitMap's list (above).

## Consequences

- With Rust the core is not rewritten: it is the same as on the other platforms, and the fingerprint in Copperline checks the m68k compiler. Our llc goes into CI (step 1 corrected), and the patches are applied again to every new nightly.
- With the hires screen there are four times as many pixels as in lowres: the painting loads in about 1.7 s, with the screen off, and the field is redrawn at 25 Hz instead of 50. On the 68030 with the AROS ROM the game today does about 25 rounds per second instead of 50: the c2p is in assembler, the rest of the hot code will go the same way (plan, section 10).
- The reference game still gives `8007f19c`.
- With 8 lowres bitplanes the blitter was not enough to redraw the field every frame, and the game composed the cells with the CPU (plan, section 4). On the hires screen with 6 interleaved planes the blitter redoes only the changed cells, in parallel with the CPU, still without taking over the system: on the 68030 the calm skips 1 % of the fields instead of 19 %, and none with our own buffer swap and the pair's images prepared in advance, and on the stock A1200 the work of the calm drops from 72 to 40 ms per field (plan, section 10, "The blitter"), then to 21 ms with the optimisations for the stock A1200 and to 15 ms (16 with AROS) with the second round of 17 December 2026, to 13.5 ms (14 with AROS) with the third, the same day, and to 10 ms (10.4 with AROS) with the fourth, which compiles the game with `opt-level` 3 (plan, "The stock A1200").
- **During play the game's task has priority 21**, one above input.device, and goes back to its previous priority before closing the screen: after the vertical blank the sprite chains must be written before the dummy row, and with AROS the system's work at the vertical blank used to come first in one field out of seven, and the pair arrived late. The system runs when the game waits for the vertical blank or for the blitter, every field.
- Before the choice of Rust: the core had to be rewritten in C, integers only, and an identity test against the traces of the Rust core kept it the same.
- CI has an `amiga` job: it compiles in the pinned image and tests the executable in Copperline with the AROS ROM.
- To play with the real Kickstart you need a purchased ROM, for example with Cloanto's Amiga Forever. Neither the file nor its path go into the repository: `make` takes it from the `KICKSTART` environment variable. The measurements are made with Kickstart 3.1, and the game is also tested with the AROS ROM: with both, the game gives `8007f19c`, and on the 68030 the calm skips no fields (plan, section 10).
- If LLVM's m68k backend gets fixed, `make rust-probe` will say so, and step 1 can go back to the Rust core as a library.
- With our patches the backend is already correct for the core: if the user chooses Rust, our llc goes into CI and the patches have to be applied again to every new nightly.
