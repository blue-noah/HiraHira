# Plan: vector blossoms and continuous animations

The user's goal: "more frames, both when the blossom has already been placed and when it is falling", with rotations, scaling, changes of light and transparency.

Decision (ADR 0010): vector blossoms drawn by the code, one petal at a time, with a brush-stroke texture in the shader. The animated proposal, approved by the user on 11 December 2026, is on the page [Blossom animations](https://claude.ai/artifact/5r12JRVCof6bnpXeLHBMUT).

**In short.**

- The animations become continuous curves computed every frame: no more 3 or 5 painted frames.
- The presenter decides the state of every blossom; the renderer turns it into petals; the core does not change.
- First come the transformation animations on today's sprites, then the vector blossoms and the per-petal animations.
- In the end the sprite atlas disappears and a new blossom is made of data only.

## 1. State of a blossom in the scene

Today `Sprite` has position, a single scale, rotation and opacity. It becomes:

| Field | Meaning | PR |
| --- | --- | --- |
| `x`, `y`, `rotation`, `opacity` | as today | — |
| `scale_x`, `scale_y` | separate scale: squash and stretch | 1 |
| `light` | additive light, from 0 to 1: it is added where the blossom is opaque | 1 |
| `tint` | multiplied colour: seasonal light | 1 |
| `bloom` | state of the petals: opening (cup), shedding (wind), shiver phase, highlight | 4 |

The base of the blossom stays still when it squashes: the presenter moves the centre, the renderer knows nothing about landings.

## 2. Catalogue of the animations

Times in ticks at 60 Hz. "Continuous" means an oscillation that does not end.

### Falling

| Animation | Properties | Duration | Detail |
| --- | --- | --- | --- |
| Birth from the bud | scale, opening, light, opacity | 27 | scale from 0.55 to 1 with a bounce, petals from closed to open, flash of light that fades out |
| Falling leaf | rotation | continuous | ±0.11 rad at 0.8 Hz, pivot and satellite in antiphase |
| Spring rotation | rotation, scale | 18 | the pair overshoots the target by 10% and settles; every blossom also turns by one step of its symmetry (72° sakura, 90° forsythia, 60° jade) |
| Tilt | rotation, scale | 12 | tilt proportional to the horizontal speed, at most 0.35 rad; stretch up to 8% |
| Soft drop | scale, opacity | continuous | vertical stretch 1.12, trail of 3 copies at opacity 0.35, 0.2 and 0.1 |
| Active blossom | light, halo | continuous | light from 0.12 to 0.22 at 1.1 Hz and a soft halo |
| Landing silhouette | opacity | continuous | opacity between 0.2 and 0.32 at 0.9 Hz |

### Landed

| Animation | Properties | Duration | Detail |
| --- | --- | --- | --- |
| Spring landing | scale, opening | 24 | damped impulse: `scale_y = 1 - k`, `scale_x = 1 + 0.7 k`, cupped petals; the blow goes down to the blossoms below with a delay of 4 ticks per row and halved strength |
| Breathing | scale | continuous | ±2.5% at 0.35 Hz, phase per cell |
| Breeze | rotation, petals | continuous | today's sway (±0.06 rad) plus an independent shiver per petal |
| Highlight | light | 54 | a band of light crosses diagonally a blossom chosen at random, about every 2.5 seconds |
| Growing stems | scale, light | 21 | the stem grows from the centre with a bounce; the leaves open afterwards; flash on the two blossoms |

### Wind, chains, frost and seasons

| Animation | Properties | Duration | Detail |
| --- | --- | --- | --- |
| Charge | light, scale | 10 | within the 36 ticks of `clear_ticks`: light up to 0.7, scale up to 1.12 |
| Shedding wind | per petal: position, rotation, flip, opacity | 26 + flight | the petals come off from right to left, in a spiral; the flying petal is the particle |
| Chain | light, rings, halo | 40 | light 0.25 × link; one extra wave ring for every link of the chain |
| Settle with gravity | position, scale | fall + 24 | constant acceleration and a bounce on arrival (section 5) |
| Frost | light, opacity, rotation | 36 | the ice bud charges with light like a blossom, then the wind sheds it: the ice petals fly away in a spiral, with little stars and drops |
| Seasonal light | tint | 120 | tint of blossoms and particles that follows the background dissolve |

## 3. Architecture

| Crate | Changes |
| --- | --- |
| `hirahira_core` | nothing |
| `hirahira_game` | a richer `Sprite`; `motion.rs` with spring, damped impulse and gravity, pure functions; the presenter keeps the memory of the new animations: birth, rotations, landings, waves, charge, highlights |
| `hirahira_render` | light and tint in the instance and in the shader; then `rig.rs` (petals of every blossom and their poses), `tessellate.rs` (Bézier into triangles), `brush.rs` (generated texture), a pipeline for the petals with the `petal.wgsl` shader |
| `hirahira_assets` | in the end it prepares only the backgrounds |

### Drawing the petals

- **At startup.** Every petal shape is tessellated only once. The vertices carry the local coordinate (u along the width, v from the base to the tip) and the distance from the edge.
- **Every frame.** The renderer expands every blossom of the scene into the instances of its petals: affine transformation, three gradient colours, light, opacity, brush-stroke offset.
- **Drawing.** The petals are drawn with instances, one call for every run of petals with the same shape, in scene order.
- **Shader.** Gradient along v, light computed from the top left, brush strokes in overlay, watercolour edge with `smoothstep` on the distance from the edge.
- **Volume.** With 80 blossoms and 15 petals there are about 1200 instances per frame: few even for the reference Raspberry Pi (ADR 0005).

## 4. Roadmap

Every step is a PR that passes the quality gate of ADR 0005.

| # | PR | Content | Acceptance criteria |
| --- | --- | --- | --- |
| 1 | Light and tint | `Sprite` with `scale_x`, `scale_y`, `light`, `tint`; 17-float instance; one line in the shader; ADR 0010 | snapshot frames identical pixel for pixel to before |
| 2 | Transformation animations | spring, impulse, gravity in `motion.rs`; birth, falling leaf, spring rotation, tilt, soft drop, active blossom, silhouette, spring landing with wave, breathing, growing stems, charge, chain, seasonal light, all on today's sprites | tests of the curves and of the presenter; snapshot approved by the user |
| 3 | Vector blossoms | tessellator, rigs of the 5 blossoms, brush-stroke texture, petal pipeline; the still blossoms become vector | tests of tessellator, rig and texture; snapshot compared with the sheets, approved by the user |
| 4 | Per-petal animations | `bloom` in the scene: cup opening, shedding wind with the petals as particles, shiver, highlight | tests of the petal poses; snapshot approved |
| 5 | All vector | stems, silhouettes, frost, sparkles in vector; sprite atlas and sheets removed; `hirahira_assets` only for the backgrounds | binary at least 1.3 MB lighter; snapshot approved |
| 6 | Settle with gravity | gravity curve on the fall after the wind (section 5) | presenter tests; reference game updated if the timings change |

**Status.** Steps 1 and 2 are in #10, step 3 in #11, step 4 in #14, step 5 in the "All vector" PR. In step 5:

- the landing silhouette is the outline of its blossom's rig, computed at startup ray by ray, and has the size of the blossom: before it was 1.6 times larger;
- the stem, the frost bud, the little stars and the three flying petals are rigs, drawn by the petal pipeline; the flying petals take the colours of the blossom they come from;
- the frost no longer has three frames: the wind sheds it like a blossom, continuously;
- the quads remain only for backgrounds, panels and digits, and no longer have light.

After step 5 the "flowers of the world" plan is revised: a garden becomes rig data, not sheets to generate.

Step 6 is in the "Settle with gravity" PR (section 5):

- the curve is in `presenter/fall.rs`, with `gravity` and `rebound` in `motion.rs`;
- the blossoms stacked on top of a suspended blossom also fall on screen together with it, and the stems wait for the arrival: before, they stayed still until the core moved them.

## 5. Settle with gravity: core timings

The core moves the suspended cells down one row every `settle_ticks_per_row` ticks. With a linear descent in every row a long fall looks like a staircase at constant speed, and with 3 ticks a fall of 2 rows lasts 6 ticks, too little to see the acceleration.

**How it works.**

- Every suspended blossom arrives on top of the full cells of its column: the presenter counts how many there are and derives the missing rows.
- During the settle all the falling blossoms go down one row at every core step. The presenter counts the ticks from the start of the fall, and for every blossom derives the starting row and the duration `T` of its fall in the core.
- The position on screen is `start − rows × (t / T)²`: it accelerates for the whole way, not row by row.
- At the tick in which the core puts it in the arrival row, the curve is over: the chain always starts afterwards.
- On arrival the damped blow of `motion.rs` squashes it and then makes it jump by about a twelfth of a cell; in 24 ticks it is still again.
- The fall starts again when the frost falls. In pause it stops with everything else: the presenter moves only with the ticks and the tick fraction.
- In different columns the blossoms start together and each arrives when it arrives in the core: the one falling fewer rows accelerates a little more. A blossom higher up never catches up with the one below, because it falls at least as many rows.

Proposal: the presenter knows the arrival row of every cell and remaps the progress with a gravity curve, `drop = rows × (t / T)²`. The curve ends together with the core's fall, so a chain never starts before the blossom has arrived. To make it visible `settle_ticks_per_row` goes from 3 to 5: a fall of 2 rows lasts 10 ticks, then the bounce follows. It is a rules parameter (ADR 0004), not a change to the core, but it changes the timings of the reference game: it must be confirmed in PR 6.

### Timings: from 3 to 5 ticks per row

In PR 6, in a separate commit that can be removed on its own, `settle_ticks_per_row` goes from 3 to 5 in the default rules. It awaits the user's confirmation.

| | 3 ticks per row | 5 ticks per row |
| --- | --- | --- |
| fall of 1 row | 3 ticks, 50 ms | 5 ticks, 83 ms |
| fall of 2 rows | 6 ticks, 100 ms | 10 ticks, 167 ms |
| fall of 4 rows | 12 ticks, 200 ms | 20 ticks, 333 ms |
| wait after arrival, before the chain | 3 ticks | 5 ticks |
| one chain link with a 2-row fall (36-tick gust, fall, wait) | 45 ticks, 750 ms | 51 ticks, 850 ms |
| reference game (seed 2026, 20 000 ticks): points, pairs, season | 1660, 538, summer | 1840, 455, spring |
| settle ticks in the reference game | 5513 (28%) | 7965 (40%) |

The speed presets of the settings affect only the descent of the pair: they stay valid with both values.

## 6. Risks

| Risk | Mitigation |
| --- | --- |
| Too much movement: the field is no longer relaxing | small amplitudes and different phases per cell; the highlight touches one blossom at a time; everything is tuned with named constants |
| The oscillations blur the position of the pair | the rotation stays below 0.35 rad and the logical position does not change; the landing silhouette stays |
| The vector style loses the warmth of the sheets | brush strokes, watercolour edge and computed light; comparison with the sheets in the snapshot of step 3 |
| The GPU in the browser | the instances, textures and blending used are within the limits of WebGL 2, and therefore of WebGPU, the only one used since 15 December 2026 (ADR 0023) |
| Performance on the Raspberry Pi | per-petal instances, tessellation only once at startup; measure with the snapshot when the device arrives |
