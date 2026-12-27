# 0047. The MSX's scores and settings stay in the cartridge's own flash

## Status

Accepted on 27 December 2026.

## Context

On the MSX the best scores and the settings lasted until the machine was switched off. The game is an ASCII16 MegaROM, which cannot be written. The ROM was full too, and could go to 1 MB: an ASCII16 holds 4 MB.

A cartridge can keep data in two ways:

- **a battery-backed SRAM,** as in Hydlide 2. The bank number that selects it depends on the cartridge: openMSX wants 10h always, which hides a bank of any ROM over 256 KB; blueMSX+ wants a number past the ROM's last bank. We found no cartridge with 1 MB and SRAM;
- **the flash that holds the game,** on an [ASCII16-X](http://www.grauw.nl/projects/ascii-x/ascii16-x/): the ASCII16's registers, up to 64 MB, and commands to erase a sector and to write a byte. openMSX and blueMSX+, which is our player in the browser, emulate it, and choose it by a signature in the ROM.

## Decision

- **One ROM of 1 MB for both mappers,** with the signature `ASCII16X`. On an ASCII16 it plays as before.
- **The game finds out by itself, without a command to the flash.** On the ASCII16-X the bank register of page 2 answers at B000h too. The game writes a bank number there and looks whether the bank has changed; on an ASCII16 that write does nothing, and if there is RAM it gets its byte back. If the register does not answer, the game never writes anything.
- **It writes only in its own image:** the last 128 KB of the ROM, two sectors of 64 KB, which the ROM leaves blank. No other game's data can be there.
- **A record of 256 bytes at each save,** after the last one, with a signature, two sums and a number that grows, read back after writing. When a sector is full the other is erased and goes on, so the newest record is never at risk. The newest good record is the one recalled. After four records that do not read back, the game stops saving.
- **Only out of the game:** in the menu, in the pause and after today's garden, and only if something has changed. The flash stops everything while it works.
- **The scores say it:** "Saved" or "Until power-off" under the table.
- **The player in the browser keeps the newest record** in the page's `localStorage` and puts it in the ROM at the next visit, because the emulator forgets its files with the page. Only the record: a new version of the ROM finds it.

## Consequences

- Cartridges and emulators that stop at 512 KB can no longer run the game.
- On a MegaFlashROM or a Carnivore2, used as an ASCII16, nothing is kept.
- openMSX keeps the whole flash in a file, the game included: whoever replaces the ROM with a new version under the same name starts the old one until that file is deleted. The site says so.
- A sector is erased once in 128 saves, and stands some 100,000 of them.
- What the player does after the last visit to the menu or the pause is lost if the MSX is switched off during a game, as on any machine of the time.
- `make -C msx keep-check` proves it in openMSX, and `web/smoke/msx-player.mjs` in the browser. Nobody has tried a real cartridge.
