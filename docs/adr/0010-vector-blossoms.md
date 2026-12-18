# 10. Animated vector blossoms, with brush strokes in the shader

## Status

Accepted

## Context

Today a blossom is a sprite painted with a few frames: a still image, 3 landing frames, 5 wind frames. The falling pair has no animations of its own and a landed blossom only sways. Many more frames are needed, both while falling and once landed, with rotations, scaling, changes of light and transparency.

The options considered:

- **A.** blossoms drawn by the code as vector shapes, one petal at a time;
- **B.** petals painted as separate tiles and reassembled by the code;
- **C.** only transformations on today's sprites.

B keeps the painterly style, but the painted light rotates with the petal, and every blossom, and every future garden, needs new sheets taken apart. C does not allow the cup-shaped opening or the petal-by-petal shedding.

## Decision

- Option A, with a brush-stroke texture laid down by the shader to keep a painterly look.
- **Rig.** Every blossom is a rig: a centre and from 4 to 17 petals. Every petal is a closed shape of Bézier curves, tessellated into triangles at startup by our own code, without new dependencies (ADR 0006).
- **Petal on the GPU.** Every vertex carries the local coordinates of the petal and the distance from the edge. The shader computes:
  - the gradient from the base to the tip;
  - the light, always from the top left;
  - the edge darkened like a watercolour;
  - the brush strokes.
- **Brush-stroke texture.** It is a greyscale texture generated at startup from a fixed seed: no file. It is blended in overlay with the petal colour and follows the petal when it rotates or bends.
- **Animations.** The animations are continuous curves (springs, damped impulses, gravity), computed every frame with the tick fraction the presenter already receives.
- **Responsibilities.** The presenter (`hirahira_game`) decides the state of every blossom:
  - position, horizontal and vertical scale, rotation;
  - opacity, additive light, tint;
  - opening, shedding, shiver, highlight.

  The renderer turns that state into petals. The core does not change: determinism stays intact.
- **Additive light.** It is added where the blossom is opaque. Halos and rings use the premultiplied blending that is already there: a colour with alpha 0 is added to the background.

## Consequences

- **Look.** Sharp blossoms at every resolution, on Retina and in the browser too. The style is more graphic than the painted sheets; the brush strokes bring it closer.
- **Atlas.** Stems, frost, sparkles and flying petals have become vector too, and the landing silhouette is the outline of its blossom's rig: the sprite atlas (1.3 MB) is gone. This supersedes in part ADR 0007, which remains for the backgrounds.
- **New blossoms.** A new blossom, and a garden of the "flowers of the world" plan, becomes data: petal shapes, number, arrangement, colours. Generated sheets are no longer needed.
- **Work and tests.** The renderer gains a tessellator, a second pipeline for the petals and the brush-stroke texture. The pure part (curves, rig, tessellator, texture) is covered by tests; the GPU part is checked with the `snapshot` example (ADR 0005).
- **Path.** The plan is in `docs/plans/vector-animations.md`.
