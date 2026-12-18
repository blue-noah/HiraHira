# The choices of the Amiga chain, measured

Measures by `amiga_choice`: ΔE (Oklab × 100) seen from near / from far (blur of 0.5 and 1.5 screen pixels), against the full-quality master, over the veiled field of the season's painting.

- spring: the best filter for the final stage is area+contrast 0.50
- summer: the best filter for the final stage is lanczos3
- autumn: the best filter for the final stage is area+contrast 0.25
- winter: the best filter for the final stage is area+contrast 0.50

## Flowers: the reduction filters

Mean of the four seasons. Reduction: the cell with the true alpha; final: the chain's mask, the halftones and the 24 fixed colours chosen for that filter, without the outline.

| filter | reduction | final |
|---|---|---|
| area | 0.40 / 0.10 | 1.03 / 0.66 |
| lanczos3 | 0.37 / 0.14 | 1.00 / 0.66 |
| mitchell | 0.49 / 0.13 | 1.08 / 0.70 |
| area+contrast 0.25 | 0.32 / 0.09 | 0.99 / 0.64 |
| area+contrast 0.50 | 0.32 / 0.14 | 0.99 / 0.65 |
| area+contrast 0.75 | 0.38 / 0.21 | 1.01 / 0.69 |
| area+contrast 1.00 | 0.47 / 0.28 | 1.04 / 0.72 |

## Flowers: the one-bit mask

With the chain's filter, without the 24 colours.

| season | rule | near / far |
|---|---|---|
| spring | threshold at 0.50, colour without the alpha | 0.40 / 0.18 |
| spring | threshold at 0.50, halftones towards the background | 0.35 / 0.15 |
| spring | threshold at 0.45, halftones towards the background | 0.34 / 0.13 |
| spring | threshold at 0.40, halftones towards the background | 0.34 / 0.13 |
| spring | threshold at 0.35, halftones towards the background | 0.33 / 0.13 |
| spring | threshold at 0.30, halftones towards the background | 0.34 / 0.13 |
| spring | threshold at 0.25, halftones towards the background | 0.34 / 0.14 |
| summer | threshold at 0.50, colour without the alpha | 0.50 / 0.24 |
| summer | threshold at 0.50, halftones towards the background | 0.42 / 0.18 |
| summer | threshold at 0.45, halftones towards the background | 0.40 / 0.16 |
| summer | threshold at 0.40, halftones towards the background | 0.40 / 0.15 |
| summer | threshold at 0.35, halftones towards the background | 0.40 / 0.15 |
| summer | threshold at 0.30, halftones towards the background | 0.40 / 0.15 |
| summer | threshold at 0.25, halftones towards the background | 0.41 / 0.16 |
| autumn | threshold at 0.50, colour without the alpha | 0.47 / 0.23 |
| autumn | threshold at 0.50, halftones towards the background | 0.39 / 0.19 |
| autumn | threshold at 0.45, halftones towards the background | 0.37 / 0.16 |
| autumn | threshold at 0.40, halftones towards the background | 0.36 / 0.15 |
| autumn | threshold at 0.35, halftones towards the background | 0.36 / 0.14 |
| autumn | threshold at 0.30, halftones towards the background | 0.36 / 0.14 |
| autumn | threshold at 0.25, halftones towards the background | 0.36 / 0.15 |
| winter | threshold at 0.50, colour without the alpha | 0.35 / 0.14 |
| winter | threshold at 0.50, halftones towards the background | 0.31 / 0.13 |
| winter | threshold at 0.45, halftones towards the background | 0.30 / 0.11 |
| winter | threshold at 0.40, halftones towards the background | 0.30 / 0.10 |
| winter | threshold at 0.35, halftones towards the background | 0.29 / 0.10 |
| winter | threshold at 0.30, halftones towards the background | 0.29 / 0.09 |
| winter | threshold at 0.25, halftones towards the background | 0.29 / 0.09 |

## Flowers: before and after, stage by stage

The outline is intended: it adds a shadow the master does not have, and the stage with the outline moves away from the master on purpose.

| season | stage | near / far |
|---|---|---|
| spring | before: 160 master, box to 40 | 1.44 / 1.30 |
| spring | before: threshold at 0.5 | 1.51 / 1.33 |
| spring | before: 24 fixed colours | 1.67 / 1.43 |
| spring | before: `.hhs` with the outline | 2.52 / 2.17 |
| spring | now: 1280 master, chain filter | 0.30 / 0.09 |
| spring | now: mask from 0.35, halftones towards the background | 0.33 / 0.13 |
| spring | now: 24 fixed colours | 0.97 / 0.65 |
| spring | now: `.hhs` with the outline | 1.84 / 1.35 |
| summer | before: 160 master, box to 40 | 1.57 / 1.40 |
| summer | before: threshold at 0.5 | 1.69 / 1.45 |
| summer | before: 24 fixed colours | 1.89 / 1.59 |
| summer | before: `.hhs` with the outline | 3.10 / 2.73 |
| summer | now: 1280 master, chain filter | 0.37 / 0.11 |
| summer | now: mask from 0.35, halftones towards the background | 0.40 / 0.15 |
| summer | now: 24 fixed colours | 1.11 / 0.71 |
| summer | now: `.hhs` with the outline | 2.23 / 1.67 |
| autumn | before: 160 master, box to 40 | 1.41 / 1.28 |
| autumn | before: threshold at 0.5 | 1.53 / 1.33 |
| autumn | before: 24 fixed colours | 1.67 / 1.44 |
| autumn | before: `.hhs` with the outline | 3.16 / 2.85 |
| autumn | now: 1280 master, chain filter | 0.33 / 0.11 |
| autumn | now: mask from 0.35, halftones towards the background | 0.36 / 0.14 |
| autumn | now: 24 fixed colours | 0.93 / 0.60 |
| autumn | now: `.hhs` with the outline | 2.28 / 1.75 |
| winter | before: 160 master, box to 40 | 1.34 / 1.19 |
| winter | before: threshold at 0.5 | 1.38 / 1.21 |
| winter | before: 24 fixed colours | 1.55 / 1.31 |
| winter | before: `.hhs` with the outline | 2.50 / 2.15 |
| winter | now: 1280 master, chain filter | 0.27 / 0.07 |
| winter | now: mask from 0.35, halftones towards the background | 0.29 / 0.10 |
| winter | now: 24 fixed colours | 0.96 / 0.62 |
| winter | now: `.hhs` with the outline | 1.87 / 1.36 |

## Frost

One cell, over the spring field.

| stage | against `FROST` | against `FROST_SIMPLE` |
|---|---|---|
| before: 160 master, box to 40 | 1.84 / 1.77 | |
| before: retouch | 2.80 / 2.30 | |
| now, area: reduction / retouch | 0.42 / 0.11 / 2.38 / 1.65 | |
| now, area: simple frost, reduction / ice tones | 9.29 / 8.35 | 0.43 / 0.14 / 1.20 / 0.89 |
| now, lanczos3: reduction / retouch | 0.36 / 0.11 / 2.38 / 1.63 | |
| now, lanczos3: simple frost, reduction / ice tones | 9.35 / 8.35 | 0.39 / 0.15 / 1.23 / 0.94 |
| now, mitchell: reduction / retouch | 0.51 / 0.13 / 2.36 / 1.67 | |
| now, mitchell: simple frost, reduction / ice tones | 9.36 / 8.40 | 0.53 / 0.17 / 1.25 / 0.93 |
| now, area+contrast 0.25: reduction / retouch | 0.32 / 0.09 / 2.46 / 1.75 | |
| now, area+contrast 0.25: simple frost, reduction / ice tones | 9.29 / 8.30 | 0.34 / 0.11 / 1.20 / 0.88 |
| now, area+contrast 0.50: reduction / retouch | 0.32 / 0.12 / 2.63 / 1.99 | |
| now, area+contrast 0.50: simple frost, reduction / ice tones | 9.30 / 8.30 | 0.36 / 0.15 / 1.22 / 0.91 |
| now, area+contrast 0.75: reduction / retouch | 0.38 / 0.17 / 2.75 / 2.15 | |
| now, area+contrast 0.75: simple frost, reduction / ice tones | 9.29 / 8.26 | 0.45 / 0.22 / 1.24 / 0.93 |
| now, area+contrast 1.00: reduction / retouch | 0.48 / 0.23 / 3.09 / 2.59 | |
| now, area+contrast 1.00: simple frost, reduction / ice tones | 9.29 / 8.26 | 0.55 / 0.28 / 1.24 / 0.94 |

## Digits

The sheet of the ten digits on the ema's paper, against the true coverage at 8 × 8 samples, blurred by 0.5 and 1.5 pixels.

| tones | near / far |
|---|---|
| before: fixed thresholds at 3/4, 9/20 and 1/5 | 3.22 / 1.51 |
| now: the tone nearest to the ink on the paper | 2.22 / 1.31 |

## Paintings: the reduction filters

The crop of the source in linear light against the reduced screen, enlarged to the pixel at the size of the source; both blurred by 1 and 3 screen pixels. Before the veil and the colours.

| painting | filter | near / far |
|---|---|---|
| garden-autumn | area | 0.41 / 0.18 |
| garden-autumn | lanczos3 | 0.39 / 0.18 |
| garden-autumn | mitchell | 0.42 / 0.18 |
| garden-autumn | area+contrast 0.25 | 0.39 / 0.18 |
| garden-autumn | area+contrast 0.50 | 0.40 / 0.18 |
| garden-spring | area | 0.35 / 0.15 |
| garden-spring | lanczos3 | 0.33 / 0.15 |
| garden-spring | mitchell | 0.36 / 0.15 |
| garden-spring | area+contrast 0.25 | 0.33 / 0.15 |
| garden-spring | area+contrast 0.50 | 0.34 / 0.15 |
| garden-summer | area | 0.43 / 0.18 |
| garden-summer | lanczos3 | 0.40 / 0.18 |
| garden-summer | mitchell | 0.44 / 0.18 |
| garden-summer | area+contrast 0.25 | 0.40 / 0.18 |
| garden-summer | area+contrast 0.50 | 0.41 / 0.18 |
| garden-winter | area | 0.29 / 0.13 |
| garden-winter | lanczos3 | 0.27 / 0.13 |
| garden-winter | mitchell | 0.29 / 0.13 |
| garden-winter | area+contrast 0.25 | 0.27 / 0.13 |
| garden-winter | area+contrast 0.50 | 0.28 / 0.13 |

## Paintings: the `.hhp` file, before and after

The decoded screen against the reduced and veiled painting (before the colours), outside the mount, blurred by 0.5 and 1.5 pixels.

| painting | before | now |
|---|---|---|
| garden-autumn | 1.33 / 0.98 | 1.33 / 0.98 |
| garden-spring | 1.20 / 0.91 | 1.20 / 0.91 |
| garden-summer | 1.35 / 1.06 | 1.35 / 1.06 |
| garden-winter | 0.72 / 0.55 | 0.72 / 0.55 |
