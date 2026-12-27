# 44. The Amiga starts with the loader alone, and measures its start

## Status

Accepted on 27 December 2026, for the Amiga 1200. It amends ADR 0036 (the loader) and ADR 0039 (the pond).

## Context

From the floppy, a stock A1200 showed a grey screen for 17.6 seconds: AmigaDOS runs a program only once it has read all of it, 149 KB, and the first picture was the title screen, after two more files. The user asked for a sign, to see and if possible to hear, that something is happening; for a loader with only what Hana-fubuki needs, because it has to appear as soon as possible; and for a telemetry of the start, times and memory, in every version.

## Decision

- **A timeline.** Each phase of the start leaves a line, `HH <milliseconds> <phase> [key=value ...]`, with the bytes read, the memory in use and free, the largest free block and the lowest free Chip RAM so far. In the emulator the lines go to its console; `HiraHira LOG` sends them to the serial port of a real machine; without either, a mark is a comparison. `make -C amiga timeline` prints it. The boot block and the stub note the time before our first instruction.
- **The boot block** gives the screen the colour of washi paper, with a copper list of three instructions, about two seconds after the machine is turned on.
- **The program in two parts, divided by the build.** It is still linked once. `hirahira-assets reach` follows the relocations from `_start`, stopping at the function `hirahira_game`, and what it reaches is the first part: it prints it piece by piece, so that a call to something big from the start is seen at once. The second part joins the first through its own relocations, and uses the same loader, the same sound engine and the same state: nothing is there twice, and nothing has to be handed over but a structure.
- **`HiraHira.gme`** holds, in the order in which they are read and right after the executable on the disk, the sounds, the second part and the title screen's pictures. Each is read with one packet, from a block of the disk: in pieces of 16 KB, off the blocks, the same bytes took 5.4 seconds more. The disk is never idle: it looks for the file while the first picture is unpacked, reads the title screen while the game is unpacked, and the first season while the title screen opens behind the loader.
- **First the picture, then the sound.** The loader shows its picture whole at once, without fading in; the theme starts as soon as the first 8 KB are there.
- **From paper to paper.** The loader fades to its washi, the title screen comes from the same washi, no longer from black, and the theme does not stop.
- **An error that is seen.** If `HiraHira.gme` is missing, short or broken, or there is no memory, the loader closes and the game says so: on the console, or in a requester if it was started from the Workbench.
- `DEMO` and `PLAIN` start without the loader, as before.

## What the first part weighs

51 608 bytes on the disk, 82 675 unpacked:

| Piece | Bytes | |
| --- | ---: | --- |
| the loader's code | 30 660 | the season change uses the same; what is only for it could not be told apart without a second copy |
| its pictures | 16 751 | already packed: text and ensō, and the petals and colours of the four seasons, since the date is known only then. The fronts of the season changes, 5 KB, stay in `HiraHira.dat` |
| the start | 10 702 | libraries, the reading, the second part's loading, the errors |
| the sound engine | 7 353 | for the theme |
| the timeline | 4 232 | half of it is room for the lines |
| the texts | 3 731 | the linker keeps the whole program's together |
| long division, and the rest of the arithmetic | 3 480 | |
| the calls to the system, the interrupts, constants, unpacking | 5 766 | |

The catalogue of the seasons, 12 KB, the wave of light and the library's sort, 5 KB, came in at first and were kept out: the painting is found from the month, the interrupt reaches the wave through a pointer, and the few sprites are sorted by hand.

## Measures

From disk 1 in Copperline, the drive at its true speed. Milliseconds of the EClock, which starts about 1.2 seconds after the machine is turned on. "Before" already has the title screen on Kickstart 3.1, which did not open there (below).

| | stock, Kickstart 3.1 | stock, AROS | 68030, Kickstart 3.1 | 68030, AROS |
| --- | ---: | ---: | ---: | ---: |
| the boot block | 758 | 2 167 | 706 | 1 498 |
| our first instruction | 9 829 → 4 828 | 12 210 → 7 071 | 9 080 → 4 427 | 9 915 → 5 405 |
| **first picture** | 17 602 → 5 815 | 19 777 → 8 070 | 13 757 → 4 792 | 14 531 → 5 747 |
| **first sound** | 12 520 → 6 494 | 14 473 → 8 841 | 10 408 → 5 656 | 11 119 → 6 488 |
| title screen | 17 602 → 18 530 | 19 777 → 22 041 | 13 757 → 14 323 | 14 531 → 15 765 |
| first season read | 28 626 → 26 235 | 31 113 → 30 658 | 23 756 → 23 383 | 24 912 → 25 250 |
| lowest free Chip RAM, KB | 900 → 706 | 705 → 497 | 1 648 → 1 509 | 1 644 → 1 501 |

- **The title screen comes 0.6–2.3 seconds later**: 23 KB more to read and, on the stock machine, the petals, which take about half of the processor while the title screen is unpacked. Without the loader it would come about 2 seconds sooner. The first season is ready sooner, or as before: who presses Return at once waits less.
- **What cannot be removed.** On the stock machine with Kickstart 3.1, of the 7 seconds to the first picture 2 are Kickstart's, before the boot block, and about 4 are AmigaDOS starting and the drive reading 52 KB; ours are 1.
- The reference game still ends with `8007f19c`. In it the stock machine skips 192 fields of 10 696 in the calm (179 before), 272 at the bloom (268), 171 with the petals (159), 795 at the season change (789): the code is in other places. 26 KB less Chip RAM is free during a game, 420 KB: the loader's pictures stay in memory.
- Disk 1 has 13 KB free, 6 before: the packer tries harder (`pack.rs`), and the words of the service ema are packed too.

**A fault the timeline found.** On Kickstart 3.1 started from our disk, without `SetPatch`, the title screen had never opened: the chipset stays in ECS mode until somebody calls `SetChipRev`, which the game did only for its own screen. Now it comes before the first screen.

## Alternatives

- **Two programs.** The first would have to hand over the screen, the sound and the memory, and the second would carry the loader and the sound engine again for the season changes: 40 KB twice on a disk with 6 free.
- **Overlays of AmigaDOS.** The linker's overlay manager loads with blocking calls: the petals would stop.
- **A track loader from the boot block.** It would save part of AmigaDOS's second, and would not start from a hard disk.
- **Shorter pieces, for a more precise ensō.** Each request loses a turn of the disk. The loader guesses the bytes on their way from the speed measured.

## Not checked

On a real Amiga: the paper colour of the boot block, the times of a real drive, the serial port. The requester of the Workbench was not opened, only the message on the console.
