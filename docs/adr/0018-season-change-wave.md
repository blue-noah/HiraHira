# 18. The season change is a wave of wind

## Status

Accepted. Extends ADR 0012.

## Context

With the catalogue (ADR 0012) the renderer draws the blossom of the season shown. At the season change the blossoms in the field, the pair and the previews all changed in the same frame, while background and music fade over 2 seconds (ADR 0014, 0017). The plan `seasonal-blossoms.md` asks for a transition that shows which new blossom each slot corresponds to, without the nearly complete groups getting confused.

## Decision

- **The core does not change.** A slot stays the same slot; the wave is presentation only.
- **The wave starts with the fade.** It begins in the tick of the `SeasonChanged` event, the same one in which the background fade and the music fade start. A wind crosses the field from left to right in 40 ticks; then it reaches, at the same speed, the two seats of the tablet, at about 7.8 and 9.1 cells from the left edge of the field.
- **Every blossom changes when the wind touches it** (`motion::morph`):
  - in 14 ticks it closes into a bud: the petal opening goes down from 1 to 0 and the scale from 1 to 0.7;
  - closed, it changes shape;
  - in 24 ticks it reopens as the blossom of the same slot in the new season, with a small bounce.

  The bud stays 70% the size of the blossom, and the slot has the same colour family in all seasons (ADR 0012): the colour reads throughout the wave.
- **A blossom never goes back.** The wind touches a blossom only once:
  - a landed blossom, when the wind reaches its column;
  - the pair, the first time the wind reaches it, even if it then moves faster than the wind;
  - when the pair lands, its cells remember that moment, and the falling blossoms carry it with them.
- **The scene says which blossom to draw.** Opening and scale are already there: the presenter multiplies `Bloom::open` and the scale of each sprite. Only which season to draw is missing, and `Background` already has the previous season. For this:
  - `Sprite::previous` tells the renderer to draw the blossom, the silhouette or the petal of `Background::previous` instead of `Background::season`;
  - the previews are not sprites, so the scene carries a `Morph` for each of the two seats: previous season or not, opening and scale (`Scene::preview_morph`).

  The alternatives discarded:
  - a season inside `Image::Blossom` touched all the images and every `match`;
  - computing the wave in the renderer from `Background::mix` moved logic and curves out of `hirahira_game`.
- **A puff of petals.** When the wind touches a blossom, about one in three lets go of a petal of the ending season, smaller and slower than those of the gust (`Particles::shed`).
- **What is flying stays in the ending season.** The blossoms and petals still in flight at the season change stay in the old season (`Particles::retire`); before, they changed shape in flight.
- **In pause the wave stops.** It counts the game ticks, which do not advance in pause (`Session::set_paused`).
- **Responsibilities.** The curves are in `motion.rs`; the memory of the wave is in the `presenter::wave` module. The renderer only chooses the season to draw.

## Consequences

- Whoever builds a `Scene` by hand (examples, tests, the menu) adds `preview_morph: [Morph::DONE; 2]`.
- The wave ends in 99 ticks, before the 120 of the fade: `Background::previous` is still the ending season.
- The seats of the tablet are two constants of the presenter: if the layout changes a lot, they must be updated. Only the timing of the wave changes.
- The `season` example plays the automatic game with one season per chain and saves eight frames for every change, to approve the wave without playing.
