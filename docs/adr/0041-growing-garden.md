# 0041. A garden that grows, and wind in the paintings

## Status

Accepted on 27 December 2026.

## Context

The season changed every ten chains, a number that nothing on screen showed, and a full field was the only event that felt like an end. The garden behind the field was a still picture, and the blossoms at rest only breathed.

We also tried a breeze that pushed some of the falling pairs by a column. Over four games of 24,000 ticks the automatic player reached every season at the same pair with and without it: it was a nuisance that changed no decision, so it is not a rule.

## Decision

- **A garden to grow.** Every blossom carried away counts as much as its link of the chain (`Rules::garden`, 60 in the game). When the garden is in flower the season changes: about every 28 pairs for the automatic player, against 24 with the ten chains.
- **Six small plants on the lower rod of the scroll** show it, flowering from the left. They are half the size of a blossom, so as not to look like a row to play. When the season changes, the wind carries their petals away.
- **A full field is not a defeat.** The gust sweeps it and the garden keeps half of its growth; the season goes on. The points of the table of the high scores are still those from one full field to the next.
- **Wind in the paintings.** In the shader the branches in the top corners sway, the water ripples and glints, and the light changes as clouds pass. Where the water is, is written for each painting (`weather.rs`).
- **Something in the air:** petals in spring, specks of light in summer, leaves in autumn, snow in winter, behind the scroll.
- **The blossoms at rest feel it.** Every twelve seconds a gust crosses the garden and the field, bending them; and they lean away from the pair that falls beside them.
- **Everything repeats every minute without a jump:** all the speeds are whole numbers of turns a minute.

## Consequences

- `Rules::default` has no garden: the reference game does not change. The Amiga has the garden since 27 December 2026: its six plants open in four steps, one plant at a time, and a full field halves the garden there too. Since 28 December 2026 it has the gusts, which bend the blossoms at the top of the columns and the plants, the water that ripples and something of the season crossing the air (ADR 0037): no light that follows the gust and no living branches, and the plants close at the season change without leaving petals. The game and today's garden take it from the settings.
- A frame costs 0.1–0.4 ms more at 2560 × 1600 on the Mac it was measured on.
- A new painting needs the place of its water, and its branches in the top corners.
- `cargo run --release --example film` saves the animations frame by frame, and `--example balance` measures the length of the seasons.
