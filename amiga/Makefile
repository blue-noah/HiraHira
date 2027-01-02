# HiraHira for the Amiga 1200 AGA (ADR 0024, plan docs/plans/amiga-port.md).
#
#   make amiga    builds build/hello, a Hunk executable, in the compiler container
#   make run      starts it in Copperline, on the A1200 with the 030 of a1200.toml
#   make check    starts it in Copperline without a window, with the AROS ROM: compares the screen
#                 pixel by pixel with hello/garden-spring.png, presses space and checks that the
#                 program exits with 0. If it does not exit, build/timeout.png is there at the end
#   make rust-probe  the Rust probe: the core built for the 68030 plays the reference game in
#                 Copperline; exits with 0 only if the fingerprint is the Mac's
#   make rust-probe-patched  the same probe, with our patched llc (tools/llc.sh)
#   make game     builds the game, build/game/HiraHira, all in Rust with our llc, crunched: a stub
#                 (hirahira-amiga/src/stub.s) unpacks it when it starts; and its data files.
#                 It fails if llc's assembly has an instruction that does not exist on an address
#                 register with one as its destination (tools/check-asm.sh)
#   make game-run starts it in Copperline; GAME_ARGS=DEMO makes it play by itself, and with
#                 GAME_ARGS="DEMO WINTER" it starts in winter (or SPRING, SUMMER, AUTUMN)
#   make game-demo  without a window: the demo plays the reference game and the game exits
#                 with 0 only if the fingerprint is the Mac's; make play-demo plays it without
#                 building the game again
#   make adf      the bootable disk build/hirahira.adf, with the game in the Startup-Sequence and
#                 its sounds, and the optional second disk build/hirahira-extra.adf, volume
#                 HiraHiraExtra, with the extras: in DF1 the falling pair sways
#   EXTRAS=0      make game, game-run and game-demo without the extras next to the executable
#   make clean    removes build/
#
# Outside the container `make amiga` runs docker or podman with the image pinned by digest and,
# inside, runs itself again. In CI the job already runs in the image, and builds directly.

# bebbo's (Stefan Franke) amiga-gcc, GCC 16.2, in the AmigaPorts build packaged by
# Stefan Reinauer: with vasm, vlink, the NDK 3.2 and the amitools. linux/amd64 only.
IMAGE := docker.io/stefanreinauer/amiga-gcc:gcc-v16.2-20261201@sha256:865f6c777afee2047d99f5b590034ff36c350c54bf4db1318add1aad452344b6

BUILD := build
CC := m68k-amigaos-gcc
VASM := vasmm68k_mot

# C99 with the GNU extensions the NDK headers need; 68020 like the stock A1200,
# tuned for the 68030 of the reference machine. libnix, without ixemul.
CFLAGS := -std=gnu99 -Os -m68020 -mtune=68030 -Wall -Wextra -Werror -noixemul
LDFLAGS := -noixemul
VASMFLAGS := -quiet -Fhunk -m68020 -I hello

CONTAINER ?= $(shell command -v docker 2>/dev/null || command -v podman 2>/dev/null)
# With docker the files written in the volume would belong to root: enter as the user who builds.
# Rootless podman already does it by itself.
CONTAINER_USER := $(if $(findstring docker,$(notdir $(CONTAINER))),--user $(shell id -u):$(shell id -g))
COPPERLINE ?= $(shell command -v copperline 2>/dev/null || echo /Applications/Copperline.app/Contents/MacOS/copperline)
# The Kickstart for Copperline: empty, the included AROS ROM boots; otherwise the path of a
# Kickstart 3.1 or 3.2 for the A1200, which comes only from the environment (KICKSTART=... make game-demo).
# The ROM is under copyright and its path is personal: neither goes into the repository.
# Kickstart 3.1 is the reference for measurements, AROS must keep being enough.
KICKSTART ?=

.PHONY: amiga run check rust-probe rust-probe-patched game game-run game-demo play-demo keys adf timeline clean

ifneq ($(shell command -v $(CC) 2>/dev/null),)

amiga: $(BUILD)/hello

$(BUILD)/hello: $(BUILD)/hello.o $(BUILD)/garden.o
	$(CC) $(LDFLAGS) -o $@ $^

$(BUILD)/hello.o: hello/hello.c | $(BUILD)
	$(CC) $(CFLAGS) -c -o $@ $<

$(BUILD)/garden.o: hello/garden.s hello/garden-spring.bin | $(BUILD)
	$(VASM) $(VASMFLAGS) -o $@ $<

$(BUILD):
	mkdir -p $@

else

amiga:
	@test -n "$(CONTAINER)" || { echo "docker or podman is needed (README, Amiga section)"; exit 1; }
	$(CONTAINER) run --rm --platform linux/amd64 $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work \
		$(IMAGE) make amiga

endif

run: amiga
	"$(COPPERLINE)" $(KICKSTART) --config a1200.toml --run $(BUILD)/hello

check: amiga
	"$(COPPERLINE)" $(KICKSTART) --config a1200.toml --noaudio --native-screenshots --run $(BUILD)/hello \
		--expect-screenshot 25 hello/garden-spring.png --press-after 26 space \
		--screenshot-after 60 $(BUILD)/timeout.png --exit-on-return

# The Rust probe (step 2 of the plan). rustc runs natively in an image of ours, arm64 or amd64:
# the amiga-gcc image exists only for amd64, and on the Mac rustc emulated by qemu crashes.
# binutils ld gathers the ELF objects into one, with code and constants in the same
# section (rust-probe/one-hunk.ld); vlink, from the amiga-gcc image, makes a Hunk executable of it.
RUST_IMAGE := hirahira-amiga-rust
RUST_TARGET := m68k-unknown-none-elf
RUST_LIB := $(BUILD)/rust-target/$(RUST_TARGET)/release/libhirahira_amiga_probe.a

rust-probe:
	$(CONTAINER) build -q -t $(RUST_IMAGE) rust-probe
	$(CONTAINER) run --rm $(CONTAINER_USER) -v "$(CURDIR)/..:/repo" -w /repo/amiga/rust-probe \
		-e CARGO_TARGET_DIR=/repo/amiga/$(BUILD)/rust-target $(RUST_IMAGE) sh -c '\
		cargo build --release --target $(RUST_TARGET) -Z build-std=core,compiler_builtins \
			-Z build-std-features=compiler-builtins-mem && \
		m68k-linux-gnu-ld -r -T one-hunk.ld --gc-sections -e _start \
			-o /repo/amiga/$(BUILD)/rust-probe.elf /repo/amiga/$(RUST_LIB)'
	$(CONTAINER) run --rm --platform linux/amd64 $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work \
		$(IMAGE) vlink -bamigahunk -Bstatic -s -o $(BUILD)/rust-probe $(BUILD)/rust-probe.elf
	"$(COPPERLINE)" $(KICKSTART) --config a1200.toml --noaudio --run $(BUILD)/rust-probe \
		--screenshot-after 120 $(BUILD)/rust-timeout.png --exit-on-return

# The same probe with the m68k backend patched by us (blue-noah/llvm-m68k-builds, which tools/llc.sh downloads). rustc, native
# on the host of llc, compiles with -C save-temps: what remains is the module's
# bitcode after LTO and the bitcode of compiler_builtins, which stays out of LTO. Our llc compiles
# them, with the options rustc gives its LLVM; then ld and vlink in the containers, as above.
# RUST_OPT_LEVEL picks the opt-level of the release profile: 2 like Cargo.toml, or s, z, 1, 3.
LLVM_M68K ?= $(HOME)/.cache/hirahira/llvm-m68k
LLC ?= $(LLVM_M68K)/bin/llc
RUST_OPT_LEVEL ?= 2
# rustc: 0 -> None, 1 -> Less, 2, s e z -> Default, 3 -> Aggressive
LLC_OPT := -O$(or $(filter 0 1 3,$(RUST_OPT_LEVEL)),2)
LLC_FLAGS := $(LLC_OPT) -mcpu=M68030 -filetype=obj -relocation-model=static -function-sections \
	-data-sections -trap-unreachable -no-trap-after-noreturn
PATCHED := $(BUILD)/rust-patched

rust-probe-patched:
	@test -x "$(LLC)" || { echo "our llc is missing in $(LLC): tools/llc.sh"; exit 1; }
	rm -rf $(PATCHED) && mkdir -p $(PATCHED)
	cd rust-probe && CARGO_TARGET_DIR="$(CURDIR)/$(PATCHED)/target" \
		CARGO_PROFILE_RELEASE_OPT_LEVEL=$(RUST_OPT_LEVEL) \
		RUSTFLAGS="-C target-cpu=M68030 -C save-temps" \
		cargo build --release --target $(RUST_TARGET) -Z build-std=core,compiler_builtins \
			-Z build-std-features=compiler-builtins-mem
	"$(LLC)" $(LLC_FLAGS) -o $(PATCHED)/probe.o \
		$(PATCHED)/target/$(RUST_TARGET)/release/build/hirahira_amiga_probe/*/out/*.rcgu.o.rcgu.bc
	"$(LLC)" $(LLC_FLAGS) -o $(PATCHED)/builtins.o \
		$$(ls $(PATCHED)/target/$(RUST_TARGET)/release/build/compiler_builtins/*/out/*.rcgu.bc \
			| grep -v no-opt)
	$(CONTAINER) build -q -t $(RUST_IMAGE) rust-probe
	$(CONTAINER) run --rm $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work $(RUST_IMAGE) \
		m68k-linux-gnu-ld -r -T rust-probe/one-hunk.ld --gc-sections -e _start \
			-o $(PATCHED)/rust-probe.elf $(PATCHED)/probe.o $(PATCHED)/builtins.o
	$(CONTAINER) run --rm --platform linux/amd64 $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work \
		$(IMAGE) vlink -bamigahunk -Bstatic -s -o $(PATCHED)/rust-probe $(PATCHED)/rust-probe.elf
	"$(COPPERLINE)" $(KICKSTART) --config a1200.toml --noaudio --run $(PATCHED)/rust-probe \
		--screenshot-after 120 $(PATCHED)/timeout.png --exit-on-return

# The game (steps 1 and 2 of the roadmap with decision (c)): the same chain as the probe, plus
# call.s, assembled by GNU as; then the program is divided in two (ADR 0045): HiraHira, the start,
# which shows the loader, and the game, in HiraHira.gme. `hirahira-assets reach` finds what goes in
# the start, everything `_start` reaches without the function `hirahira_game`, and prints it piece by
# piece: a call to something big from the start brings it there.
GAME := $(BUILD)/game
# The game's opt-level: 3, like hirahira-amiga/Cargo.toml. On the stock A1200 the calm skips
# a quarter fewer fields than with 2, on the 68030 it is no worse; the executable weighs 34 KB
# more.
GAME_OPT_LEVEL ?= 3
# Loops are unrolled as with opt-level 2, not 3. Measured on the reference game on the stock A1200:
# 8 KB less on the disk, and 1 458 fields skipped against 1 485. At 100 the calm skips 26 more.
GAME_RUSTFLAGS := -C llvm-args=-unroll-threshold=150
# The processor: the 68020 of the stock A1200. The same code runs on the 68030 of the
# accelerators (a1200.toml), while code for the 68030 is not guaranteed on the 68020.
GAME_CPU := M68020
# The Cargo target, one per opt-level, processor and flags, these two as a checksum: llc takes the
# most recent bitcode, and Cargo does not rewrite what it has already compiled with the same ones.
# In a single target, going back to earlier flags, llc would silently have taken the others'
# bitcode.
GAME_TARGET := $(GAME)/target-o$(GAME_OPT_LEVEL)-$(shell echo '$(GAME_CPU) $(GAME_RUSTFLAGS)' | cksum | cut -d ' ' -f 1)
GAME_RELEASE := $(GAME_TARGET)/$(RUST_TARGET)/release/build
# The stack: 12 KB, as the game asks (hirahira-amiga/src/start.rs).
GAME_STACK := 12288
GAME_ARGS ?=
# The machine of game-run and game-demo: the A1200 with the 68030, or the stock one with
# MACHINE=a1200-stock.toml.
MACHINE ?= a1200.toml
# How many emulated seconds game-demo waits for the reference game to end: 420 are enough on the
# 68030, while the stock A1200 needs between 420 and 500 with Kickstart 3.1 and between 500 and
# 600 with AROS (measured on 18 December 2026).
DEMO_SECONDS ?= $(if $(findstring stock,$(MACHINE)),900,420)
# The "large" code model: absolute 32-bit addresses for data.
GAME_LLC_FLAGS := $(filter-out -mcpu=% -O%,$(LLC_FLAGS)) -O$(or $(filter 0 1 3,$(GAME_OPT_LEVEL)),2) \
	-mcpu=$(GAME_CPU) -code-model=large
# The same code as text, only for tools/check-asm.sh: an AND or an EXT on an address register does
# not exist, and the encoder silently writes it on the data register with the same number, so
# only the text shows it (blue-noah/llvm-m68k-builds, patch 0008). A second llc run costs about 2 s.
GAME_LLC_ASM_FLAGS := $(filter-out -filetype=%,$(GAME_LLC_FLAGS)) -filetype=asm

# The crunched executable (crates/hirahira_assets/src/amiga/crunch.rs): the stub, assembled on its
# own and copied out as raw bytes, and the start packed with the LZ of the assets; the stub unpacks
# it into memory. The game itself is unpacked by the start (hirahira-amiga/src/part.rs).
CRUNCHER := cargo run -q --locked --release --manifest-path ../Cargo.toml -p hirahira_assets --

# The assets, next to the executable in HiraHira.dat: first the loader's pictures of the season
# changes, the others are in the executable; then for each season, in this order, the painting, the flower
# sheet, the flowers for the sprites and the plants, each season from a 512-byte block of the file, which the
# filesystem reads straight into the game's memory; after them the words of the service ema, read
# only when D opens it (hirahira-amiga/src/assets.rs). The sounds, with the loader's theme, the
# game's program and the title screen's pictures are in HiraHira.gme, in the order in which the start
# reads them, right after the executable on the disk (ADR 0045).
AMIGA_ASSETS := ../assets/build/amiga
SEASONS := spring summer autumn winter
# The extras of the optional second disk, HiraHira.ext (hirahira-amiga/src/extras.rs): the sway
# frames of the falling pair, season by season. make game puts a copy next to the executable, where
# the game looks first, unless EXTRAS=0: then the game plays as with disk 1 alone.
EXTRAS ?= 1

game:
	@test -x "$(LLC)" || { echo "our llc is missing in $(LLC): tools/llc.sh"; exit 1; }
	mkdir -p $(GAME)/obj
	cd hirahira-amiga && CARGO_TARGET_DIR="$(CURDIR)/$(GAME_TARGET)" \
		CARGO_PROFILE_RELEASE_OPT_LEVEL=$(GAME_OPT_LEVEL) \
		RUSTFLAGS="-C target-cpu=$(GAME_CPU) -C save-temps $(GAME_RUSTFLAGS)" \
		cargo build --release --target $(RUST_TARGET) -Z build-std=core,compiler_builtins \
			-Z build-std-features=compiler-builtins-mem
	"$(LLC)" $(GAME_LLC_FLAGS) -o $(GAME)/obj/game.o \
		$$(ls -t $(GAME_RELEASE)/hirahira_amiga/*/out/*.rcgu.o.rcgu.bc | head -1)
	"$(LLC)" $(GAME_LLC_FLAGS) -o $(GAME)/obj/builtins.o \
		$$(ls -t $(GAME_RELEASE)/compiler_builtins/*/out/*.rcgu.bc | grep -v no-opt | head -1)
	"$(LLC)" $(GAME_LLC_ASM_FLAGS) -o $(GAME)/obj/game.s \
		$$(ls -t $(GAME_RELEASE)/hirahira_amiga/*/out/*.rcgu.o.rcgu.bc | head -1)
	"$(LLC)" $(GAME_LLC_ASM_FLAGS) -o $(GAME)/obj/builtins.s \
		$$(ls -t $(GAME_RELEASE)/compiler_builtins/*/out/*.rcgu.bc | grep -v no-opt | head -1)
	tools/check-asm.sh $(GAME)/obj/game.s $(GAME)/obj/builtins.s
	$(CONTAINER) build -q -t $(RUST_IMAGE) rust-probe
	$(CONTAINER) run --rm $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work $(RUST_IMAGE) sh -c '\
		m68k-linux-gnu-as -m68020 -o $(GAME)/obj/call.o hirahira-amiga/src/call.s && \
		m68k-linux-gnu-as -m68020 -o $(GAME)/obj/audio.o hirahira-amiga/src/audio.s && \
		m68k-linux-gnu-as -m68020 -o $(GAME)/obj/unpack.o hirahira-amiga/src/unpack.s && \
		m68k-linux-gnu-as -m68020 -o $(GAME)/obj/coded.o hirahira-amiga/src/coded.s && \
		m68k-linux-gnu-ld -r --unique --gc-sections -e _start -o $(GAME)/obj/all.elf \
			$(GAME)/obj/call.o $(GAME)/obj/audio.o $(GAME)/obj/unpack.o $(GAME)/obj/coded.o $(GAME)/obj/game.o $(GAME)/obj/builtins.o && \
		m68k-linux-gnu-as -m68020 -I hirahira-amiga/src -o $(GAME)/obj/stub.o hirahira-amiga/src/stub.s && \
		m68k-linux-gnu-ld -T hirahira-amiga/stub.ld -o $(GAME)/obj/stub.elf $(GAME)/obj/stub.o && \
		m68k-linux-gnu-objcopy -O binary $(GAME)/obj/stub.elf $(GAME)/stub.bin && \
		m68k-linux-gnu-as -m68020 -o $(GAME)/obj/boot.o hirahira-amiga/src/boot.s && \
		m68k-linux-gnu-ld -T hirahira-amiga/stub.ld -o $(GAME)/obj/boot.elf $(GAME)/obj/boot.o && \
		m68k-linux-gnu-objcopy -O binary $(GAME)/obj/boot.elf $(GAME)/boot.bin'
	$(CRUNCHER) reach $(GAME)/obj/all.elf hirahira_game $(GAME)/parts.ld > $(GAME)/parts.txt
	@head -16 $(GAME)/parts.txt
	$(CONTAINER) run --rm $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work $(RUST_IMAGE) \
		m68k-linux-gnu-ld -r -T $(GAME)/parts.ld -o $(GAME)/game.elf $(GAME)/obj/all.elf
	$(CONTAINER) run --rm --platform linux/amd64 $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work \
		$(IMAGE) vlink -bamigahunk -Bstatic -s -o $(GAME)/HiraHira.unpacked $(GAME)/game.elf
	$(CRUNCHER) split $(GAME)/stub.bin $(GAME)/HiraHira.unpacked $(GAME)/HiraHira $(GAME)/part.bin
	$(CRUNCHER) join $(GAME)/HiraHira.gme $(AMIGA_ASSETS)/sounds.hha $(GAME)/part.bin $(AMIGA_ASSETS)/pond.hhw
	$(CRUNCHER) changes $(AMIGA_ASSETS)/loader.hhl $(GAME)/HiraHira.dat
	for season in $(SEASONS); do \
		head -c $$(( (512 - $$(wc -c < $(GAME)/HiraHira.dat) % 512) % 512 )) /dev/zero >> $(GAME)/HiraHira.dat; \
		cat $(addprefix $(AMIGA_ASSETS)/,garden-$$season.hhp blossoms-$$season.hhc sprites-$$season.hhb \
			plants-$$season.hhg) \
			>> $(GAME)/HiraHira.dat || exit 1; \
	done
	cat $(AMIGA_ASSETS)/service.hhe >> $(GAME)/HiraHira.dat
	rm -f $(GAME)/HiraHira.snd $(GAME)/HiraHira.pnd
	rm -f $(GAME)/HiraHira.ext
	$(if $(filter 1,$(EXTRAS)),cp $(AMIGA_ASSETS)/extras.hhx $(GAME)/HiraHira.ext)
	@ls -l $(GAME)/HiraHira $(GAME)/HiraHira.gme $(GAME)/HiraHira.dat $(if $(filter 1,$(EXTRAS)),$(GAME)/HiraHira.ext)

game-run: game
	"$(COPPERLINE)" $(KICKSTART) --config $(MACHINE) --run-stack $(GAME_STACK) --run $(GAME)/HiraHira \
		$(if $(GAME_ARGS),--run-args "$(GAME_ARGS)")

game-demo: game
	$(MAKE) play-demo

# game-demo with the game already built: nothing is written while it plays, so CI plays it beside
# the build of the site.
play-demo:
	"$(COPPERLINE)" $(KICKSTART) --config $(MACHINE) --noaudio --run-stack $(GAME_STACK) --run $(GAME)/HiraHira \
		--run-args DEMO --screenshot-after $(DEMO_SECONDS) $(GAME)/demo-timeout.png --exit-on-return

# The disks. Disk 1: FFS, bootable, with the Startup-Sequence that sets the stack and starts the
# game, and the sounds right after the executable, which the game reads first; it plays alone.
# Disk 2, optional: the FFS volume HiraHiraExtra with the extras, which the game finds in any
# drive, DF1: for example (README, Amiga section). The amitools (xdftool) come with uvx.
adf: game
	printf 'Stack $(GAME_STACK)\nHiraHira\n' > $(GAME)/startup-sequence
	rm -f $(BUILD)/hirahira.adf $(BUILD)/hirahira-extra.adf
	uvx --from amitools xdftool $(BUILD)/hirahira.adf create + format HiraHira ffs + boot write $(GAME)/boot.bin \
		+ makedir S + write $(GAME)/startup-sequence S/Startup-Sequence + write $(GAME)/HiraHira HiraHira \
		+ write $(GAME)/HiraHira.gme HiraHira.gme \
		+ write $(GAME)/HiraHira.dat HiraHira.dat
	uvx --from amitools xdftool $(BUILD)/hirahira-extra.adf create + format HiraHiraExtra ffs \
		+ write $(AMIGA_ASSETS)/extras.hhx HiraHira.ext
	@ls -l $(BUILD)/hirahira.adf $(BUILD)/hirahira-extra.adf

# Presses every key of the keymap, and the joystick, in the game, and checks what each did in its
# marks (hirahira-amiga/src/trace.rs); then a key let go behind the loader of a season change, on the
# stock A1200. About six minutes.
keys: game
	cd .. && cargo run -q --release -p hirahira_assets -- site $(CURDIR)/$(BUILD)/site
	python3 tools/keys.py "$(COPPERLINE)" $(MACHINE) $(GAME)/HiraHira $(BUILD)/site/game.json $(KICKSTART)

# The timeline of the start from the floppy at its true speed, from power-on: the lines HH of
# hirahira-amiga/src/trace.rs, from the emulator's console, for TIMELINE_SECONDS emulated seconds.
# Nobody plays: it ends at the title screen with the first season read. On a real A1200, HiraHira LOG
# sends the same lines to the serial port at 9600 baud.
TIMELINE_SECONDS ?= 60
timeline: adf
	"$(COPPERLINE)" $(KICKSTART) $(BUILD)/hirahira.adf --config $(MACHINE) --noaudio \
		--benchmark-until $(TIMELINE_SECONDS) 2>&1 | grep -o 'HH [0-9].*'

clean:
	rm -rf $(BUILD)
