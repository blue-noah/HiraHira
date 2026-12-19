# HiraHira — title screen "The pond": Nano Banana brief

> Note: the game draws the title screen entirely as vectors, in `pond.wgsl` (ADR 0028): there are no
> images of the pond in the game. The images generated from this brief, in `concept/pond-*.jpeg`,
> are only the art direction: shapes, palette, light and proportions. Where they went wrong the game
> does not follow them:
>
> - in `pond-koi.jpeg` the second row bends the wrong way: a koi turning curves its body into the
>   turn, with the tail on the side of the turn, as in a mirror image of that row;
> - in `pond-water.jpeg` the water has vertical dark bands: the game's water has none, only the
>   gradient, the vignette and a thin network of caustics;
> - in `pond-keyframe.jpeg` the chosen petal is hardly brighter than the others: in the game it is
>   clearly brighter, and larger by a little;
> - the keyframe has four petals: the game has three, Play, Settings and Quit, and the layout keeps
>   room for a fourth.

You are generating reference art for the title screen of **HiraHira**, a calm falling-blossom
puzzle game. The game redraws everything as vectors, so these images are the art direction to
match: shapes, palette, light, proportions. Follow this brief literally.

Global rules for every image:
- Elegant, refined, minimal. Japanese garden pond seen from directly above (top-down, orthographic).
- Soft painterly illustration with clean, well-defined shapes and gentle gradient shading. Calm, not realistic, not cartoonish.
- One soft light from the top-left. Water colours: deep teal ink #0A2229, #0F3139, #16424B, with light caustics #B8EBE6 at low opacity.
- No text, no letters, no numbers, no logos, no UI, no frames, no watermark, no signature.
- No glow, no bloom, no lens flare, no sparkles, no outline strokes, no ink contours.
- Highest resolution available. One image per generation. Before each image, write only its file name.

## 01_pond_keyframe.png — the whole title screen, 16:9
Top-down view of a still koi pond at dusk, deep teal water filling the whole frame.
Upper centre: an empty calm area of water (the title will be drawn there).
Centre: four large floating sakura petals, pale pink #F6E3E7 with a soft deeper pink base #D9B2BD,
each about one fifth of the frame wide, gently rotated, arranged in a loose diamond, blank
(no writing). The upper-left petal is brighter #FFF4F6 and sits in the centre of three thin concentric ripple rings.
Under the surface, slightly blurred by the water: a kohaku koi (white with red-orange patches) curving
below the bright petal, a tancho koi (white with a single round red spot on the head) upper right,
an ogon koi (metallic gold) lower right. Their soft shadows fall on the deeper water.
Four lily pads (round with a narrow notch, sage green #6F9A5E to #3F6A45, fine light veins), two at the
left edge, two at the right edge; one pale pink lotus bud on the largest pad.
A few tiny sakura petals drift on the surface, each with a faint ripple ring.
Soft dark vignette at the corners.

## 02_koi_sheet.png — the koi, 21:9, flat #0000FF background
Exactly 8 koi in 2 rows of 4, top-down, each centred in its own invisible cell, all facing right,
same scale, each about 70% of its cell wide. No water, no shadow, no ripples.
Row 1, straight body: kohaku (white #FBF6EE, red-orange patches #D9452B), tancho (white, one round red spot #D23B2A on the head),
ogon (metallic gold #F2C56A to #CF9636), showa (black #1E1A1A with red and white patches).
Row 2, the same four koi with the body gently curved to the left.
Translucent fan-shaped tail and pectoral fins, slightly lighter than the body.

## 03_koi_swim_cycle.png — one kohaku swimming, 21:9, flat #0000FF background
Exactly 8 frames in 2 rows of 4 of the same kohaku koi, top-down, facing right, same scale and position
in each cell: one full swim cycle, the body and tail bending side to side in a smooth wave,
frame 1 straight, frame 3 body curved up, frame 5 straight, frame 7 body curved down.

## 04_lily_pads.png — pads and lotus, 21:9, flat #0000FF background
Exactly 10 items in 2 rows of 5, top-down, each centred in its cell.
Row 1: five lily pads of different sizes and rotations, round with a narrow notch, sage green
#6F9A5E to #3F6A45, fine light radial veins #A9C48F, slightly curled darker rims #2F5537.
Row 2: a closed lotus bud (pale pink #F3C9D3, tips #E7A6B8); a half-open lotus; a fully open lotus
seen from above with a yellow centre; a small pad with a bud on it; a single fallen lotus petal.

## 05_petals.png — floating sakura petals, 21:9, flat #0000FF background
Exactly 10 items in 2 rows of 5, top-down, each centred in its cell, all pointing right.
Row 1, large blank menu petals (no writing): resting #F6E3E7 to #D9B2BD; chosen, brighter #FFF4F6 to #EEBAC7;
resting tilted 10 degrees; resting slightly curled at the edges; chosen slightly lifted.
Row 2, small drifting petals: five single sakura petals with a small notch at the wide end,
pale pink #F2CFD8, different rotations, each about one third of its cell.

## 06_water.png — the empty pond surface, 16:9
The same water as 01, completely empty: no koi, no pads, no petals, no ripples.
Deep teal gradient, lighter towards the upper left, darker at the corners, with a delicate network of
soft light caustics. Seamless-looking, calm, no reflections of the sky.
