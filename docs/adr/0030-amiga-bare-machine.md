# 30. The bare machine on the Amiga

## Status

Proposed on 19 December 2026 for the Amiga 1200 (`amiga/hirahira-amiga`), on the branch `feat/amiga-bare`. Revises ADR 0024, "The operating system" and the rejected alternative "Programming the chipset directly".

## Context

ADR 0024 chose system calls only: Intuition opens the screen, `WaitTOF` waits for the vertical blank, `QBlit` runs the blit queue, the keys come from IDCMP and the time from `ReadEClock`. On the stock A1200, a 68EC020 at 14 MHz with only Chip RAM, five rounds of optimisation brought the calm of the reference game from 72 ms of work per field to about 10, but the round that draws still goes over a field in about one case in fifteen, and the calm skips several hundred fields per game (plan, section 10). In the last profile the ROM took 13 % of the processor: more than half inside `WaitTOF`, before the task sleeps and after it wakes, most of the rest in `ReadEClock`, about 55 µs a call and ten calls a field.

An experiment on the local branch `exp/amiga-bare-asm` stopped the system while the game played and measured on the stock A1200 with Kickstart 3.1 754 → 357 skipped fields in the calm at turbo speed and 773 → 598 from the floppy at its true speed. It also found that taking the machine while trackdisk.device was reading the next season hung the read for good.

The game must stay a clean AmigaOS program: it starts from the Workbench and from the CLI, it boots from its own disk, Q asks before quitting (ADR 0026), Esc quits, and on every exit, error included, the machine goes back to the system as it was.

## Decision

- **The bare machine is the default.** While the game plays, and only then, the system's tasks stand still and the game drives the vertical blank, the copper and the blitter by itself. `HiraHira SYSTEM` keeps the system all the time, as before; the game reads no tooltypes, so from the Workbench the bare machine is what you get, and `SYSTEM` is for the CLI and for the Startup-Sequence.
- **When.** The game takes the machine once the screen is open and the first season painted, and only in the calm moments: with the colours still, with no key held down and with no read from disk in flight. It gives it back for every season change, which reads, fades and paints with the system, and at the end on every path: Esc, Y on the question, the end of the reference game, an error, and a panic, whose handler gives the machine back before the task goes to sleep.
- **How it is taken** (`bare.rs`, `call.s`). Inside `Forbid`, with the blit queue empty and the keys read: the vector of level 3 becomes the game's, which counts the vertical blanks, points `COP2LC` at the system list of the field that begins and runs the blit queue at the end of each blit. The levels 2 and 6 stay the system's, so the CIA timers and the expansion boards are served as usual; the other interrupts (the software interrupts, the disk, the audio, the serial port) wait, their requests kept, until the system has the machine again. The time comes from the beam, 64 µs a line, and goes on from the EClock without a jump at every handover.
- **`COP1LC` is never written.** It is the system's `copinit`, which sets the sprites, waits for line 12 and jumps to `COP2LC`, and the system never writes it again after booting. The experiment wrote the list of the field into `COP1LC`, as a demo would: after leaving, the system's lists were never reached again, and the CLI that the game came from showed scrambled lines and the pair's sprites, with both ROMs. Now the game writes `COP2LC`, as the system's vertical-blank server does for an interlaced view.
- **The keys.** The keyboard's serial port interrupt of CIA-A is taken through ciaa.resource: the game removes keyboard.device's handler with `RemICRVector` and puts its own, which reads the code, holds the handshake for two lines and puts the code in a ring that `Display::next_key` reads before IDCMP; when the machine goes back, keyboard.device's handler goes back. The machine is taken only with no key held down, as the game has seen them, so that the system never misses the release of a key it saw pressed: input.device would repeat it for good. The repeats IDCMP sends for a held key are left out. A key pressed while the game holds the machine and released after reaches the system only as a release, which does nothing. The joystick is read from the registers, without lowlevel.library.
- **The disk: the system keeps the machine while a read is in flight.** The game reads the next season of disk 1 and the extras of disk 2 with asynchronous dos.library packets while it plays (ADR 0024, plan "From disk" and "Two disks"). While any of them is in flight the game does not take the machine, and takes it as soon as both are over. The packets keep their rule: the game never waits for them and never asks for a disk.

### The options for the disk, measured

| Option | What it does | Stock A1200, real floppy speed, with disk 2 |
| --- | --- | --- |
| A, chosen | the system keeps the machine while a read is in flight | the reference game ends, with both ROMs; the bare machine plays 18 % of the calm with the Kickstart and 10 % with AROS, and the calm skips about as many fields as in main (Consequences) |
| B | everything read at the season change, with the screen dark | the reads that follow a painting, timed under A, last 12.7 s on average with the Kickstart and 14.9 s with AROS, up to 18.2 s; 10.4 and 11.0 s without disk 2: a dark screen that long at every season |
| C | the machine taken anyway, and handed back at quiet moments while a read is in flight: the rest of any field with more than 6 ms to spare, and a field at least every 25 loops | Kickstart: 714 skipped fields in the calm against 698 with A in the same build and 643 in main, and the reads after a painting slower, 15.4 s on average and 27.4 at most against 12.9 and 16.9. AROS: after the ninth painting the screen went dark for the season change and the game never came back: the season was never read |

C gains nothing where it matters, the floppy at its true speed, and with AROS it hangs: it was measured with a temporary `HANDBACK` argument and removed. B stops the game for longer than the fade it would hide. A is the only one that never waits and never stops: with the floppy at its true speed the reads of a season, with disk 2, take a good part of a season of the reference game, and there the bare machine plays little; from a hard disk, or from the floppies once the season has arrived, it plays all the calm.

## Consequences

- **The stock A1200 in the calm**, the reference game, skipped fields, main → bare (plan, section 10, "The bare machine", for every figure):

  | | Kickstart, disk 1 | Kickstart, disks 1 and 2 | AROS, disk 1 | AROS, disks 1 and 2 |
  | --- | --- | --- | --- | --- |
  | from a folder mounted as a disk, as from a hard disk | 433 → 257 | 621 → 378 | 720 → 256 | 841 → 386 |
  | from the floppies, turbo speed | 472 → 345 | 639 → 471 | 1 108 → 836 | 1 422 → 1 219 |
  | from the floppies, a real drive's speed | 514 → 531 | 643 → 679 | 1 039 → 999 | 1 242 → 1 252 |

  From a hard disk the round that draws goes over 19 ms in 3.9–6.8 % of cases instead of 5.4–13.7 %, and with AROS its 90th percentile drops from 19–20 to 18 ms. At a real drive's speed the reads of a season cover most of a season of the reference game, which lasts about a minute, and the bare machine has only 10–32 % of the calm: the figures stay those of main, within the noise between runs. The longer a season lasts, the larger the bare machine's share.
- On the 68030 the calm already skipped no fields and nothing changes. The reference game gives `8007f19c` on the four machines, with and without disk 2.
- With AROS a few more pairs arrive late in the season change, which is played with the system as before: 7–16 → 15–24 out of about 1 530 fields from the floppies. The cause is not yet known.
- While the game plays in the calm, nothing else runs: no other task, no Workbench clock, no network. The levels 2 and 6 keep the CIA timers and the boards served, and every season change gives the system the machine for a few seconds; what the system counts with the vertical blank stands still meanwhile.
- The game no longer runs on a graphics card even in theory while bare: it drives the native chipset. With `SYSTEM` nothing changes from ADR 0024.
- The exit is written by hand, as ADR 0024 feared: the vector, `INTENA`, the keyboard's handler, `Forbid`. It is tested on every exit the game has, with both ROMs (plan, section 10).
- The 68020 copies of the experiment, the rows of a sprite piece into its chain and the chain into Chip RAM, are not kept: on main's paths, where the pair reads its frames where they are, they change nothing measurable (from the floppies at turbo speed without disk 2, 349 skipped fields with them and 330 without with the Kickstart, 854 and 848 with AROS).
- The executable grows by 6.5 KB, to 235 000 bytes, and disk 1 keeps 11 264 bytes free; on the stock A1200 the free Chip RAM goes down by about 6 KB.
