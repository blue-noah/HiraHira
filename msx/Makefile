# HiraHira on the MSX2++ with the V9968 (plan docs/plans/msx-port.md, ADR 0038): the game in Rust,
# a ROM that checks the core, and the proof of concept in C.
#
#   make game       builds build/hirahira-game.rom, the game in Rust (hirahira-msx)
#   make play       and starts it in openMSX
#   make game-check plays the reference game through its controls: score and screen must be right;
#                   and goes through the menu, the question and the scores with the keyboard
#   make keys-check  presses every key of the keymap, and every contact of the joystick, and reads what
#                   each one does
#   make keep-check  turns the MSX on again and again, with the flash of an ASCII16-X, whole and spoilt, and
#                   on an ASCII16: the scores and the settings must be there, or the game play without
#   make game-check-88  the same with the V9968 on a cartridge, at port 88h, beside a V9958
#   make sound-check records the music of the four seasons with the OPLL and without it, and compares
#                   its pitches and its tempo with the desktop's (tools/sound.py, with numpy)
#   make timeline   prints when each phase of the start and of a game comes, and the frames skipped
#   make core       builds build/hirahira-core.rom, in Rust (hirahira-msx): it looks for the V9968 and
#                   plays the core's reference game
#   make core-check starts it in openMSX: the fingerprint must be the Mac's, and on a V9958 the ROM
#                   must refuse to run. The time the ticks take is in build/core.txt
#
#   make poc        builds build/hirahira-poc.rom, a 128 KB ASCII16 MegaROM on SCREEN 8 with the
#                   V9968's extended palette: the code in bank 0 in C with SDCC, the data from
#                   bank 1, made by `hirahira-assets msx` from the paintings and the Amiga's
#                   full-colour blossom cells: here only spring's
#   make run        starts it in openMSX
#   make check      starts it with tools/poc.tcl on the V9968: screenshots in build/shots, the tune
#                   in build/poc-tune.wav, the time each piece of work takes in build/poc-timing.txt,
#                   and the screen without sprites (the 256 × 212 inside the border) compared with
#                   the converter's build/assets/expected.png, pixel by pixel, within 4%: openMSX's
#                   DAC is a few levels brighter than the converter's linear 5-to-8-bit mapping.
#                   Then it starts it on a V9958, where it must refuse to run with a message. Exits
#                   with 0 only if all of it holds. It needs ImageMagick's magick
#   make clean      removes build/
#
# It needs SDCC 4.6 (`brew install sdcc`) and an openMSX that emulates the V9968: upstream openMSX
# does not; tools/openmsx-v9968.sh builds buppu3's fork and makes the C-BIOS_MSX2+_V9968 machines.
# Then OPENMSX is the fork's binary and OPENMSX_HOME the folder the script prints. No system ROM
# of a real MSX is used or needed, and none goes into the repository: C-BIOS is free.
#
# `make core` also needs the Rust compiler for the Z80, which tools/rust-z80.sh downloads.

BUILD := build
ART ?= ../assets/art/backgrounds
CELLS ?= ../assets/build/amiga/cells
SEASONS := spring summer autumn winter
OPENMSX ?= openmsx
MACHINE ?= C-BIOS_MSX2+_V9968
# A machine without the V9968, on which the proof must refuse to run.
MACHINE_V9958 ?= C-BIOS_MSX2+

# A machine with the V9968 on a cartridge: the fork has the cartridge as an extension.
MACHINE_88 ?= $(MACHINE_V9958) -ext HRA_V9968

# The checks have no sound: with the Mac's screen locked openMSX waits for CoreAudio for ever.
SILENT := SDL_AUDIODRIVER=dummy

SDCC := sdcc
SDAS := sdasz80
CFLAGS := -mz80 --std-c11 --opt-code-speed -I$(BUILD)/assets
# Bank 0 sits in page 1 for the whole run: the header at 0x4000, the code after it; the variables
# in page 3, below the BIOS's.
LDFLAGS := -mz80 --no-std-crt0 --code-loc 0x4010 --data-loc 0xC000

ROM := $(BUILD)/hirahira-poc.rom
ASSETS := $(addprefix $(BUILD)/assets/,assets.h assets.rs data.bin expected.png quality.txt)

PYTHON ?= python3
.PHONY: game game-check keys-check keep-check game-check-88 sound-check timeline play core core-check poc run check clean

# The Rust compiler for the Z80, with its archiver, converter and runtime (tools/rust-z80.sh).
RUST_Z80 ?= $(HOME)/.cache/hirahira/rust-z80
CORE := $(BUILD)/hirahira-core
FINGERPRINT := 8007f19c

# The stack goes down from STACK_TOP (start.s) towards the end of the variables, and nothing stops it: STACK is
# the least to leave it. `make timeline` says what it has never touched.
STACK_TOP := 0xF380
STACK := 4096

# Cargo knows what changed: it always runs. Only the crate's object, with the core inside after LTO,
# is linked: Rust's compiler_builtins stay out, and z80_rt.lib has the arithmetic in assembler.
# Less inlining than usual saves half a KB of the game and no time is lost.
# The code is linked from 0x4018 on, after the header and the signature, in one piece. What goes over the
# 32 KB of pages 1 and 2 is in the RAM of page 3, up to the variables, 4 KB at most: start.s copies it
# there from a bank of its own, the first of $(1)-last.bin.
# The far modules, which seldom run, are linked for page 2 in the bank after it: tools/place.py
# puts them in _DATA, whose address has the bank above the 16 bits, and what they call at the start of
# the code, after the runtime's arithmetic (RUNTIME): it must be in page 1.
# $(1) is the ROM's name, $(2) Cargo's features, $(3) the assembler files, start first, $(4) where the
# variables start, $(5) the far modules.
RUNTIME := divmodsi3 divmodsi4 udivmodsi4 mulsi3 mulhi3 udivhi3 udivqi3 umulhi3 memcpy memmove memset
define RUST_ROM
	@test -x "$(RUST_Z80)/bin/rustc" || { echo "no Rust for the Z80 in $(RUST_Z80): tools/rust-z80.sh"; exit 1; }
	@mkdir -p $(BUILD)/$(1)
	RUSTC="$(RUST_Z80)/bin/rustc" CARGO_TARGET_DIR="$(CURDIR)/$(BUILD)/rust-$(1)" \
		HIRAHIRA_MSX_ASSETS="$(CURDIR)/$(BUILD)/assets" RUSTFLAGS="-C llvm-args=-inline-threshold=25" \
		cargo build -q --release --locked --target z80-unknown-none-elf --manifest-path hirahira-msx/Cargo.toml $(2)
	rm -f $(BUILD)/$(1)/*
	cd $(BUILD)/$(1) && "$(RUST_Z80)/bin/llvm-ar" x \
		"$(CURDIR)/$(BUILD)/rust-$(1)/z80-unknown-none-elf/release/libhirahira_msx.a"
	$(PYTHON) tools/place.py $(BUILD)/$(1)/hirahira_msx-*.o $(BUILD)/$(1)/placed.o $(5)
	"$(RUST_Z80)/bin/elf2rel" $(BUILD)/$(1)/placed.o $(BUILD)/$(1)/rust.rel
	cd $(BUILD)/$(1) && "$(RUST_Z80)/bin/llvm-ar" x "$(RUST_Z80)/lib/z80/z80_rt.lib" $(RUNTIME:%=%.rel)
	for file in $(3); do $(SDAS) -o $(BUILD)/$(1)/$$file.rel hirahira-msx/src/$$file.s || exit 1; done
	$(SDCC) $(LDFLAGS:0x4010=0x4018) --data-loc 0x28000 -Wl-b_INITIALIZED=$(4) --nostdlib -o $(BUILD)/hirahira-$(1).ihx \
		$(foreach file,$(3),$(BUILD)/$(1)/$(file).rel) $(RUNTIME:%=$(BUILD)/$(1)/%.rel) $(BUILD)/$(1)/rust.rel -L "$(RUST_Z80)/lib/z80" -l z80_rt.lib
	@size=$$(awk '/^(_CODE|_HOME|_INITIALIZER|_GSINIT|_GSFINAL) /{n = $$5; sub(/\..*/, "", n); t += n} END{print t}' \
	  $(BUILD)/hirahira-$(1).map); echo "$(BUILD)/hirahira-$(1).rom: $$size bytes of code"; \
	  if [ $$size -gt $$(($(4) - 0x4018)) ]; then echo "the code is over the variables, at $(4)" >&2; exit 1; fi; \
	  end=$$(awk '$$2 == "s__HEAP" {print $$1}' $(BUILD)/hirahira-$(1).map); stack=$$(($(STACK_TOP) - 0x$$end)); \
	  echo "and $$stack bytes for the stack"; \
	  if [ $$stack -lt $(STACK) ]; then echo "the variables leave less than $(STACK) bytes to the stack" >&2; exit 1; fi; \
	  far=$$(awk '/^_DATA /{n = $$5; sub(/\..*/, "", n); print n + 0; exit}' $(BUILD)/hirahira-$(1).map); \
	  echo "and $$far of the 16384 of the far bank"; [ $$far -le 16384 ] || { echo "the far code is too long" >&2; exit 1; }
	makebin -s 0x30000 $(BUILD)/hirahira-$(1).ihx $(BUILD)/hirahira-$(1).bin
	tail -c +16385 $(BUILD)/hirahira-$(1).bin | head -c 32768 > $(BUILD)/hirahira-$(1).rom
	@{ tail -c +49153 $(BUILD)/hirahira-$(1).bin | head -c 16384; \
	  tail -c +163841 $(BUILD)/hirahira-$(1).bin | head -c 16384; } > $(BUILD)/hirahira-$(1)-last.bin
endef

# The game, 1 MB in 64 banks of 16 KB: the code's two, the data's from bank 2, the code for the RAM in
# RAM_BANK and the far code in the next one (start.s); the last 128 KB, blank, are two sectors of the flash
# of an ASCII16-X, where the game keeps the scores and the settings (ADR 0048).
RAM_BANK := 54
GAME := $(BUILD)/hirahira-game
blank = head -c $(1) /dev/zero | LC_ALL=C tr '\0' '\377'
game: $(ASSETS)
	$(call RUST_ROM,game,,start game sound flash,0xD000,splash menu cartridge screen.Screen.open)
	cat $(BUILD)/assets/data.bin >> $(GAME).rom
	@free=$$(($(RAM_BANK) * 16384 - $$(wc -c < $(GAME).rom))); echo "and $$free bytes free for data"; \
	  if [ $$free -le 0 ]; then echo "too much data" >&2; exit 1; fi; $(call blank,$$free) >> $(GAME).rom
	@{ cat $(GAME)-last.bin; $(call blank,131072); } >> $(GAME).rom
	@[ $$(wc -c < $(GAME).rom) -eq 1048576 ] || { echo "the ROM is not 1 MB" >&2; exit 1; }

play: game
	$(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16

# The reference game's score, pairs, seasons and field on the Mac (amiga/rust-core).
REFERENCE := score 1840, pairs 455, seasons 20, field 000000000000000000000000000000000000000000000000004000002000304000203130
# The same with the rules people play by (hirahira_core, the test of the endless game).
GARDEN := score 6440, pairs 435, seasons 1, field 000000000000000000000000000000000000000000000000000000040000030000242377
# That of 27 December 2026 with the same buttons: the field fills after 24 pairs.
TODAY := score 40, pairs 24
# The game of seed 2092 with the reference game's buttons up to tick 2492, when the frost that came with the
# second season has landed (hirahira_core on the Mac).
FROST := score 2380, pairs 45, seasons 1, field 020000030070010040070030020010040030010030037040013031021012041127134247
game-check: game
	@mkdir -p $(BUILD)/shots && rm -f $(BUILD)/game-*.txt $(BUILD)/shots/game-*.png
	@$(SILENT) GAME=reference $(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16 -script tools/game.tcl & \
	$(SILENT) GAME=garden $(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16 -script tools/game.tcl & \
	$(SILENT) GAME=keys $(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16 -script tools/game.tcl & \
	for run in frost menu today back; do $(SILENT) GAME=$$run $(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16 -script tools/game.tcl & done; wait
	@cat $(BUILD)/game-reference.txt $(BUILD)/game-garden.txt $(BUILD)/game-frost.txt $(BUILD)/game-keys.txt $(BUILD)/game-menu.txt $(BUILD)/game-today.txt $(BUILD)/game-back.txt
	@grep -q "^$(REFERENCE)$$" $(BUILD)/game-reference.txt
	@grep -q "^$(GARDEN)$$" $(BUILD)/game-garden.txt
	@grep -q "^$(FROST)$$" $(BUILD)/game-frost.txt || { echo "the frost of a new season is not drawn" >&2; exit 1; }
	@for run in reference garden frost keys; do for line in "cells wrong on the screen: 0; VRAM accesses too fast: 0" \
		"sprites changed inside the picture: 0" "lists of sprites without their end: 0"; do grep -qx "$$line" $(BUILD)/game-$$run.txt || \
		{ echo "game-$$run.txt has not: $$line" >&2; exit 1; }; done; done
	@for run in menu today back; do grep -q "^$$run on .*: 0 steps wrong; VRAM accesses too fast: 0$$" $(BUILD)/game-$$run.txt || exit 1; done
	@grep -qx "$(TODAY)" $(BUILD)/game-today.txt

# The script must come to its end, and have tried every key of the keymap.
keys-check: game
	@$(SILENT) $(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16 -script tools/controls.tcl
	@cat $(BUILD)/controls.txt
	@tail -1 $(BUILD)/controls.txt | grep -q "^[1-9][0-9]* keys and contacts tried, 0 wrong$$"
	@awk 'NR == FNR { sub(/:$$/, "", $$4); if ($$1 == "ok") tried[$$2, $$4] = 1; next } \
	  { keys++; if (!(($$4, $$2) in tried)) { print $$4 " to " $$2 " was not tried"; missing = 1 } } \
	  END { if (!keys) print "no keys to try"; exit missing || !keys }' $(BUILD)/controls.txt $(BUILD)/assets/keys.txt >&2

keep-check: game
	@mkdir -p $(BUILD)/shots
	@$(PYTHON) tools/keep.py "$(OPENMSX)" "$(MACHINE)" $(GAME).rom

game-check-88:
	@$(MAKE) game-check MACHINE="$(MACHINE_88)"

# The second machine is the first without its MSX-MUSIC, in a copy of openMSX's home.
SOUND_HOME := $(CURDIR)/$(BUILD)/sound-home
sound-check: game
	@rm -rf $(SOUND_HOME) $(BUILD)/sound-*.txt $(BUILD)/sound-*.wav && mkdir -p $(SOUND_HOME)
	@cp -R $(OPENMSX_HOME)/share $(SOUND_HOME)/
	@sed '/<MSX-MUSIC/,/<\/MSX-MUSIC>/d' "$(OPENMSX_HOME)/share/machines/$(MACHINE).xml" > "$(SOUND_HOME)/share/machines/PSG.xml"
	@for run in "opll $(MACHINE)" "psg PSG"; do set -- $$run; \
	  SOUND=$$1 $(SILENT) OPENMSX_HOME=$(SOUND_HOME) $(OPENMSX) -machine $$2 -carta $(GAME).rom -romtype ASCII16 -script tools/sound.tcl & \
	done; wait
	@cat $(BUILD)/sound-opll.txt $(BUILD)/sound-psg.txt
	@$(PYTHON) tools/sound.py $(BUILD)/sound-opll $(BUILD)/assets/score.txt opll
	@$(PYTHON) tools/sound.py $(BUILD)/sound-psg $(BUILD)/assets/score.txt psg

timeline: game
	@$(SILENT) $(OPENMSX) -machine $(MACHINE) -carta $(GAME).rom -romtype ASCII16 -script tools/timeline.tcl

core:
	$(call RUST_ROM,core,--features core-check,start,0xC000)

core-check: core
	@mkdir -p $(BUILD)/shots && rm -f $(BUILD)/core.txt $(BUILD)/refused.txt
	$(SILENT) CORE=core $(OPENMSX) -machine $(MACHINE) -carta $(CORE).rom -romtype ASCII16 -script tools/core.tcl
	$(SILENT) CORE=refused $(OPENMSX) -machine $(MACHINE_V9958) -carta $(CORE).rom -romtype ASCII16 -script tools/core.tcl
	@cat $(BUILD)/core.txt $(BUILD)/refused.txt
	@grep -q "^fingerprint $(FINGERPRINT), 20000 ticks, played" $(BUILD)/core.txt
	@grep -q "text mode 1" $(BUILD)/refused.txt && grep -q "^no game: 0 ticks" $(BUILD)/refused.txt

poc: $(ROM)

# What the converter is made of: its crate, but for the websites' part, those it uses, the fonts, and the versions
# of the libraries.
CONVERTER := $(shell find $(patsubst %,../crates/hirahira_%,assets audio controls core game garden) \
	\( -name examples -o -path '*/hirahira_assets/src/site*' \) -prune -o \( -name '*.rs' -o -name Cargo.toml \) -print) \
	../assets/fonts/EBGaramond-wght.ttf ../assets/fonts/loader-glyphs.txt ../Cargo.toml ../Cargo.lock

$(ASSETS) &: $(SEASONS:%=$(ART)/garden-%.jpeg) $(SEASONS:%=$(CELLS)/blossoms-%.png) $(CONVERTER)
	cargo run -q --release --locked -p hirahira_assets -- msx $(ART) $(CELLS) $(BUILD)/assets

$(BUILD)/%.rel: poc/%.s
	@mkdir -p $(BUILD)
	$(SDAS) -o $@ $<

$(BUILD)/main.rel: poc/main.c $(BUILD)/assets/assets.h
	$(SDCC) $(CFLAGS) -c -o $@ $<

$(BUILD)/poc.ihx: $(BUILD)/crt0.rel $(BUILD)/main.rel $(BUILD)/vdp.rel
	$(SDCC) $(LDFLAGS) -o $@ $^

# Bank 0 is the 16 KB from 0x4000; the four data banks of spring follow, and the ROM is padded to 128 KB.
$(ROM): $(BUILD)/poc.ihx $(BUILD)/assets/data.bin
	makebin -s 0x8000 $< $(BUILD)/page01.bin
	tail -c 16384 $(BUILD)/page01.bin > $@
	head -c 65536 $(BUILD)/assets/data.bin >> $@
	@size=$$(wc -c < $@); if [ $$size -gt 131072 ]; then echo "the ROM is $$size bytes, over 128 KB" >&2; exit 1; fi
	@dd if=/dev/zero bs=1 count=$$((131072 - $$(wc -c < $@))) 2>/dev/null | LC_ALL=C tr '\0' '\377' >> $@
	@echo "$@: $$(wc -c < $@) bytes, code $$(grep -E '^ *_CODE ' $(BUILD)/poc.map | awk '{print $$5}') bytes"

run: $(ROM)
	$(OPENMSX) -machine $(MACHINE) -carta $(ROM) -romtype ASCII16

check: $(ROM)
	@rm -rf $(BUILD)/shots && mkdir -p $(BUILD)/shots
	$(SILENT) POC=poc $(OPENMSX) -machine $(MACHINE) -carta $(ROM) -romtype ASCII16 -script tools/poc.tcl
	$(SILENT) POC=refused $(OPENMSX) -machine $(MACHINE_V9958) -carta $(ROM) -romtype ASCII16 -script tools/poc.tcl
	@cat $(BUILD)/poc-timing.txt $(BUILD)/refused.txt $(BUILD)/assets/quality.txt
	@magick $(BUILD)/shots/poc-screen-raw.png -crop 256x212+32+14 +repage $(BUILD)/shots/poc-screen.png
	@magick compare -metric AE -fuzz 4% $(BUILD)/shots/poc-screen.png $(BUILD)/assets/expected.png null: \
	  2>$(BUILD)/poc-difference.txt; \
	  echo "pixels different from expected.png: $$(cat $(BUILD)/poc-difference.txt)"; \
	  grep -q "^0 " $(BUILD)/poc-difference.txt
	@grep -q "text mode 1" $(BUILD)/refused.txt

clean:
	rm -rf $(BUILD)
