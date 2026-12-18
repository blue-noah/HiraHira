# 12. The blossom catalogue is code

## Status

Accepted.

## Context

The core knows six nameless slots (ADR 0011). Which blossom fills a slot depends on the season shown and, later on, on the arena (plan `seasonal-blossoms.md`): 4 seasons × 6 blossoms for each arena, each with its own species, silhouette, colours and source.

This data must follow precise legibility rules: in every season six different silhouettes, and colours that stay distinct in greyscale and for people who see colours differently, in every prefix of the slots. If the rules remain a document, the first new blossom can break them without anyone noticing.

Until today the blossom rigs lived in the renderer (ADR 0010), together with the code that draws them.

## Decision

- A new crate, `hirahira_garden`, is the single source of truth for arenas, seasons and blossoms. Like the core it is `no_std` and without allocations: only `const` data. It depends only on `hirahira_core`, for `Variety`. With the arenas, `Season` also lives in the catalogue (ADR 0022).
- The types:
  - `Arena`: a place with its seasons, from 2 to 6, and its point on the atlas. For now there is only `JAPANESE_GARDEN`, with 4 (ADR 0022);
  - `SeasonSet`: the 6 blossoms in slot order, the light, the month it starts in, the painting, the scroll colours and the sounds of the season;
  - `Flower`: Japanese and English name, species, silhouette, rig and source;
  - `Silhouette`: the fixed taxonomy of silhouettes;
  - `Family`: the colour family of each slot, the same in all seasons (yellow, blue, crimson, white, pink, violet);
  - `Season`: a season of an arena, the one the presentation shows;
  - `Blossom`: a catalogue blossom by name, that is season + slot.
- The rig data (`Rig`, `Whorl`, `Fill`, `Palette`, `Shape` and the Bézier outlines) moves from the renderer to the catalogue. The renderer depends on the catalogue, not the other way round: it keeps the tessellator, the petal poses, the computed silhouette, the shader and the rigs that are not blossoms (stems, frost, little stars, flying petals).
- A whorl can have colours of its own and behave as a petal (`Fill::Painted`): leaves, sepals, the corona of the narcissus. The wind carries them away with the petals.
- The legibility rules are catalogue tests, on every season of every arena and on every prefix of the slots from 2 to 6:
  - all silhouettes different, and at most one unique shape per season;
  - slot colours (the body of the petals, `rig.palette.middle`) at least 14 apart in Oklab × 100 with normal colour vision, at least 7 in the Machado, Oliveira and Fernandes (2009) simulations of protanopia, deuteranopia and tritanopia, at full severity, and at least 6 apart in lightness (the greyscale);
  - the colour of each slot within its family, measured in Oklch;
  - every gradient darkens from the tip to the base; every rig stays within the renderer's element limit and has at least one petal for the wind.
- The renderer draws the blossom of the season shown (`Background.season`): the scene keeps speaking of slots, and the presenter stays as it is. The light of the season comes from the catalogue.

## Consequences

- A new blossom, a new season or a new arena is data: if it breaks a legibility rule, CI says so.
- The core and the reference game do not change: the catalogue is presentation only.
- At the season change the blossoms used to change abruptly; the animated transition is the wave of wind of ADR 0018.
- The catalogue is compiled code, not a file to load: changing a blossom requires a build, but no formats, parsers or runtime checks are needed.
- The player chooses the arena in the menu, and it brings the season shown with it: the renderer receives it in `Background.season` (ADR 0022).
