# 13. Settings and saving

## Status

Accepted.

## Context

The player must be able to choose the difficulty, and their choices must persist from one game to the next, on macOS and in the browser (plan `seasonal-blossoms.md`). The game rules are parametric (ADR 0004) and the core must not know where they come from.

## Decision

- The difficulty has two independent settings:
  - **blossoms in play**, from 2 to 6: `Varieties { initial: N, max: N, add_one_every_seasons: 0 }`, so the number stays the same for the whole game;
  - **speed**, `Pace`, 5 levels from breeze to storm. Every level is a preset of `Speed` and the third is the previous speed.

  The 25 combinations produce valid rules, and a test checks it.
- The settings also remember the sound, the ambient sounds (ADR 0014) and the arena (ADR 0022).
- `Settings` lives in `hirahira_game` and produces the `Rules`. The `SettingsStore` port (`load`, `save`) has one adapter per platform in the app:
  - on macOS a file in `~/Library/Application Support/HiraHira/settings.toml`;
  - in the browser the page's `localStorage`.
- The format is TOML. Without dependencies (ADR 0006) we write and read only the subset we need: a comment, `version = 1`, simple keys with numbers, `true`/`false` and, for the arena, its key in quotes (`arena = "japanese-garden"`). An unknown key or an out-of-range value leaves the default value, another version is ignored: a damaged file never prevents playing.
- In the browser `web-sys` becomes a direct dependency, with only the `Storage` and `Window` features. It was already among the dependencies of wgpu and winit.
- Settings are changed in the menu (plan `seasonal-blossoms.md`, section 6), which appears at startup and opens with Esc during the game, pausing it:
  - the rows are Blossoms, Pace, Ambience, Sound and Play, plus Garden between Pace and Ambience when there is more than one arena (ADR 0022), each with its name and value written in English and a picture below (ADR 0021); up and down choose the row, left and right change the value, Enter or Space on Play starts the game and on ambience or sound turns them on or off, Esc returns to the game;
  - with the mouse, hovering chooses the row and a click does what a tap does; on a touch screen you tap the ‹ › signs, the value or the picture of the choice, and a long press opens the menu during the game (ADR 0020);
  - every choice is saved immediately with `SettingsStore`;
  - on leaving, if the choices have changed the rules or the arena a new game starts, otherwise the game resumes.
- Two shortcuts remain: M turns the sound on and off, in the menu too, where it also changes the Sound row; P pauses. The earlier provisional keys (2 to 6, V, N) are gone.
- The menu state (chosen row, values, transitions) is the `menu` module of `hirahira_game`: it is pure, covered by tests, and says what to draw (`MenuView`). The app connects it to the keyboard, the mouse, touches and saving; the renderer hangs it as a second scroll in front of the game (ADR 0016).

## Consequences

- For now the score does not depend on the difficulty. Before comparing scores between players a multiplier will be needed.
- With the default settings there are 4 blossoms in play for the whole game. Before, there were 4 and they became 5 from the second season. `Rules::default()` does not change, so the core's reference game stays identical.
