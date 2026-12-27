# 39. The Amiga opens on the koi pond

## Status

Accepted on 26 December 2026, for the Amiga 1200. It gives the Amiga the title screen of ADR 0028 and, in a smaller form, the high scores of ADR 0027.

Amended on 27 December 2026 by ADR 0045: its pictures are in `HiraHira.gme`, no longer in `HiraHira.pnd`, and it opens behind the loader, from whose washi paper it appears.

## Context

The Amiga game started straight into the season, with no menu: no way to choose the pace, no scores kept, and quitting left the game. ADR 0028 had put the pond off to a decision of its own, because of the hardware and of the space on the disk. The user approved a sketch on 22 December 2026, and on 26 December chose what the petals Settings and Scores hold.

Three limits decide the rest: the game's own screen takes almost all the Chip RAM of a stock A1200; disk 1, which must play alone, had 75 KB free; the sprites are eight, 64 pixels wide.

## Decision

- **A screen of its own, before the game's** (`pond.rs`, `pond/screen.rs`): hires interlaced, 640 × 512, AGA dual playfield, 8 planes. It takes 360 KB of Chip RAM and gives all of it back before the game allocates anything.
- **In front**, 15 colours: the title, the pads, the lotus, the small petals and the four petals of the menu with their words, already drawn. The chosen petal is lit by moving its three tones to the next lighter ones in the planes, and gets two rings.
- **Behind**, the water: 15 colours on a grid of 320 × 256 doubled by the game. At full size and dithered it took 77–81 KB packed, more than the disk had; so it takes 22. The copper darkens it towards the bottom, two colours a line: as many as it writes before the line's first pixel. All sixteen at once, every eight lines, left streaks on the left of the picture.
- **Between them, three koi with their shadows**, all attached sprites: two pairs for a koi, 128 pixels wide, two for its shadow. So that these are enough for three, the koi swim in lanes, all going gently down together, and never share a line; they never pass under the title. The sketch had them steeper: with lanes they cannot be.
- **Nothing in the playfields moves**, so there is one buffer, and one copper list for both fields, reached from the system's through a `UCopList`. The list first stops the sprite channels and only some lines later points them at the chains: channel 0 is the system's pointer, and with the mouse at the top it was already drawing when the list started, and showed the koi's control words as pixels.
- **`HiraHira.pnd`**, a file of its own on disk 1, 57 KB packed, read in one go right after the sounds. At the end of `HiraHira.dat` the floppy took 15 s to reach and read it, and the pond was there 32 s after the start of the machine; now 20. While the player looks at it the disk reads the first season.
- **The menu.** The arrows or the joystick choose, Return, Space or fire confirm, Q leaves, M switches the sound. Settings opens a card with the sound and the five paces of the desktop; Scores the five best seasons, in one table and without initials: a row is a season from an empty field to a full one, as everywhere (ADR 0027). Esc closes a card.
- **Quitting a game goes back to the pond**, where the scores are seen; Quit on the pond leaves. On the desktop Q leaves altogether: here the pond is the only way to the settings.
- **`HiraHira.sav`**, 32 bytes next to the executable, with a fingerprint: read at the start, written when the pond is left or a game ends and something has changed. A damaged file is as no file. On a protected disk there is no requester, and the choices last until the game is left.
- **The demo skips the pond**, so the reference game and its measures stay the same; and if the pond does not open, for lack of memory, the game starts as before.

## Consequences

- Measured in Copperline on the stock A1200: no field skipped on the still pond, and a few while it fades; the koi's chains take at most 7 ms of a field, and only when a koi changes picture or goes down a row. About 800 KB of Chip RAM stay free.
- The game no longer starts by itself: one more key before playing.
- Disk 1 has about 8 KB left. What comes next has to go on disk 2 or make room.
- A season's points are lost if the machine is turned off in the middle of a game: they are written when it ends, because in play the game has the machine to itself (ADR 0030).
