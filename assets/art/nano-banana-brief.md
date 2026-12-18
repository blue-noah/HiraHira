# HiraHira — Sprite and Background Generation Brief

> Note: since step 5 of the plan `docs/plans/vector-animations.md` the sprites are vector-based and drawn by the code (ADR 0010); sheets 01–06 have been removed. The brief is still used for the backgrounds (images 07–10).

You are generating the production art for **HiraHira**, a relaxing, casual puzzle game where
blossoms fall into a board and are blown away by the wind when matched. This document is the
complete and only specification. Follow it literally. Do not add, remove or reinterpret anything.

## Relation to the sprite sheet you generated earlier

Earlier in this conversation you generated a "master botanical blossom sprite sheet" with five
flowers on a dark blue background. It was a concept sheet, and it was a success: **keep its art
style**: the same painting technique, the same flower designs, the same level of detail and the
same friendly look. Each flower in this brief is the same flower as in that sheet.

That sheet was **not** usable as production art. In everything except the painting style, this
brief replaces it entirely:

- No title, no headings, no labels, no panels, no frames: this brief forbids all text and UI.
- No dark blue background: use the flat `#0000FF` background defined below.
- No glow, no light trails, no merge effects, no dust under falling flowers: effects are added
  later by the game engine.
- A different set of sprites and frames, in a different order, as listed below.
- The wisteria becomes a compact rounded cluster instead of a hanging one.
- The colors are the exact values listed below, even where they differ slightly from that sheet.

If that earlier sheet is not available in this conversation, follow the style described in this
brief.

## What to produce

Produce **10 separate images**, one per section in "Image list", **in the order listed**.

- Each image is a separate, standalone generation. Never combine two images into one.
- Before each image, write only its file name on one line (for example `01_sakura.png`).
- If you cannot produce all 10 in one reply, produce as many as you can in order and stop.
  When the user replies `continue`, resume from the next image in the list.
- Use the highest resolution available for every image.
- Do not ask questions. Do not offer alternatives or variations. Do not add commentary.

## Global rules for sprite sheets (images 01 to 06)

These rules apply to every sprite sheet without exception.

**Canvas**
- Aspect ratio 21:9, landscape.
- Background: one flat, perfectly uniform **pure blue `#0000FF`** across the entire canvas.
  No gradient, no texture, no noise, no vignette, no lighting on the background, no shadow cast
  on the background. Every background pixel is exactly `#0000FF`.

**Layout**
- Exactly **10 sprites** arranged in **2 rows of 5**.
- The canvas is divided into 10 equal invisible cells (2 rows × 5 columns).
  Each sprite is centered in its own cell.
- Generous empty blue space around every sprite. Nothing touches, nothing overlaps, nothing
  crosses into a neighbouring cell. Particles and petals of a sprite also stay inside its cell.
- No text, no letters, no numbers, no labels, no titles, no captions, no borders, no frames,
  no grid lines, no panels, no UI elements, no watermark, no signature.

**Style**
- Soft painterly illustration with clean, simple shapes and gentle gradient shading,
  in the spirit of a high-quality casual mobile game. Friendly and calm, not realistic.
- Front view, flat-on, as seen from directly in front.
- Single light source from the top-left, soft shading only.
- **Forbidden**: glow, bloom, halo, lens flare, sparkles (unless the sprite is a sparkle),
  drop shadows, cast shadows, motion lines, speed lines, dust clouds, outline strokes,
  ink contours, blur, depth of field.
- Edges are crisp and clean against the blue background.

**Scale and alignment**
- In its resting pose a flower fills about **70% of its cell** in width and height.
- All sprites in a sheet use the same scale.
- The bottom edge of every flower sits on the same horizontal baseline within its cell.

**Colors**
- Use only the colors listed for that image, with light and dark shades of them for shading.
- Never use pure blue `#0000FF` or any color close to it inside a sprite.

## Flower sheet structure (images 01 to 05)

Every flower sheet has the same 10 sprites, in this exact order.

Row 1, left to right:

1. **BASE** — the flower at rest, fully open.
2. **LANDING 1** — the same flower slightly squashed: about 90% of its height and 108% of its
   width, petals slightly folded inward.
3. **LANDING 2** — maximum squash: about 80% of its height and 115% of its width, petals folded
   into a cup shape.
4. **LANDING 3** — slight rebound: about 105% of its height and 96% of its width, petals
   reopening.
5. **BRIDGE** — a short horizontal green stem `#5E9E4A` with two tiny leaves `#7DBA5C`,
   flat-cut at both ends, about as long as the flower is wide, about one fifth as thick.
   No flower on it. Centered vertically in its cell.

Row 2, left to right — the flower is gently blown away by a wind coming from the left:

6. **WIND 1** — the flower intact, its petals starting to lift and bend toward the right.
7. **WIND 2** — two or three petals detaching and swirling toward the right.
8. **WIND 3** — the flower opened apart, most petals scattered in a loose spiral.
9. **WIND 4** — only four or five petals left, drifting toward the right and smaller.
10. **WIND 5** — only the last two or three tiny petals, almost gone.

In the wind sprites the petals keep the colors of the flower. No wind strokes are drawn.

## Image list

### 01_sakura.png

Flower sheet (see "Flower sheet structure") for a **sakura cherry blossom**:
5 rounded petals, each with a small notch at its tip, soft pink `#F4A6C0`,
deeper pink center `#D9668F`, a few tiny stamens in `#D9668F`.

### 02_camellia.png

Flower sheet (see "Flower sheet structure") for a **camellia**:
rounded petals in overlapping layers forming a full, round flower, deep crimson `#C8203A`,
a golden stamen cluster `#F2C14E` in the center.

### 03_wisteria.png

Flower sheet (see "Flower sheet structure") for a **wisteria**:
a **compact, rounded cluster** of small florets, shaped to fit inside a square.
It is NOT long and NOT hanging. Lavender `#9A72D9` with lighter tips `#C9B3F0`.

### 04_forsythia.png

Flower sheet (see "Flower sheet structure") for a **forsythia**:
4 narrow pointed petals forming a star, golden yellow `#FFC52E`,
a small orange center `#F08A1C`.

### 05_jade.png

Flower sheet (see "Flower sheet structure") for a **jade blossom**:
a succulent-like rosette of thick rounded petals arranged in a spiral, mint green `#4FCFA3`,
darker center `#1E8F6E`.

### 06_common.png

Sprite sheet following the global rules, with these 10 sprites.

Row 1, left to right — an obstacle piece: a closed flower bud covered in frost:

1. **FROST BUD** — a closed, round flower bud, sage grey `#8E9C98`, with a light frost coating
   `#DDE6E8`. Fills about 70% of its cell.
2. **FROST BUD MELT 1** — the same bud, its frost cracking, a few small flakes falling off.
3. **FROST BUD MELT 2** — the frost mostly gone, the bud breaking into a few pieces.
4. **FROST BUD MELT 3** — only a few small grey flakes left.
5. **SPARKLE** — a small burst of 6 to 8 four-pointed stars of different sizes,
   pure white `#FFFFFF` only.

Row 2, left to right — neutral elements, in white `#FFFFFF` and light grey `#D0D0D0` only:

6. **WIND SWIRL 1** — a soft spiral gust of wind made of a few smooth curved strokes.
7. **WIND SWIRL 2** — the same gust, more open and dissolving into thinner strokes.
8. **PETAL 1** — a single rounded petal, seen from the front.
9. **PETAL 2** — a single long, pointed petal, seen from the front.
10. **PETAL 3** — a single petal slightly curled, seen at an angle.

### Global rules for backgrounds (images 07 to 10)

These rules replace the sprite-sheet rules for images 07 to 10.

- Aspect ratio 16:9, landscape, highest resolution available.
- A calm traditional Japanese garden, painted in the same soft painterly style as the sprites.
- Soft, dreamy, slightly out of focus, low contrast and muted colors, so that bright game pieces
  placed on top remain highly readable.
- The central third of the image is calmer and emptier than the edges: a game board will cover
  it. Keep the interesting details near the left and right edges.
- No people, no animals, no buildings in the center, no text, no logos, no UI, no frames.

### 07_background_spring.png

Background following the background rules: **spring**, cherry trees in full bloom,
soft pink petals in the air, at golden hour.

### 08_background_summer.png

Background following the background rules: **summer**, lush green maple trees and a calm pond
with water lilies, warm afternoon light.

### 09_background_autumn.png

Background following the background rules: **autumn**, red and orange maple trees,
a few leaves on the ground, at sunset.

### 10_background_winter.png

Background following the background rules: **winter**, a snow-covered garden with
a few red plum blossoms on bare branches, soft blue evening light.

## Final check before each image

Before outputting each image, verify:

- [ ] Sprite sheets: background is entirely flat `#0000FF`.
- [ ] Sprite sheets: exactly 10 sprites, 2 rows of 5, in the listed order.
- [ ] Sprite sheets: no sprite touches another sprite or crosses into another cell.
- [ ] No text, labels, numbers, borders or grid lines anywhere.
- [ ] No glow, shadows, motion lines or outlines.
- [ ] Only the listed colors are used.
- [ ] The file name line precedes the image.
