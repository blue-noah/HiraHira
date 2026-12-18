# 3. Deterministic core, without std and without allocations

## Status

Accepted

## Context

Multiplayer will transmit only the inputs, recorded games must become tests, and the rules are to be rewritten on the Amiga 1200 and MSX and checked against the original.

## Decision

- `hirahira_core` is `no_std`, does not allocate and does not use floating-point numbers: only integers and fixed-capacity structures.
- The game advances in fixed ticks (60 per second) with `Game::step(Buttons) -> &Events`. The only input is the buttons held down during the tick (`Buttons`, one byte); repeated moves and presses are computed in the core.
- Randomness comes from a seeded 32-bit xorshift, written by us.
- The outcome comes out as events (`PairLocked`, `Cleared`, `SeasonChanged`…) and as readable state (field, phase, progress of the step for animating).

## Consequences

- The same rules, seed and buttons give the same game on every machine: a test replays 20 000 ticks and compares the result with the reference one.
- A port is checked by replaying the same button sequences.
- If the reference game changes, a rule has changed: the PR must explain it.
