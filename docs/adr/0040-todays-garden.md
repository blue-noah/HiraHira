# 0040. Today's garden

## Status

Accepted on 27 December 2026.

## Context

A game of HiraHira never ends: when the field fills, a gust sweeps it and another season begins. It is calm, but nothing says when to stop, two players never play the same game, and nothing is new tomorrow. A game with an end, the same for everyone and different every day, gives a reason to come back and something to compare. The core is deterministic (ADR 0003), so it needs no server.

## Decision

- **A fifth petal on the pond, Today,** after Play (ADR 0028).
- **The same blossoms for everyone.** The seed comes from the UTC date, so the garden changes at the same instant all over the world. The rules are the default ones, four blossoms at the Steady pace, whatever the player's settings; the arena, the sound and the ambience stay the player's. Flowers, pace and arena changed while it is played are for the endless game that comes after: the garden of the day goes on.
- **It ends in a flight of petals.** After 100 pairs (`TODAY_PAIRS`), when all is still, or sooner, if the field fills, the gust of the seasons (ADR 0032) carries the whole garden away; then come the initials. The tablet counts the pairs left where the "HI" is.
- **A table of the day,** beside those of the numbers of blossoms (ADR 0027): the ten best gardens of the day on this device. It is saved with its date, in the same file and with the same version, since older games skip the keys they do not know, and begins again when the date changes. A garden can be played again: the table keeps the best.
- **Then the pond comes back,** with the table of the day in front of it.
- **The core knows only a number of pairs,** `Rules::pairs`, zero for an endless game as before; the day and its seed live in the session (`Session::today`). The reference game does not change.

## Consequences

- Scores of the same day can be compared by hand. Nothing leaves the device: a table shared by everyone would need a server that plays the recorded inputs again to check them.
- For the statistics (ADR 0034) it is a game like the others.
- The garden is still an endless game behind Play: from there the pond is reached only by starting the game again, as before.
- The Amiga does not have it yet. The MSX does (ADR 0044): it has the same core, so the same day gives the same blossoms.
