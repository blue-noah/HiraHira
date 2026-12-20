# 25. A shared choreography, without floating point, and the reference games

## Status

Proposed. Extends ADR 0005 and 0010, and moves the motion logic of ADR 0018 and 0024 into a shared crate.

## Context

The Amiga 1200 port (ADR 0024, `docs/plans/amiga-port.md`) worked as a stress test of the architecture.

**What held up:**
- **The core:** `hirahira_core` is `no_std`, deterministic, without allocations and without floating point, and it ran on the 68030 as it is.
- **The catalogue:** `hirahira_garden` ran as it is too.
- **Time:** the core advances in ticks, 60 per second, independent of the frames. On the Amiga at 50 Hz, 6 ticks every 5 frames are enough.

**What did not hold up:**

1. **The choreography exists twice.** Everything that moves lives in `hirahira_game`, which uses `std` and `f32`:
   - the springs of the falling pair (`motion.rs`, `presenter.rs`);
   - the fall with gravity (`presenter/fall.rs`);
   - the season wave (`presenter/wave.rs`);
   - the bloom phases and the petals (`particles.rs`).

   The 68030 of the reference machine has no FPU, and the m68k backend is fragile (below). So the Amiga crate rewrote the same logic in fixed point, with the constants copied by hand (`amiga/hirahira-amiga/src/motion.rs`, `bloom.rs`, `petals.rs`). Every new animation has to be written twice, and the two copies can drift apart without any test noticing.
2. **The conformance test lives outside the workspace.** The reference game, with seed 2026, 20 000 ticks and FNV-1a fingerprint `8007f19c`, was the tool that found the seven errors of LLVM's m68k backend. But it lives in `amiga/rust-core`, outside the workspace and outside the CI. And it covers only the core, not the choreography.
3. **Portable code must stay simple for the compiler.** The errors found involve register copies between a compare and a branch, 16-bit constants, 32-bit divisions, addresses on the stack, the carry after CMP and the merging of MOVEMs. One was still open (`and.l #imm` on an address register, only in `f16` code); it turned up in the game too and was fixed on 20 December 2026 by patch 0008. The fewer rare operations the portable code uses, the fewer of these we will meet.

## Decision

### 1. A `hirahira_motion` crate, `no_std`, in fixed point

`hirahira_motion` receives the core's events and computes **what moves, where and when**, in field coordinates and in ticks. It knows nothing about pixels, colours or the GPU.

- **What it contains:**
  - the springs of the pair, that is the sideways shift, the rotation and the vertical offset;
  - the fall with gravity;
  - the season wave;
  - the bloom phases;
  - the opening of the flowers;
  - the petals, in a fixed-capacity set, without allocations, with the core's deterministic random generator.
- **Units:**
  - positions in 1/1024 of a cell (`i32`);
  - angles in 1/1024 of a turn, with a sine table;
  - time in ticks, plus a tick fraction in 1/256 to interpolate between two ticks.

  At 144 px per cell, the largest cell on the Mac, 1/1024 of a cell is 0.14 px: below the visible threshold.
- **Output:** a readable state, with the position, opening, scale and season of every moving flower, and the petals.
  - The desktop converts it to `f32` in today's `Scene` (ADR 0018), and the renderer does not change.
  - The Amiga converts it to pixels and draws it with the playfield and the sprites.
- **What stays in `hirahira_game`:** `Session`, settings, menus, gestures and the conversion to `Scene`.
- **Constants:** the spring and timing constants live only in `hirahira_motion`.

### 2. The reference games join the workspace

- **The fingerprints:** the fingerprint function (FNV-1a, every integer as 8 little-endian bytes) moves to a shared `no_std` module. The fingerprint extends to the state of `hirahira_motion` at every tick, besides the core's events, field, score and pairs.
- **The games:** a small set of recorded games, each with a seed, a button generator and a number of ticks, and their expected fingerprints:
  - today's game;
  - a long one, with many season changes;
  - one with long chains and many blooms.
- **Where they run:**
  - in the workspace tests on the Mac, and so in the CI with 100% coverage (ADR 0005);
  - on `wasm32`, built and run with the same test, when the CI allows it;
  - on the Amiga, with today's `DEMO` argument extended to every game.
- **The rule:** a new platform, or a new compiler, must give the same fingerprints. When a fingerprint changes on purpose because the rules or the choreography change, it is updated in the same commit, with the reason written down.

### 3. Rules for portable code

They apply to `hirahira_core`, `hirahira_garden` and `hirahira_motion`:
- `no_std`, without allocations;
- **no floating point**, enforced with `#![deny(clippy::float_arithmetic)]` and `clippy::float_cmp` in the three crates;
- no 128-bit integers and no `f16`;
- `u64` only where it is really needed, and never in the divisions of the game loop;
- no dependencies (ADR 0006).

The mutation testing of ADR 0005, today only on the core, extends to `hirahira_motion`.

## Consequences

- **The look must not change.** The desktop moves from `f32` to fixed point in the motion logic. The renderer snapshots may change by fractions of a pixel: they must be compared with a small tolerance and looked at once, not accepted again blindly.
- **The Amiga crate gets lighter:** it drops `motion.rs` and the phase logic of `bloom.rs` and `petals.rs`, and keeps only the drawing (playfield, palette, sprites, copper).
- **Future animations are written once**, in `hirahira_motion`, and work on the Mac, the web and the Amiga.
- **The cost:** moving about 2300 lines of `hirahira_game` (`motion.rs`, `presenter.rs`, `particles.rs`, `presenter/`) and rewriting them in fixed point, plus their tests. 100% coverage applies to the new crate too.
- **The order:** it is best done before the animations of the Amiga's hires 40 mode, so they are not written a third time.

## Outside this decision

The port showed three more improvements, for later ADRs:
- **An asset target profile:** resolution, cell, colours, dithering, outline and compression described in one place, and a single command instead of the `hirahira_render --example amiga` example. All sources live in the repository: today `mediterranean-spring.jpeg` is missing.
- **A `no_std` platform contract:** clock and date, commands with held and repeated keys, settings storage and sound, with shared tests. The Amiga's down-key bug, with auto-repeat counted as presses, was born exactly there.
- **The AmigaOS bindings in a separate crate**, `amiga-sys`, instead of inside the game.
