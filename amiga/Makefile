# HiraHira per Amiga 1200 AGA (ADR 0024, piano docs/plans/porting-amiga.md).
#
#   make amiga    compila build/hello, un eseguibile Hunk, nel container del compilatore
#   make run      lo avvia in Copperline, sull'A1200 con 030 di a1200.toml
#   make check    lo avvia in Copperline senza finestra, con la ROM AROS: confronta lo schermo
#                 pixel per pixel con hello/garden-spring.png, preme spazio e controlla che il
#                 programma esca con 0. Se non esce, alla fine c'è build/timeout.png
#   make rust-probe  la prova di Rust: il core compilato per il 68030 gioca la partita di
#                 riferimento in Copperline; esce con 0 solo se l'impronta è quella del Mac
#   make rust-probe-patched  la stessa prova, con il nostro llc corretto (llvm-patches/)
#   make game     compila il gioco, build/game/HiraHira, tutto in Rust con il nostro llc
#   make game-run lo avvia in Copperline; GAME_ARGS=DEMO lo fa giocare da solo, e con
#                 GAME_ARGS="DEMO WINTER" comincia in inverno (o SPRING, SUMMER, AUTUMN)
#   make game-demo  senza finestra: la dimostrazione gioca la partita di riferimento e il gioco
#                 esce con 0 solo se l'impronta è quella del Mac
#   make adf      il disco avviabile build/hirahira.adf, con il gioco nella Startup-Sequence
#   make clean    toglie build/
#
# Fuori dal container `make amiga` lancia docker o podman con l'immagine fissata per digest e,
# dentro, rilancia se stesso. In CI il job gira già nell'immagine, e compila direttamente.

# amiga-gcc di bebbo (Stefan Franke), GCC 16.2, nella build di AmigaPorts impacchettata da
# Stefan Reinauer: con vasm, vlink, l'NDK 3.2 e gli amitools. Solo linux/amd64.
IMAGE := docker.io/stefanreinauer/amiga-gcc:gcc-v16.2-20261201@sha256:865f6c777afee2047d99f5b590034ff36c350c54bf4db1318add1aad452344b6

BUILD := build
CC := m68k-amigaos-gcc
VASM := vasmm68k_mot

# C99 con le estensioni GNU che servono agli header dell'NDK; 68020 come l'A1200 di serie,
# ottimizzato per il 68030 della macchina di riferimento. libnix, senza ixemul.
CFLAGS := -std=gnu99 -Os -m68020 -mtune=68030 -Wall -Wextra -Werror -noixemul
LDFLAGS := -noixemul
VASMFLAGS := -quiet -Fhunk -m68020 -I hello

CONTAINER ?= $(shell command -v docker 2>/dev/null || command -v podman 2>/dev/null)
# Con docker i file scritti nel volume sarebbero di root: si entra con l'utente di chi compila.
# podman senza root lo fa già da sé.
CONTAINER_USER := $(if $(findstring docker,$(notdir $(CONTAINER))),--user $(shell id -u):$(shell id -g))
COPPERLINE ?= $(shell command -v copperline 2>/dev/null || echo /Applications/Copperline.app/Contents/MacOS/copperline)
# La Kickstart per Copperline: vuota, parte la ROM AROS inclusa; altrimenti il percorso di una
# Kickstart 3.1 o 3.2 per A1200, che arriva solo dall'ambiente (KICKSTART=... make game-demo).
# La ROM è coperta da copyright e il suo percorso è personale: né l'una né l'altro vanno nel
# repository. La Kickstart 3.1 è il riferimento delle misure, AROS deve continuare a bastare.
KICKSTART ?=

.PHONY: amiga run check rust-probe rust-probe-patched game game-run game-demo adf clean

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
	@test -n "$(CONTAINER)" || { echo "serve docker o podman (README, sezione Amiga)"; exit 1; }
	$(CONTAINER) run --rm --platform linux/amd64 $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work \
		$(IMAGE) make amiga

endif

run: amiga
	"$(COPPERLINE)" $(KICKSTART) --config a1200.toml --run $(BUILD)/hello

check: amiga
	"$(COPPERLINE)" $(KICKSTART) --config a1200.toml --noaudio --native-screenshots --run $(BUILD)/hello \
		--expect-screenshot 25 hello/garden-spring.png --press-after 26 space \
		--screenshot-after 60 $(BUILD)/timeout.png --exit-on-return

# La prova di Rust (passo 2 del piano). rustc gira nativo in un'immagine nostra, arm64 o amd64:
# l'immagine amiga-gcc esiste solo per amd64, e sul Mac rustc emulato da qemu va in crash.
# ld di binutils raccoglie gli oggetti ELF in uno solo, con codice e costanti nella stessa
# sezione (rust-probe/one-hunk.ld); vlink, dall'immagine amiga-gcc, ne fa un eseguibile Hunk.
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

# La stessa prova con il backend m68k corretto da noi (llvm-patches/README.md). rustc, nativo
# sull'host dove si è costruito llc, compila con -C save-temps: ne restano il bitcode del modulo
# dopo la LTO e quello di compiler_builtins, che dalla LTO resta fuori. Li compila il nostro llc,
# con le opzioni che rustc dà al suo LLVM; poi ld e vlink nei container, come sopra.
# RUST_OPT_LEVEL sceglie l'opt-level del profilo release: 2 come Cargo.toml, oppure s, z, 1, 3.
LLVM_M68K ?= $(HOME)/.cache/hirahira/llvm-m68k
LLC ?= $(LLVM_M68K)/build/bin/llc
RUST_OPT_LEVEL ?= 2
# rustc: 0 -> None, 1 -> Less, 2, s e z -> Default, 3 -> Aggressive
LLC_OPT := -O$(or $(filter 0 1 3,$(RUST_OPT_LEVEL)),2)
LLC_FLAGS := $(LLC_OPT) -mcpu=M68030 -filetype=obj -relocation-model=static -function-sections \
	-data-sections -trap-unreachable -no-trap-after-noreturn
PATCHED := $(BUILD)/rust-patched

rust-probe-patched:
	@test -x "$(LLC)" || { echo "manca il nostro llc in $(LLC): llvm-patches/README.md"; exit 1; }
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

# Il gioco (passi 1 e 2 della roadmap con la decisione (c)): la stessa catena della prova, con
# in più call.s, assemblato da GNU as, e gli asset in un hunk di dati loro (hirahira-amiga/game.ld).
GAME := $(BUILD)/game
# L'opt-level del gioco: 3, come hirahira-amiga/Cargo.toml. Sull'A1200 di serie la calma salta
# un quarto di semiquadri in meno che con 2, sul 68030 non va peggio; l'eseguibile pesa 34 KB in
# più.
GAME_OPT_LEVEL ?= 3
# Il target di Cargo, uno per opt-level: llc prende il bitcode più recente, e Cargo non riscrive
# quello di un opt-level già compilato. In un target solo, tornando a un opt-level di prima, llc
# avrebbe preso senza dirlo il bitcode dell'altro.
GAME_TARGET := $(GAME)/target-o$(GAME_OPT_LEVEL)
GAME_RELEASE := $(GAME_TARGET)/$(RUST_TARGET)/release/build
# La pila: 16 KB, come chiede il gioco (hirahira-amiga/src/app.rs).
GAME_STACK := 16384
GAME_ARGS ?=
# La macchina di game-run e game-demo: l'A1200 con il 68030, o quella di serie con
# MACHINE=a1200-stock.toml.
MACHINE ?= a1200.toml
# Il processore: il 68020 dell'A1200 di serie. Lo stesso codice gira sul 68030 delle
# acceleratrici (a1200.toml), mentre quello per il 68030 non è garantito sul 68020.
GAME_CPU := M68020
# Il modello di codice "large": indirizzi assoluti a 32 bit per i dati (hirahira-amiga/game.ld).
GAME_LLC_FLAGS := $(filter-out -mcpu=% -O%,$(LLC_FLAGS)) -O$(or $(filter 0 1 3,$(GAME_OPT_LEVEL)),2) \
	-mcpu=$(GAME_CPU) -code-model=large

# Gli asset delle stagioni, accanto all'eseguibile in HiraHira.dat: per ogni stagione, in
# quest'ordine, il dipinto, la tavola dei fiori e i fiori per gli sprite (hirahira-amiga/src/assets.rs).
AMIGA_ASSETS := ../assets/build/amiga
SEASONS := spring summer autumn winter

game:
	@test -x "$(LLC)" || { echo "manca il nostro llc in $(LLC): llvm-patches/README.md"; exit 1; }
	mkdir -p $(GAME)/obj
	cd hirahira-amiga && CARGO_TARGET_DIR="$(CURDIR)/$(GAME_TARGET)" \
		CARGO_PROFILE_RELEASE_OPT_LEVEL=$(GAME_OPT_LEVEL) \
		RUSTFLAGS="-C target-cpu=$(GAME_CPU) -C save-temps" \
		cargo build --release --target $(RUST_TARGET) -Z build-std=core,compiler_builtins \
			-Z build-std-features=compiler-builtins-mem
	"$(LLC)" $(GAME_LLC_FLAGS) -o $(GAME)/obj/game.o \
		$$(ls -t $(GAME_RELEASE)/hirahira_amiga/*/out/*.rcgu.o.rcgu.bc | head -1)
	"$(LLC)" $(GAME_LLC_FLAGS) -o $(GAME)/obj/builtins.o \
		$$(ls -t $(GAME_RELEASE)/compiler_builtins/*/out/*.rcgu.bc | grep -v no-opt | head -1)
	$(CONTAINER) build -q -t $(RUST_IMAGE) rust-probe
	$(CONTAINER) run --rm $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work $(RUST_IMAGE) sh -c '\
		m68k-linux-gnu-as -m68020 -o $(GAME)/obj/call.o hirahira-amiga/src/call.s && \
		m68k-linux-gnu-ld -r -T hirahira-amiga/game.ld --gc-sections -e _start \
			-o $(GAME)/game.elf $(GAME)/obj/call.o $(GAME)/obj/game.o $(GAME)/obj/builtins.o'
	$(CONTAINER) run --rm --platform linux/amd64 $(CONTAINER_USER) -v "$(CURDIR):/work" -w /work \
		$(IMAGE) vlink -bamigahunk -Bstatic -s -o $(GAME)/HiraHira $(GAME)/game.elf
	cat $(foreach season,$(SEASONS),$(addprefix $(AMIGA_ASSETS)/,garden-$(season).hhp \
		blossoms-$(season).hhs sprites-$(season).hhb)) > $(GAME)/HiraHira.dat
	@ls -l $(GAME)/HiraHira $(GAME)/HiraHira.dat

game-run: game
	"$(COPPERLINE)" $(KICKSTART) --config $(MACHINE) --run-stack $(GAME_STACK) --run $(GAME)/HiraHira \
		$(if $(GAME_ARGS),--run-args "$(GAME_ARGS)")

game-demo: game
	"$(COPPERLINE)" $(KICKSTART) --config $(MACHINE) --noaudio --run-stack $(GAME_STACK) --run $(GAME)/HiraHira \
		--run-args DEMO --screenshot-after 420 $(GAME)/demo-timeout.png --exit-on-return

# Il disco: FFS, avviabile, con la Startup-Sequence che dà la pila e lancia il gioco. Gli
# amitools (xdftool) arrivano con uvx.
adf: game
	printf 'Stack $(GAME_STACK)\nHiraHira\n' > $(GAME)/startup-sequence
	rm -f $(BUILD)/hirahira.adf
	uvx --from amitools xdftool $(BUILD)/hirahira.adf create + format HiraHira ffs + boot install \
		+ makedir S + write $(GAME)/startup-sequence S/Startup-Sequence + write $(GAME)/HiraHira HiraHira \
		+ write $(GAME)/HiraHira.dat HiraHira.dat
	@ls -l $(BUILD)/hirahira.adf

clean:
	rm -rf $(BUILD)
