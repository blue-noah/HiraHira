# Plan: where the Amiga loses quality

The user's request, 16 December 2026: generate and keep the Amiga raster assets starting from the vector source at full quality, to see where we lose quality. This document rebuilds the chain of each asset family, measures each step and proposes what could be improved. **No proposal is applied to the game: the user decides.**

The images, the measures and the command to redo them were in `assets/build/amiga-quality`, with the complete tables in its `measures.md`: both are retired, and recoverable from git (the status below).

**Status, 16 December 2026.** The user asked to start again from the full-quality format. Proposal 1 is applied and superseded: the chain's masters are now 1280 pixels, round, in 16-bit linear light, and are reduced straight to 40 with the filter that measures best for each family (`assets/build/amiga/README.md`). Also applied: the mask with the halftones towards the background (4.3), the outline in the dark colour of the place, and the digits with the tone closest to the coverage (4.4, which stays at three tones). The simple frost (4.7) is ready as an option but not chosen. The measures below are the earlier ones; the current ones are in `measures.md`, and the before and after comparison, stage by stage, is redone with the `amiga_choice` example.

**Status, 21 December 2026: the campaign is closed.** The tools that took the measures and the folder of their results have left the repository: the examples `amiga_quality` and `amiga_choice` of `hirahira_assets`, `amiga_masters` and `amiga_vector` of `hirahira_render`, the module `hirahira_assets::amiga::quality` with its 5×7 font, the Mitchell filter and the Gaussian blur of `resample.rs`, which only they used, and `assets/build/amiga-quality` with its boards, choices, captures, ideals and measures. The names of files below (`measures.md`, `boards/`, `choices/`, `copperline/`) are of that folder. The last commit that has them all is `f6d0b4e`; to bring them back:

```sh
git checkout f6d0b4e -- assets/build/amiga-quality \
  crates/hirahira_assets/examples/amiga_quality.rs crates/hirahira_assets/examples/amiga_choice.rs \
  crates/hirahira_assets/src/amiga/quality.rs crates/hirahira_assets/src/amiga/resample.rs \
  crates/hirahira_render/examples/amiga_masters.rs crates/hirahira_render/examples/amiga_vector.rs
```

and add `pub mod quality;` back to `crates/hirahira_assets/src/amiga/mod.rs`. The tools are those of that commit: the code they call may have moved on since.

The simple frost (4.7, proposal 11) is retired too, never chosen: the retouched frost is the only one. Its rig, `FROST_SIMPLE` of the `amiga` example, and the `--frost simple` option are in the same commit `f6d0b4e`.

**In short, before.**

- The flower chain loses in all about **6–8 ΔE** on average against the ideal reference, a 40 cell reduced with Lanczos from the 640 master. About a third of this loss is intended: the outline and the simplified rigs.
- The biggest loss we did not choose is the **160 master**: +1.5–1.8 ΔE. The rest is split between the **24 fixed colours**, which dull the greens, the **threshold alpha**, which makes the rim stepped, and the **box filter** (+0.4).
- For the flowers, the steps after the `.hhs` file cost almost nothing: the pair's bank, the bloom and the screen. The 24-bit screen loses nothing.
- The **digits** lose 9 ΔE, all on the edges, because they have three tones.
- The **paintings** lose little: 1–1.8 ΔE up close, 0.5–1 from afar. Floyd-Steinberg at half strength is already the best of the ditherings tried.
- **Copperline** confirms that the screen is the simulated one. It did, however, show a defect that the asset chain does not see: moving flowers appear on alternate rows (section 4).

## 1. How it is measured

- **The ideal reference.** For the flowers, the frost and the ghosts it is the full-quality master: the desktop's brushstroke shader, included, drawn at 1280, reduced to 640 in linear light with premultiplied alpha, then to 40 with Lanczos. For the digits it is the strokes at 448 pixels, reduced 16 times. For the paintings it is the 640×512 in full colour, with veil, shadows and mount. For the mount it is its 24-bit colours.
- **ΔE** is the distance in Oklab × 100: about 2 is barely visible between two neighbouring flat areas. Each stage is measured against the ideal and against the stage it comes from. The flowers are measured over the average colour of the season's veil.
- **The zones.** Each pixel of the reference falls in a zone: edge, detail, gradient or flat. That shows where the loss is (definitions in the README).
- **The checks.** `amiga_quality` redoes the chain with the exporter's functions and checks that it finds the game's files again. It finds the four `.hhs` and `digits.hhs` byte for byte. Of the four `.hhp` it finds the dithering with 0 different pixels. The command writes nothing in `assets/build/amiga`: the SHA-256 sums are the same before and after.

## 2. The chains

| Family | From vector to screen |
|---|---|
| Flowers (open, 2/3, 1/3, bud, turned 30° and 60°) | 1. rig: the catalogue's; asebi, fuji, higanbana, hagi and ryū no tama simplified<br>2. brushstroke shader at 160 pixels, on black and on white, from which the alpha is derived (`assets/art/amiga/blossoms-*.png`)<br>3. `shrink`: 4×4 box in linear light down to 40<br>4. alpha at threshold 0.5<br>5. the nearest in Oklab among the season's 24 fixed colours<br>6. 2-pixel outline → `.hhs`<br>7. landed: playfield on the painting; falling: sprites, with the pair reduced to 13 colours by `choose_few` |
| Bloom | the open flowers of the group, reduced to 8 colours by `choose_few`, then palette animation |
| Frost | FROST rig, then the same steps 2–4 as the flowers<br>`retouch`: 3 ice tones and crystals<br>outline |
| Ghosts | on the desktop the flower's ghost; on the Amiga a 2-pixel square, without corners, in the flower's light tone |
| Digits | analytic strokes, 8×8 samples per pixel, three levels → inks 0–2 |
| Kakejiku and ema | pixel art from `mount.rs`<br>ink and paper on fixed colours 0–2<br>the rest on the nearest colour of the painting's row, without dithering |
| Paintings | JPEG 2720×1530<br>4:3 crop to 2040×1530<br>Lanczos3 in linear light to 640×512<br>veil and shadows<br>17 sets of 32 colours with the copper, Floyd-Steinberg at half strength → `.hhp` |

The screen is interlaced hires with 24-bit colours (BPLCON3): neither the registers nor the copper lose anything.

## 3. The ranking

Each step of the chain, from the most expensive by the difference from the previous stage. The column "Δ ideal" says how much the difference from the ideal grows. The two measures can be far apart: a step can hide the loss of the one before. Mean / p95 / maximum.

| # | Step | ΔE from the previous | Δ ideal | Intended |
|--:|---|--:|--:|---|
| 1 | Ghosts: square instead of the ghost | 15.35 / 38.8 / 48.5 | +15.35 | yes |
| 2 | **Digits: three tones** | 9.18 / 31.9 / 40.9 | +9.18 | |
| 3 | Frost: retouch to 3 tones | 5.61 / 16.8 / 37.2 | +2.97 | yes |
| 4 | Flowers: outline | 3.25 / 33.9 / 45.4 | +2.14 | yes |
| 5 | **Frost: 160 master** | 2.97 / 5.8 / 6.9 | +2.48 | |
| 6 | **Flowers: 160 master** | 2.68 / 6.3 / 17.0 | +1.81 | |
| 7 | Flowers: simplified rigs | 1.93 / 26.1 / 53.9 | +1.93 | yes |
| 8 | **Flowers: 24 fixed colours** | 1.74 / 6.2 / 17.2 | +0.53 | |
| 9 | **Paintings: 32 colours per band, FS at half** | 1.51 / 3.8 / 37.5 | +1.51 | |
| 10 | Paintings: crop and reduction to 640×512 | 1.34 / 5.0 / 48.7 | — | |
| 11 | Frost: outline | 1.27 / 10.8 / 10.8 | +0.99 | yes |
| 12 | **Flowers: threshold alpha** | 1.05 / 9.3 / 30.9 | +0.59 | |
| 13 | Mount: colours of the row | 0.74 / 3.6 / 11.5 | +0.74 | |
| 14 | **Flowers: box filter instead of Lanczos** | 0.69 / 2.3 / 28.9 | +0.54 | |
| 15 | Frost: box filter | 0.55 / 1.5 / 4.5 | +0.55 | |
| 16 | Frost: threshold alpha | 0.39 / 3.0 / 14.8 | +0.18 | |
| 17 | Bloom with two kinds | 0.36 / 0.0 / 36.0 | +0.13 | |
| 18 | Flowers: on the screen, on the painting | 0.15 / 1.6 / 11.1 | +0.37 | |
| 19 | Frost: on the screen | 0.08 / 0.8 / 2.3 | +0.39 | |
| 20 | Flowers: pair bank, 13 colours | 0.03 / 0.0 / 25.1 | +0.00 | |
| 21 | Bloom with one kind | 0.01 / 0.0 / 16.6 | −0.00 | |

For the flowers, from the ideal to the `.hhs` file, the mean difference is 5.3–7.7 ΔE for the catalogue flowers. For the simplified ones it is higher: asebi 18.0, hagi 14.7, ryū no tama 12.6, fuji 11.5, higanbana 8.2. The table "The flower steps, flower by flower" in `measures.md` splits it by step.

The spring flowers, from the rig to the screen, are on the board `boards/blossoms-spring-open.png`.

## 4. The biggest losses

### 4.1 The 160 master (+1.5–1.8 ΔE for the flowers, +2.5 for the frost)

The master in `assets/art/amiga` is drawn straight at 160 pixels and reduced with a box. Against the 640 master reduced the same way, it loses in all zones, not only on the rims: in the gradient zone the mean difference rises from 1–2 to 3–5. The heat maps have a dark diagonal line, and the difference changes sign across it. It means that at 160 the shader gives the flower a different light, not just less detail. It is probably the highlight or the scale of the brushstroke, which depend on the size in pixels; to know for sure, the shader needs to be looked at. This step weighs more than the fixed colours and the alpha put together, and it is the easiest to remove.

The images: `boards/blossoms-*-open.png`, in the columns "box from 640" and "master 160", and `boards/blossoms-*-frames.png`.

### 4.2 The 24 fixed colours (+0.4–0.5 ΔE on average, much more on some flowers)

The average is low, but the damage is in a few places, and it shows:

- The green leaves of asebi and the stem of fuji turn yellow-brown. The season's palette is cut for the petals and has no green.
- The most expensive steps, measured from the previous stage, are ryū no tama (4.7), himawari (3.7), hagi (3.6) and hanashōbu (3.5).
- The petal gradients become blotches: the unique colours drop from about 13,000 to 23.

### 4.3 The threshold alpha (+0.4–0.7 ΔE, all on the rim)

65–70 % of the loss is in the edge zone: the rim becomes stepped. On the screen the step costs little, because the 2-pixel outline covers the rim right after. It matters more for the flowers without a light outline and for the frost.

### 4.4 The three-tone digits (9.2 ΔE, 100 % on the edge)

The reference has a soft rim; the Amiga has only 3 inks, 0–2. The shape of the digits stays, but they lose the softness of the strokes (`boards/digits.png`). It must be read with caution: ΔE punishes every step, even those a pixel artist would put there on purpose.

### 4.5 The paintings (1.0–1.8 ΔE up close, 0.5–1.0 from afar)

- **The crop and the reduction** cost 1.0–1.6. 25 % of the image goes, and the fine detail is lost at 640×512. It is unavoidable at the screen's resolution.
- **The quantisation** costs 73 % in the gradients, that is sky, haze and veil. In the heat maps you can see the rows where the copper changes set. The thin branches and the pink petals under the veil lose colour (`boards/painting-*-zones.png`).
- **The variants** show that the current choice is the best among those tried, once measured from afar, where the dithering blends:

| Dithering (spring) | Up close | From afar |
|---|--:|--:|
| **Game: FS at half strength, 32 colours per band** | 1.56 | **0.86** |
| No dithering | 1.51 | 0.97 |
| Bayer 4×4 | 1.66 | 0.97 |
| FS at full strength | 2.75 | 1.06 |
| 32 global colours, without copper | 1.94 | 1.04 |

The other seasons give the same order (`boards/painting-*-variants.png`). The copper gives about 20 % less difference than a single palette.

### 4.6 What only the real screen shows

The Copperline captures are in `copperline/`. The executable is from the branch `feat/amiga-hires`, the demo after 40 and 53 seconds, and they confirm two things:

- **The painting is the simulated one.** Outside the field and the ema it matches the `02-amiga` stage in 99.7 % of the pixels. The differences are in the first 4 rows and in 24 pixels at the bottom right, and I did not look for their cause.
- **Moving flowers appear on alternate rows.** This is the case for the falling pair, the melting flowers and the walls of the landing squares: every other row lets the painting show through (`copperline/demo-53s-pair-8x.png`). The still flowers in the field are whole. It looks as if the game draws the moving objects in one field only: on a real interlaced screen they would flicker at 25 Hz and lose half the vertical resolution. This step is not in the asset chain, and the other branch is working on it. I point it out because, when it is there, it costs more than any other flower step. It has to be checked on that branch.

### 4.7 A simpler frost

The game's frost loses more than the flowers: the retouch to 3 tones costs 5.6 ΔE from the previous stage, and the brushstrokes and the small crystals do not hold up at 40 pixels. To try an alternative there is `FROST_SIMPLE`, in the renderer's `amiga` example, next to the simplified rigs. The game does not use it. It is a closed bud between two large petals: the one on the left is in the light, white with frost; the one on the right is in shadow, with the ice ball and a large crystal. It has four flat tones, the three of the Amiga's ice and white, and no part under 4 pixels, apart from the tips of the crystal.

`amiga_quality` puts it through the same chain (family `frost-simple`, `boards/frost-simple.png`).

| Step | Game frost | Simple frost |
|---|--:|--:|
| 160 master (from the previous) | 2.97 | 2.28 |
| Retouch to 3 tones (from the previous) | 5.61 | 3.54 |
| Retouch: Δ ideal | +2.97 | +0.56 |
| `.hhs` file against its own ideal | 7.16 | 4.53 |

The two columns each have their own ideal reference, so the numbers measure how well each rig survives the chain, not which one is prettier.

Two remarks:

- The game's retouch chooses the three tones by smoothed lightness, and it also brings the bud into the light tone, though it is in the mid tone. The bud and the lit petal become a single blotch. With a rig already in flat tones it would be better to give each pixel the nearest ice tone.
- Even with flat shapes and no brushstrokes, the 160 master costs 1.9 ΔE towards the ideal. So the loss of the 160 master does not come only from the brushstrokes (section 4.1).

## 5. The proposals

The estimated gain is in mean ΔE towards the ideal, out of a total for the flowers of about 6–8. The estimates come from the measures above. None has been tried in the game.

| # | Proposal | Cost | Estimated gain |
|--:|---|---|---|
| 1 | **160 masters from the 640 masters.** The `amiga` example would draw at 1280 and reduce in linear light, as `amiga_masters` already does. Or the dependency on the size in pixels is fixed in the shader. | Low: half a day. The export goes from a few seconds to about 30, and all the `.hhs` change. | **−1.5–1.8** for the flowers, −2.5 for the frost. It is the best value. |
| 2 | **Lanczos instead of the box** in `shrink`, in linear light, with premultiplied alpha. | Very low: a few lines and a test. | −0.4–0.5, with sharper petals. |
| 3 | **A palette per season that looks at the whole flowers.** A reserved green, or a weight for the area of each flower, so that leaves and stems do not disappear. | Low–medium: `season_flowers` changes, same 18 slots. | Small on average (−0.2), large where needed: asebi and fuji get their leaves back; −2–3 on the steps of ryū no tama, himawari and hagi. |
| 4 | **More colours for the flowers.** Today the flowers have 18 slots, the bloom 8 and the paintings 32. The flowers could be given 2–4 of the paintings' slots, going to 28–30 per band. The bloom is not touched: it is needed for the animation. | Medium: the colour map, the copper and the game change. | −0.3–0.5 on the flowers. It costs the paintings a rough estimate of +0.1–0.2, to be measured. |
| 5 | **Halftones on the rim, towards the veil.** The pixels with alpha between 0.25 and 0.75 take the fixed colour nearest to the mix of flower and average veil colour, instead of disappearing or staying solid. | Low in the exporter. The result, however, depends on the painting underneath, which under the field is veiled and fairly uniform. | −0.3–0.5 on the rim, where the outline does not cover. It shows mostly on the frost and on the ghosts. |
| 6 | **Ordered or diffusion dithering in the paintings.** | Nothing to do: the measured variants are all worse than the current choice. | None. FS at half strength is kept. |
| 7 | **Hand retouching of the 40×40 cells**, at least of the simplified flowers (asebi lost its second row of bells) and of the buds. | High: 30 flowers × 6 frames × 4 seasons, to redo at every rig change. | The largest in perceived quality, not measurable with ΔE. Worth it only for a few flowers, after proposals 1–3. |
| 8 | **Outline.** For the white flowers, kuchinashi, shūmeigiku and suisen, the outline costs 4–7 ΔE. A lighter outline tone could be used, or 1 pixel instead of 2. | Low. | −1–2 on those flowers, at the price of some legibility on the painting. It is a design choice. |
| 9 | **Digits with 4–5 tones**, taking the paper and ink colours from the ema's row. Or digits drawn by hand at 28 pixels. | Medium. | From −9 to about −4 on the edge of the digits. Pixel art does not improve ΔE but can read better. |
| 10 | **Moving flowers on both fields** (section 4.6). | To be assessed on the branch `feat/amiga-hires`: it costs blitter time. | For the moving flowers, it gives back half the rows. It is the most visible gain, if the defect is confirmed. |
| 11 | **The simple frost** instead of `FROST` on the Amiga, with the retouch to the nearest ice tone (section 4.7). | Low: the rig is ready; the rule of the retouch to the nearest tone has to be written. | From 7.2 to about 4.5 on the frost; the shape reads better at 40 pixels. The user chooses it by looking at the boards. |

The recommended order for the user: **10** (check first), **1**, **2**, **3**. Then, if still needed, **11**, **5** and **8**. Proposals 6 and 7 can be left.

## 6. What it does not cover

- The measure sees colour differences, not perceived shape. The outline and the squares are intended, and their ΔE says how much they cost, not whether they are wrong.
- The simplified rigs are measured against the catalogue: they measure how different the Amiga flower is from the desktop one, not how ugly it is.
- The screen stage of the flowers is simulated by the code, with the flowers on the quantised painting. Copperline confirms the painting, but the captures are not compared pixel by pixel with the flowers: they are moving and on alternate rows.
