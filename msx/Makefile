# HiraHira on the MSX2+: the proof of concept (plan docs/plans/msx-port.md, ADR 0038).
#
#   make poc        builds build/hirahira-poc.rom, a 128 KB ASCII16 MegaROM: the code in bank 0, in
#                   C with SDCC, the data from bank 1, made by `hirahira-assets msx` from the spring
#                   painting and the Amiga's full-colour blossom cells
#   make run        starts it in openMSX on C-BIOS's MSX2+ (V9958, 60 Hz); MACHINE=C-BIOS_MSX2+_EU
#                   for the 50 Hz machine
#   make check      starts it with tools/poc.tcl: screenshots in build/shots, the tune in
#                   build/tune.wav, the time each piece of work takes in build/timing.txt, and the
#                   screen without sprites (the 256 × 212 inside the border) compared with
#                   build/assets/expected.png, pixel by pixel; exits with 0 only if they are equal
#                   within 4%: openMSX's DAC is a few levels brighter than the converter's linear
#                   5-to-8-bit mapping, at most 10 of 255. It needs ImageMagick's magick
#   make clean      removes build/
#
# It needs SDCC 4.6 (`brew install sdcc`) and openMSX (`brew install openmsx`), which brings the
# free C-BIOS. No system ROM of a real MSX is used or needed, and none goes into the repository.

BUILD := build
ART ?= ../assets/art/backgrounds/garden-spring.jpeg
CELLS ?= ../assets/build/amiga/cells/blossoms-spring.png
MACHINE ?= C-BIOS_MSX2+
OPENMSX ?= openmsx

SDCC := sdcc
SDAS := sdasz80
CFLAGS := -mz80 --std-c11 --opt-code-speed -I$(BUILD)/assets
# Bank 0 sits in page 1 for the whole run: the header at 0x4000, the code after it; the variables
# in page 3, below the BIOS's.
LDFLAGS := -mz80 --no-std-crt0 --code-loc 0x4010 --data-loc 0xC000

ROM := $(BUILD)/hirahira-poc.rom
OBJECTS := $(BUILD)/crt0.rel $(BUILD)/main.rel $(BUILD)/vdp.rel

.PHONY: poc run check clean

poc: $(ROM)

$(BUILD)/assets/assets.h $(BUILD)/assets/data.bin &: $(ART) $(CELLS)
	cargo run -q --release --locked -p hirahira_assets -- msx $(ART) $(CELLS) $(BUILD)/assets

$(BUILD)/%.rel: poc/%.s
	@mkdir -p $(BUILD)
	$(SDAS) -o $@ $<

$(BUILD)/main.rel: poc/main.c $(BUILD)/assets/assets.h
	$(SDCC) $(CFLAGS) -c -o $@ $<

$(BUILD)/poc.ihx: $(OBJECTS)
	$(SDCC) $(LDFLAGS) -o $@ $(OBJECTS)

# Bank 0 is the 16 KB from 0x4000; the data banks follow, and the ROM is padded to 128 KB.
$(ROM): $(BUILD)/poc.ihx $(BUILD)/assets/data.bin
	makebin -s 0x8000 $< $(BUILD)/page01.bin
	tail -c 16384 $(BUILD)/page01.bin > $@
	cat $(BUILD)/assets/data.bin >> $@
	@size=$$(wc -c < $@); if [ $$size -gt 131072 ]; then echo "the ROM is $$size bytes, over 128 KB" >&2; exit 1; fi
	@dd if=/dev/zero bs=1 count=$$((131072 - $$(wc -c < $@))) 2>/dev/null | LC_ALL=C tr '\0' '\377' >> $@
	@echo "$@: $$(wc -c < $@) bytes, code $$(grep -E '^ *_CODE ' $(BUILD)/poc.map | awk '{print $$5}') bytes"

run: $(ROM)
	$(OPENMSX) -machine $(MACHINE) -carta $(ROM) -romtype ASCII16

check: $(ROM)
	@rm -rf $(BUILD)/shots && mkdir -p $(BUILD)/shots
	$(OPENMSX) -machine $(MACHINE) -carta $(ROM) -romtype ASCII16 -script tools/poc.tcl
	@cat $(BUILD)/timing.txt
	@magick $(BUILD)/shots/screen-raw.png -crop 256x212+36+14 +repage $(BUILD)/shots/screen.png
	@magick compare -metric AE -fuzz 4% $(BUILD)/shots/screen.png $(BUILD)/assets/expected.png null: 2>$(BUILD)/difference.txt; \
	  echo "pixels different from expected.png: $$(cat $(BUILD)/difference.txt)"; \
	  grep -q "^0 " $(BUILD)/difference.txt

clean:
	rm -rf $(BUILD)
