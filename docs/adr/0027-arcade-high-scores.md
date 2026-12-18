# 27. High scores, as on the old arcade cabinets

## Status

Proposed on 19 December 2026. The table itself, its file and the typing of the initials are written and tested (`crates/hirahira_game/src/high_scores.rs`). Nothing shows them yet: the choices below are waiting for the user.

## Context

The user wants high scores "as on the old arcade cabinets": a table of the best scores, each with three initials typed with the stick, and the best score always in sight.

HiraHira has no game over. When a new pair no longer fits, the core ends the season (`Event::SeasonOver`): the field is swept, the next season starts, and the score keeps adding up for as long as the game lasts. Points come from the gusts, so the score of a long game only grows. A table of scores needs a moment where a score is final.

Different rules give scores that do not compare: with two kinds of blossom, groups form far more easily than with six. The pace changes the time, not the points per group.

## Decision (proposed)

- **A row of the table is a season, not a game.** The season's score is final when the field fills: that is the arcade's "game over", without ending the game. The season's points are the score at `SeasonOver` minus the score at its start, which the game layer can compute without touching the core (ADR 0003).
- **The sweep becomes the moment of the initials.** If the season enters the table, the sweep waits for the initials. On the cabinets these are three letters, and the same goes here: ↑ and ↓ walk A–Z, the full stop and the space; → or Enter go to the next letter; ← or Esc go back. Enter on the third letter writes them. On a touch screen, swipes up and down change the letter, and a tap goes on. On the Amiga the stick does the same.
- **One table for each number of blossoms, from 2 to 6, ten rows each.** A score equal to one already there goes below it: who got there first keeps the place.
- **The best score of the current table is always in sight**, as "HI" beside the score on the ema.
- **The table is shown on the title page** (the introduction page with the menu and Play), alternating with the title as on a cabinet waiting for a coin. It is also shown after the initials are written, with the new row highlighted.
- **Where it is kept:**
  - on macOS, in `scores.toml` beside the settings, in the same subset of TOML (ADR 0013): one array of `"ABC 1234"` per number of blossoms, and a version;
  - in the browser, in `localStorage`, beside the settings;
  - on the Amiga, in `HiraHira.scores` beside the executable, when the disk is not write-protected. Otherwise the table lasts until the machine is switched off.
- A damaged file never stops anyone from playing: damaged rows are skipped, and a file of another version gives empty tables.

## Alternatives for the user

- **A game over:** the game ends when the field fills, and the whole game's score enters the table. This is closer to the cabinets, but it changes HiraHira from a calm, endless game into one that is lost.
- **The game's score when quitting** with Q or starting a new one from the menu. This needs no initials during play, but quitting becomes the way to "save" a score, and a game left running forever never enters.
- **A single table** for all the rules, with the blossoms written beside each row. This is simpler to show, but two blossoms would always win.

## Consequences

- No change to the core and to the reference games: the fingerprint stays `8007f19c`.
- The initials pause the game's flow at the sweep only when the season enters the table.
- The title page has to make room for the table: to be agreed with the introduction page.
- On the Amiga, the initials and the table need the font of the question card (ADR 0026), drawn at build time.
