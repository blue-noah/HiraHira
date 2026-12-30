# 27. High scores, as on the old arcade cabinets

## Status

Accepted on 19 December 2026, on macOS and in the browser. The user asked for the best choice; the decision below is the one proposed on the same day, with the table shown from a fourth petal of the title pond (ADR 0028) instead of alternating with the title. The Amiga 1200 is a later step: see the last section.

## Context

The user wants high scores "as on the old arcade cabinets": a table of the best scores, each with three initials typed with the stick, and the best score always in sight.

HiraHira has no game over. When a new pair no longer fits, the core ends the season (`Event::SeasonOver`): the field is swept, the next season starts, and the game's score keeps adding up for as long as the game lasts. A table of scores needs a moment where a score is final.

Seasons also turn without a sweep: after ten clears (`chains_per_season`) the garden moves on and the field stays as it is. A player who never fills the field only sees those.

Different rules give scores that do not compare: with two kinds of blossom, groups form far more easily than with six. The pace changes the time, not the points per group.

## Decision

- **A row of the table is a season, from an empty field to a full one.** The season's points are final when the field fills: that is the arcade's "game over", without ending the game. They are the score at `SeasonOver` minus the score when the season began, at the start of the game or after the last sweep. The seasons that turn after ten clears, without a sweep, add up into the same row: counting from them would keep the best players out of the table. The session (`hirahira_game::Session`) keeps the start and says which season has just ended; nothing changes in the core, and the reference game still gives `8007f19c`.
- **The score on the tablet is the season's.** The ema shows the points since the last sweep, the ones that will enter the table; they go back to zero when the swept field starts again.
- **One table for each number of blossoms, from 2 to 6, ten rows each.** A score equal to one already there goes below it: who got there first keeps the place. A season without points never enters.
- **The sweep waits for the initials.** If the season enters its table, the session stops at the tick of `SeasonOver`, the game pauses and its gust waits; a scroll of the menu's kind unrolls in front of the greyed field with the table, the season's row already in its place:
  - **Keys:** ↑ and ↓ walk A–Z, the full stop and the space; → or Enter go to the next letter; ← or Esc go back. Enter on the third letter writes them. W and S, A and D work as the arrows, as in the menu.
  - **Touch:** swipes up and down change the letter, one for every cell the finger travels; sideways they move along; a tap, or a click, goes on.
  - **Look:** the row has the marker of the menu's chosen row, the little flower in the colour of the cord, and a faint wash; a short brush stroke lies under each letter, in full ink under the one being chosen, and slides with it. Nothing flashes: the marker and the wash come in softly.
  - **Afterwards** the table stays, with the new row lit and "Enter to play on" at the bottom; Enter, Esc, a tap or a click roll it up, the game resumes and the sweep goes on with its gust.
  - **Q** asks its question in front of the scroll, without its cord, as in front of the menu. No goes back to the initials as they were. Yes quits, but first writes the season's row with the initials as they stand: its points are final and are not lost. M switches the sound, as everywhere; P and the long touch that opens the menu do nothing.
- **"HI" is always in sight below the score on the tablet**, in EB Garamond, small and faint: the best of the table for the blossoms in play. When the season in progress goes beyond it, the HI follows the season, as on the cabinets.
- **The tables are a fourth petal of the title pond, "Scores".** The petals are Play, Settings, Scores and Quit, a loose diamond on a wide window and a zigzag column on a phone. Choosing Scores dims the pond, as Settings does, and unrolls the same scroll on the table of the blossoms in play, with ‹ › beside the number of blossoms: ← and → turn to the other tables, as do a tap on ‹ or ›, or a swipe sideways. Esc or Enter, or a tap elsewhere, roll it up and the pond listens again. The table does not alternate with the title.
- **Sounds** (ADR 0029), all synthesised and lighter than the game's effects: a season entering the table rustles the paper and climbs the season's chord to its octave on the koto, four soft notes; every change of letter is a soft pluck, higher for later letters; moving along the letters and turning the tables are the pond's drops; writing the initials is the koto of a confirmation; the paper rustles as the scroll rolls up. While the initials are typed the music plays at its normal volume: they are part of the game, not a pause.
- **Where they are kept:**
  - on macOS, in `~/Library/Application Support/HiraHira/scores.toml`, beside `settings.toml`, in the same subset of TOML (ADR 0013): a version, and one array of `"ABC 1234"` per number of blossoms;
  - in the browser, in `localStorage` under `hirahira-scores`, beside the settings;
  - they are saved as soon as the initials are written. Two tabs, or two windows, share them (since 31 December 2026): before looking for a place and before saving, the game reads them again and adds to them only what is new on its side.
- **A damaged file never stops anyone from playing:** damaged rows are skipped and the good ones are put back in order; a file of another version, or one that is not even text, gives empty tables. A file that cannot be written is reported, and the game goes on.

## Alternatives considered

- **A game over:** the game ends when the field fills, and the whole game's score enters the table. This is closer to the cabinets, but it changes HiraHira from a calm, endless game into one that is lost.
- **The game's score when quitting** with Q or starting a new one from the menu. This needs no initials during play, but quitting becomes the way to "save" a score, and a game left running forever never enters.
- **A single table** for all the rules, with the blossoms written beside each row. This is simpler to show, but two blossoms would always win.
- **A row from season to season,** counting from every `SeasonChanged`. The seasons that turn after ten clears would cut the best runs into pieces, and only the season that ends with a full field would ever enter.
- **The table alternating with the title,** as on a cabinet waiting for a coin. It would cover the pond, the welcome of ADR 0028, every few seconds; a petal shows the tables when the player asks, and the pond keeps its calm.

## Consequences

- No change to the core and to the reference games: the fingerprint stays `8007f19c`. The session stops at the tick that ends a season, so the time left in that frame waits for the next one.
- The initials pause the game's flow at the sweep only when the season enters the table.
- `hirahira_game` has the tables and their file (`high_scores`), the scroll (`scores`, with `ScoresView` and its events) and the port `ScoresStore`; `hirahira_render` draws the scroll (`scores`) and the HI on the tablet; the scrolls in front of the game are now three, the menu, the scores and the question (`Scrolls`).
- The `scores` example of `hirahira_render` saves the pond with the fourth petal, the tables, the HI, the initials and the written row, wide and on a phone: `cargo run --release -p hirahira_render --example scores -- <folder>`.
- **The Amiga 1200 is a later step.** It has no title pond yet (ADR 0028), so the tables have nowhere to live. When it does, the initials and the table need the font of the question card (ADR 0026), drawn at build time, and the tables can go in `HiraHira.scores` beside the executable when the disk is not write-protected; otherwise they last until the machine is switched off.
