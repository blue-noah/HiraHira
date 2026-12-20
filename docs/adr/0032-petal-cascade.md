# 32. The blossoms of a gust burst one after the other

## Status

Accepted on 20 December 2026, on macOS and in the browser. Extends ADR 0010 and 0018; the Amiga will follow the same rule (ADR 0024, 0025).

## Context

When a group cleared, all its blossoms charged with light together and then let go of their petals together; when the field filled, the sweep did the same with the whole field at once. Every petal of a gust was born in the same few ticks and flew at the same time: in the reference game up to 869 petals were in flight in one frame, 65 of them released in that same frame, almost all during the sweep of a full field.

The player asked for the petals to burst in sequence, to reduce the objects in motion, above all at the season change but not only. On the Amiga it also saves sprites and processor time; on the Mac and in the browser it is for calm, and so that the two versions look alike.

## Decision

- **The core does not change.** The gust of a clear still lasts `clear_ticks` (36) and the sweep `sweep_ticks` (90); the next pair and the next link of a chain come at the same tick as before. The reference game still gives `8007f19c`, also when played by a session with all its animations (`the_reference_game_is_the_same_with_the_cascade`).
- **The rule lives in one place, `hirahira_game::cascade`.** It is pure, in whole ticks, without floating point and without allocations, so the Amiga can follow it as it is:
  - `GustPace::of(clear_ticks)` gives the pace of a gust: a sixth of the clear to light up (`charge`, 6 ticks), a third for the cascade (`spread`, 12), the rest for a blossom to let go of all its petals (`burst`, 18), and at most a ninth between two blossoms (`step`, 4). The three parts add up to the clear, so the last petal of the last blossom comes off as the clear ends, before the blossoms above fall into its cell.
  - `GustPace::delay(order, count)` and `GustPace::moments(count)` space the blossoms of a clear evenly, at most `step` apart and all within `spread`: a group of four bursts at ticks 6, 10, 14 and 18, a group of twenty at most two in the same tick.
  - `Cascade::clear(cells, origin, clear_ticks)`: all the cells light up together, at the start of the gust, so the group reads at once; then they burst from `origin` outwards, by squared distance, the lower first and then the one on the left between cells as near as one another.
  - `Cascade::sweep(sweep_ticks, clear_ticks)`: a wind crosses the field from the top left to the bottom right, a column taking as long as four rows, in the sweep minus one burst; each cell lights up when the wind reaches it and bursts as in a clear. The wind of the sweep goes the same way as the wave of the season change that follows it (ADR 0018).
- **The origin of a clear is the cell that completed the group:** the cell of the group where a blossom landed last, from the pair or after a fall; between cells where blossoms landed together, the lowest on the left. The presenter keeps the tick of the last landing of every cell.
- **The presenter draws it** (`presenter.rs`): before the wind reaches it a blossom rests; then it charges with light and swells as before; at its turn the petals come off one after the other as before, at the pace of `burst`, while the light fades. When the gust ends, each blossom flies on from where its own burst has got to, at the same pace. Frost lets go of its sparkle and ice scales at its turn, instead of all at the end. The renderer does not change.
- **One soft note per blossom.** A clear no longer plays three notes at once, but one note of the season's bloom timbre for each blossom as it bursts, at the moments of `GustPace::moments`, each a step higher and from left to right; the link of the chain still raises them. At most four notes, never closer than 4 ticks (67 ms, like the drops of the pond, ADR 0029), each three quarters as loud as before: in every season and for every group size the peak and the energy stay below the old three notes. The wind of the sweep keeps its sound: it already lasts as long as the wave.
- **No cap on the petals.** The loose petals of the particles are at most 15 in one frame of the reference games; the petals on the flowers are already bounded by the cascade.

## Measures

With the `petals` example (`cargo run --release -p hirahira_render --example petals -- <folder> [--time] [--seed N]`), on the reference game (seed 2026) and on the game with the longest chain among seeds 1 to 3000 (seed 2282: six links, 32 cells). A petal is in flight when it has come off its flower and is still visible.

| | Before | After |
| --- | --- | --- |
| Peak in flight, whole game, seed 2026 | 869 | 458 |
| Peak released in one frame, seed 2026 | 65 | 27 |
| First sweep, seed 2026: in flight / released | 470 / 47 | 271 / 16 |
| Chain of 2 links, 9 cells, seed 2026: in flight / released | 47 / 8 | 42 / 6 |
| First clear, 4 cells, seed 2026: in flight / released | 20 / 5 | 17 / 3 |
| Peak in flight, whole game, seed 2282 | 876 | 476 |
| Chain of 6 links, 32 cells, seed 2282: in flight / released | 168 / 12 | 149 / 10 |
| First sweep, seed 2282: in flight / released | 538 / 55 | 334 / 19 |

A clear is visually over sooner: the last petal of a group of four leaves the screen 58 ticks after the clear begins, instead of 68. The frame time at 1920 × 1080 on the development Mac, median of five alternated runs of 150 frames, is 3.33 ms before and 3.23 ms after for the six-link chain, 3.47 ms and 2.93 ms for the sweep.

## Consequences

- Within a single clear the peak of petals in flight falls only a little: the petals of a blossom still fly 22 ticks, so most of a group is still in the air when the last blossom bursts. What falls a lot is how many are born in the same frame, and the sweep.
- Each blossom now lets go of its petals in 18 ticks instead of 26: the petals fly a little faster, a burst rather than a slow peel. The sweep, which used to peel slowly over 65 ticks, now passes as a wave at the pace of a clear.
- `Cue::Bloom` carries the number of cells as well as the link: `Cue::Bloom { chain, cells }`. The audio uses the pace of the default rules, which are the only ones the game plays.
- The Amiga follows the same rule: `GustPace`, `Cascade` and the origin of a clear, with the same tests, compiling `cascade.rs` itself (ADR 0033).
