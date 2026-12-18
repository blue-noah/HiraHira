# 4. Parametric rules

## Status

Accepted

## Context

Many rules are not decided yet (score, pace of the seasons, speed curve, frost in single player) and may depend on the difficulty level chosen by the player.

## Decision

- Every numeric rule lives in `Rules`: group size, blossom varieties (initial, maximum, every how many seasons one is added), speed, phase durations, repetition of moves, seasons, frost, score tables.
- `Rules::default()` is the relaxed game of the MVP; `Game::new` rejects inconsistent rules with a `RulesError`.
- The score of a gust is blossoms × points per blossom × multiplier, where the multiplier adds up the chain, group and variety bonuses and is at least 1.

## Consequences

- Difficulty levels and trial games are just different values of `Rules`.
- Changing the default values changes the reference game (ADR 0003).
