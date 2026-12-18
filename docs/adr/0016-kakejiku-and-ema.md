# 16. Field and panel as kakejiku and ema

## Status

Accepted. Extends ADR 0010.

## Context

The field and the panel were two black rectangles at 30% with white seven-segment digits: they worked, but they looked like a prototype next to the painted blossoms and the backgrounds. They needed a dress with subtle, elegant details, one that did not look made of straight lines but did not distract from the blossoms.

Four directions were proposed:

- **Kasumi:** blurred mist around the field;
- **Sumi:** chalk brush frame;
- **Kumiko:** interlocking wooden lattice;
- **Kakejiku and ema:** hanging scroll and votive tablet.

The fourth is the richest, and so the riskiest: silk and tablet can draw the eye out of the field. It is the one chosen, with a constraint: the blossoms must read at least as well as before.

## Decision

- **The field is a hanging scroll (kakejiku).**
  - A veiled silk in the colour of the season runs around the field: taller above, where it acts as sky and lightens towards the blossoms, shorter below.
  - In the silk there is a very low-contrast pattern, different for each season: asanoha in spring, seigaiha in summer, shippō in autumn, kikkō in winter.
  - Above and below the field run two strips of matt gold, with a thin fillet around them.
  - At the top there is a lacquered rod with the cord, at the bottom a roller with the knobs.
- **Inside the field there is only a veil.** It is a faintly tinted shadow, a little denser towards the edges, with the column threads at 5%. Nothing behind the blossoms has more contrast than the blossoms.
- **The hidden row fades out.** A sky-coloured mist, 0.3 cells tall, comes down from the gold strip above the blossoms. The incoming pair emerges from the silk instead of popping out of a straight line. The mist stops before the centre of the blossoms in the top row.
- **The panel is a votive tablet (ema).**
  - It is made of grained wood, with the little roof and the knotted cord.
  - It is 4.6 cells tall instead of 6.
  - The next two pairs each sit in their own hollow; the second is smaller.
  - A brushed divider carries a small blossom of the season.
  - The score has calligraphic ink digits.
- **Everything is procedural, with no new images (like ADR 0010).**
  - Silk, patterns, strips, rod, roller, veil, tablet, hollows and mist are quads filled by a new distance-field shader (`mount.wgsl`). The weave of the silk and the grain of the wood come from the brush-stroke texture that already exists.
  - Cords, knot, divider and digits are brush strokes: two new shapes (the brush drop and the piece of cord), tessellated at startup. The petal pipeline draws them, with the same brush strokes and the same watercolour edge.
  - The digits stay seven-segment, because they are recognised at once, but every segment is a stroke with a full start and a sharp exit.
- **Responsibilities.** The renderer's `mount` module decides positions, colours and parameters; the shader draws. The seasonal choices come from `Background`: the silk, the pattern, the cord and the veil from `season` and `previous`, which blend with `mix` during the change; the wood takes the scene's `tint`, like the blossoms.

## Consequences

- **Legibility.** The average contrast between the blossoms and what is behind them is equal to or a little higher than before in all four seasons, and the background of the field is calmer: less variation in light and less texture.
- **Drawing.** The renderer has a third pipeline, a single call for all the ornaments. The shader is long, but every part is a small, independent function.
- **Seasons.** A new season, or an arena, brings its own colours and its own pattern; a new pattern is one more distance function in the shader.
- **Tests.** The pure part (positions, colours, blends between seasons, strokes, digits) is covered by tests. The shader is checked with the `snapshot` example, like the other pipelines (ADR 0005).
- **Menu.** The menu (ADR 0013) is a second scroll hung in front of the game, with the same silk, the same rod, the same roller and the same cord. In place of the field there is washi paper (one more kind in `mount.wgsl`), where the names and values are written in ink with the letters of EB Garamond (ADR 0021), and blossoms, leaves, branch and little bird are painted with the rigs and the brush strokes. The chosen row has a glaze faintly tinted in the colour of the cord and the divider's small blossom on the left. The scroll unrolls from the top when the menu opens and rolls up when it closes. While it is open the tablet almost entirely fades away, so that the scroll does not cut it in half (ADR 0020).
- **Space.** The scroll takes up the margin around the field: the knobs sit in the half cell that the layout leaves at the sides, even when the window is narrow.
- **Portrait.** On a tall, narrow screen the tablet sits above the field, and the scroll hangs from the bottom of the tablet instead of from a nail above the window (ADR 0019).
