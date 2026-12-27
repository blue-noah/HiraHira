# 0044. Today's garden on the MSX: the player confirms the date

## Status

Accepted on 27 December 2026.

## Context

Today's garden (ADR 0040) is the same for everyone because its seed is the date in UTC. An MSX2 has a clock chip, the RP5C01, kept by a battery that is now some forty years old: often it is flat, and the clock says a day of the eighties. Or it runs, but nobody has set it for years. The MSX knows no time zone either, and cannot ask anyone. Whoever plays the garden of a wrong day believing that it is today's compares scores that cannot be compared.

## Decision

- **The date always shows before the game.** "Today" opens a page with the day, the month and the year, "The date in UTC" above them, and "Play". The player sees which day's garden it is, and only then plays.
- **The clock proposes, the player confirms.** If what the clock says can be true, from 2026 to 2099, the marker starts on "Play" and a key is enough. If not, the heading is "Set the date" and the marker starts on the day.
- **The date can be changed there,** with left and right. It is remembered until the MSX is switched off. The game never writes the clock: it is the player's, and other programs read it.
- **The table says its day,** with the date under its heading, and begins again when the day changes.
- **The same rules and the same end as on the desktop:** `Rules::today`, `today_seed`, a hundred pairs or a full field, then the gust and the table. The ema has the pairs left in the place of the title.

## Consequences

- A clock wrong by a few days or by the time zone is not discovered by the MSX, but the date is under the player's eyes. Trusting the clock in silence, or refusing to play without it, was worse.
- In the browser the emulator sets the clock from the visitor's own, in local time: near midnight the day may differ from the UTC one by one.
- The player can choose another day on purpose, to play a garden again: on the desktop that is not possible.
- The table lasts until the MSX is switched off, like the others.
- `make -C msx game-check` plays the garden of 27 December 2026 through the menu, with a clock that nobody has set and with one that is right: its points and its pairs are those of the core on the Mac.
