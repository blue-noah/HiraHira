# 26. Q asks before quitting

## Status

Accepted on 18 December 2026, on macOS, in the browser and on the Amiga 1200. Q no longer rotates: since the same day the pair turns clockwise with ↑ and X and anticlockwise with Z.

## Context

There was no key to leave the game. On macOS the window had to be closed; in the browser the tab; on the Amiga Esc quit at once, without asking. A key that quits by mistake loses a game in progress, so the user wants the same key on every version, Q, with a question first.

Q used to rotate anticlockwise, beside Z: now it only asks.

## Decision

- **Q asks "Quit HiraHira?"** The game pauses, and a question appears with a clear yes and no:
  - Y, Q pressed a second time or Enter confirm: Q twice is the quick way out, and it cannot happen by accident because the question is between the two presses;
  - N or Esc cancel, and everything goes back to where it was: the game resumes, or stays paused if P had paused it before.
- **Q in the menu asks the same question.** The game opens on the menu, so a key that did nothing there would leave the player without a way out at the start. Over the menu the question hangs in front of it; no goes back to the menu, which is still open.
- **On macOS and in the browser the question is a small scroll of the menu's kind** (ADR 0016, 0020, 0021): silk, rod and roller, the washi paper, the question in EB Garamond and two rows, "Yes" and "No", with the little flower and the wash of the chosen row. It unrolls from under its rod like the menu, and on its own it hangs from its cord; in front of the menu it rests on the menu's paper without the cord, which would cross the title. The marker starts on "Yes", so Enter alone confirms; the arrows, or W and S, move it, and Enter answers with the chosen row, as in the menu. The mouse chooses the row it passes over and a click, or a tap, answers with that row. The other keys do nothing, except M, which switches the sound as everywhere.
- **What quitting does depends on the platform** (`crates/hirahira/src/quit.rs`):
  - macOS: the event loop ends, the same way as when the window is closed. The settings are already saved at every change (ADR 0013);
  - browser: a page cannot close itself, so it goes to the landing page, `/`. The game is `/play`.
- **On the Amiga the question is a washi card below the ema** (ADR 0024), in the fixed colours 0–2 of ink and paper, with a rim of ink at 2/3 two pixels thick so that it does not flicker when interlaced. It sits to the right of the kakejiku, where the pair's sprites never pass, and below the debug panel. "Quit HiraHira?" and the answers, "Y Yes" and "N No" with the keys in faded ink, are in the 18-pixel EB Garamond of the assets. Since 20 December 2026 that font is the variable EB Garamond at Medium weight, filled with its true coverage up to the rim of the letters, softened vertically by 1, 6, 1 eighths against the flicker of the interlaced screen and put on the two inks by coverage, full ink from 3/4 and ink at 2/3 from 1/4: before, the Regular lost its hairlines and every pixel under 45% of coverage, and the card read thin and pale. The small font of the assets grows from 12 to 14 pixels, in SemiBold: no hires text is smaller than 14 pixels (`crates/hirahira_assets/src/amiga/font.rs`). The card is written at compile time from the font and packed at two bits per pixel, 2.9 KB: the 70 KB of the font do not go into the executable, and the disk keeps its free space. When the question is asked the game unpacks it and writes it into the planes of both buffers with the CPU, as it does with the debug panel; when the answer is no, the painting below, kept in chunky like the one under the panel, goes back in its place. While the question is open the core does not tick and nothing else changes; while the game plays the question costs only the check of a flag. Y, Q again, Return or Enter quit through the same exit as Esc, which gives the screen back to the system; N or Esc resume. There is no mouse on the Amiga version.
- **P on the Amiga pauses with a card of its own**, since 27 December 2026: the same washi card with "Paused" in 32 pixels, to be read at a glance, and under it "Press P to resume", with the name of the key taken from `hirahira_controls`. It stays as long as the pause does. The core stops, the music goes on, distant. Q asks its question during a pause too, and no goes back to the pause. The second card takes another 2.9 KB, unpacked.
- **Esc on the Amiga opens a menu**, since 27 December 2026, and no longer quits at once: a key that ends a game without asking was the last difference from the other versions. The menu is the same card with three rows, Resume, the sound on or off, and Quit, which asks its question. The row chosen is a bar that the game draws as it copies the card. Esc closes it. The pace is not there, as it cannot change during a game: it stays in the settings of the title pond (ADR 0039).

## Consequences

- One key to leave on every version, always with a question.
- Z is the only anticlockwise key on the keyboard; the two-finger tap and the CD32 pad's blue button remain.
- The renderer takes the scrolls to hang in front of the game as a pair, the menu and the question (`Scrolls`); the tablet fades as much as the more unrolled of the two.
- In the browser the landing page reloads: the settings stay in `localStorage`.
- The Amiga executable grows by the 2.9 KB of the card and the code that shows it.
