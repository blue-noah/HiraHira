# HiraHira

An arcade falling-block puzzle game with matching blossoms and chain combos.

Il design è nel documento di design; le decisioni architetturali in [`docs/adr`](docs/adr/README.md).

## Struttura

| Percorso | Contenuto |
| --- | --- |
| `crates/hirahira_core` | le regole: deterministiche, `no_std`, senza dipendenze né allocazioni |
| `crates/hirahira_garden` | il catalogo dei fiori: arene, stagioni, fiori e i loro rig, con le regole di leggibilità come test; `no_std` |
| `crates/hirahira_game` | l'applicazione: sessione a 60 tick al secondo, scena, animazioni e riconoscimento dei gesti touch |
| `crates/hirahira_render` | il disegno con wgpu: disposizione, pose dei petali e sagome dei rig, tassellatore, pennellate, sfondi che arrivano e decodifica QOI per macOS |
| `crates/hirahira_audio` | l'audio: musica generativa ed effetti sintetizzati, uscita con cpal |
| `crates/hirahira` | l'app per macOS e browser con winit: composition root, tastiera, mouse, tocchi, piattaforme |
| `crates/hirahira_assets` | lo strumento che prepara gli sfondi |
| `assets/art` | sfondi sorgente e tavola di concept, con il brief per rigenerarli |
| `assets/build` | sfondi pronti per il gioco: QOI per macOS, generati da `hirahira-assets`, e WebP per il browser in `web/` |
| `amiga` | la versione per Amiga 1200 AGA, in Rust: il gioco su disco ADF, le correzioni del backend m68k di LLVM, la prova di Rust e "hello AGA" (ADR 0024) |
| `docs/adr` | decisioni architetturali |

Si gioca nel browser su <https://hirahira.keepcalm.fun/play>, con WebGPU: Chrome o Edge, Safari 26 o successivi, Firefox dove WebGPU è attivo. Senza WebGPU la pagina lo spiega invece di aprire il gioco (ADR 0023). La home page <https://hirahira.keepcalm.fun> presenta il gioco in inglese. Il sito si aggiorna da solo a ogni unione in `main` (ADR 0015).

## Comandi

```sh
cargo run --release -p hirahira              # gioca su macOS
./scripts/build-web.sh && python3 -m http.server -d web/dist 8080   # gioca nel browser, in locale
cargo run --release -p hirahira_render --example snapshot -- /tmp/frames   # frame in PNG
cargo run --release -p hirahira_render --example gallery -- /tmp/tavola.png   # tutte le immagini vettoriali, grandi
cargo run --release -p hirahira_render --example catalogue -- /tmp/catalogo  # i fiori di ogni stagione, in campo e ingranditi
cargo run --release -p hirahira_render --example menu -- /tmp/menu       # il menu in ogni stagione, e con due arene di prova
cargo run --release -p hirahira_render --example season -- /tmp/stagioni    # l'onda dei cambi di stagione, otto frame per cambio
cargo run --release -p hirahira_audio --example listen -- /tmp/suoni       # 45 s per stagione in WAV
cargo test                                   # test
cargo llvm-cov --workspace --exclude hirahira --ignore-filename-regex '(gpu\.rs|speaker\.rs|/examples/)'   # copertura (100%)
cargo mutants --package hirahira_core        # mutation testing del core
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
cargo run --release -p hirahira_assets -- assets/art assets/build   # rigenera gli sfondi per macOS
./scripts/build-web-backgrounds.sh            # rigenera gli sfondi per il browser (serve magick)
uv run scripts/glyphs.py                      # rigenera le lettere del menu da EB Garamond (ADR 0021)
```

## Nel browser

`./scripts/build-web.sh` prepara in `web/dist` il gioco per il browser (ADR 0009). Servono:

- il target `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`);
- `wasm-bindgen-cli` 0.2.130, la stessa versione di `Cargo.lock` (`cargo install wasm-bindgen-cli --version 0.2.130`);
- facoltativo, `wasm-opt` di binaryen (`brew install binaryen`), che toglie circa 0,45 MB al wasm. Se manca, lo script avvisa e il pacchetto funziona lo stesso, solo più pesante. Con `HIRAHIRA_WASM_OPT=required`, come in CI, la sua mancanza è un errore.

Il profilo `web` ottimizza per il peso (`opt-level = "z"`). Il wasm pesa circa 0,55 MB, 0,21 MB con brotli: nel browser c'è solo WebGPU, senza il ripiego su WebGL 2 (ADR 0023). Il menu è scritto con EB Garamond, sotto la SIL Open Font License: la licenza sta in `assets/fonts/OFL.txt` e il pacchetto la pubblica in `licenses/EBGaramond-OFL.txt` (ADR 0021). Gli sfondi non sono nel wasm: sono WebP in `web/dist/backgrounds`, e il gioco li scarica dopo essere partito, prima quello della stagione iniziale (ADR 0017).

## Amiga

La versione per Amiga 1200 AGA con 030 è in `amiga/` (ADR 0024, piano `docs/plans/porting-amiga.md`), tutta in Rust. C'è la prima versione giocabile, `amiga/hirahira-amiga`, su disco ADF: il campo sul dipinto della stagione, con kakejiku ed ema, punteggio e prossime coppie, e il cambio di stagione; senza suono e senza menu. Si gioca con la tastiera, come sotto ma con le sole frecce per spostare, o con il joystick, dove il fuoco ruota; D accende e spegne il livello di debug, Esc esce. C'è ancora "hello AGA" del passo 2, in C. Servono:

- docker o podman: ld di GNU binutils per m68k è in un'immagine nostra, vlink e amiga-gcc di bebbo in un'immagine per amd64 fissata per digest;
- il nostro llc, con le correzioni del backend m68k di LLVM: `amiga/llvm-patches/build-llc.sh`, circa 7 minuti la prima volta (`amiga/llvm-patches/README.md`);
- Rust nightly, quello di `amiga/hirahira-amiga/rust-toolchain.toml`, con `rust-src`; uv per gli amitools del disco;
- [Copperline](https://github.com/CopperlineHQ/Copperline) per provarlo: `brew tap copperlinehq/copperline https://github.com/CopperlineHQ/Copperline`, `brew trust copperlinehq/copperline` e `brew install copperline`, oppure il `.dmg` della release. Parte con la ROM AROS inclusa; per una Kickstart vera, `rom` in `amiga/a1200.toml`.

```sh
make -C amiga amiga        # compila amiga/build/hello, un eseguibile Hunk
make -C amiga run          # lo avvia in Copperline, sull'A1200 con 030 a 50 MHz
make -C amiga check        # senza finestra: schermo uguale al dipinto, pixel per pixel, e uscita con 0
make -C amiga rust-probe   # la prova di Rust su m68k: oggi fallisce, per il backend di LLVM
make -C amiga rust-probe-patched  # la stessa prova con il nostro llc (amiga/llvm-patches): passa
make -C amiga game         # il gioco, amiga/build/game/HiraHira
make -C amiga game-run     # lo avvia in Copperline; GAME_ARGS=DEMO lo fa giocare da solo
make -C amiga game-demo    # senza finestra: il gioco gioca la partita di riferimento, esce con 0 se l'impronta torna
make -C amiga adf          # il disco avviabile amiga/build/hirahira.adf
copperline --config amiga/a1200.toml --floppy-speed 0 amiga/build/hirahira.adf   # lo avvia dal disco
uv run amiga/tools/background.py assets/art/backgrounds/garden-spring.jpeg \
    amiga/hello/garden-spring.bin amiga/hello/garden-spring.png   # rigenera il dipinto a 192 colori
```

## Comandi di gioco

| Azione | Tasti |
| --- | --- |
| Spostare | ← → oppure A D |
| Girare in senso orario | ↑, X oppure W |
| Girare in senso antiorario | Z oppure Q |
| Scendere più veloce | ↓ oppure S |
| Aprire il menu, mettendo in pausa | Esc |
| Togliere o rimettere l'audio | M |
| Mettere in pausa o riprendere | P |

## Il menu

Il gioco si apre sul menu, un rotolo appeso. La partita comincia nella stagione vera di oggi nel luogo dell'arena: a dicembre il giardino giapponese è in inverno (ADR 0022). Ogni riga ha il nome e il valore scritti in inglese, e sotto un'immagine. La riga scelta ha le parole piene, il fiorellino sul margine e i segni ‹ › attorno al valore; le altre sono sbiadite.

| Riga | Valori | Che cosa mostra |
| --- | --- | --- |
| Blossoms: i fiori in gioco | da 2 a 6 | i sei fiori della stagione: aperti quelli in gioco, chiusi a bocciolo gli altri |
| Pace: la velocità | Breeze, Gentle, Steady, Brisk, Storm | un petalo che cade lungo una colonna, più o meno in fretta, e da 1 a 5 foglie |
| Garden: l'arena, solo quando ce n'è più di una | il nome del luogo | un atlante a punti: i continenti a puntini, un punto per arena, un fiorellino su quella scelta |
| Ambience: i suoni d'ambiente | On, Off | un uccellino sul ramo, che si addormenta quando sono spenti |
| Sound: tutto l'audio, come M | On, Off | |
| Play | | una coppia di fiori che scende |

| Nel menu | Tasti |
| --- | --- |
| Scegliere la riga | ↑ ↓ oppure W S |
| Cambiare la scelta | ← → oppure A D; su Garden, l'arena più vicina a ovest o a est |
| Giocare, dalla riga Play | Invio oppure spazio |
| Accendere o spegnere, sulle righe Ambience e Sound | Invio oppure spazio |
| Tornare alla partita | Esc |
| Togliere o rimettere l'audio | M |

Con il mouse, su macOS e nel browser, il passaggio su una riga la sceglie e il clic fa ciò che fa un tocco nello stesso punto, come qui sotto. In partita il mouse non fa niente.

Le scelte si ricordano subito e tornano alla partita successiva (ADR 0013). Se cambiano i fiori, la velocità o l'arena, all'uscita dal menu comincia una partita nuova; altrimenti la partita riprende.

Su uno schermo touch, come un iPhone, si gioca con gesti relativi su tutto lo schermo, senza pulsanti disegnati (ADR 0019):

| Azione | Gesto |
| --- | --- |
| Spostare | trascinare in orizzontale: una colonna per ogni cella percorsa dal dito |
| Girare in senso orario | toccare in qualunque punto |
| Girare in senso antiorario | toccare con due dita |
| Scendere più veloce | trascinare in basso e tenere, finché il dito non si alza |
| Pausa | automatica quando la pagina va in background; un tocco la toglie |
| Aprire il menu, mettendo in pausa | tenere un dito fermo per un attimo |

Nel menu si tocca direttamente la scelta (ADR 0020): i segni ‹ › cambiano il valore, il valore di Ambience o Sound li accende o li spegne, un fiore diventa l'ultimo in gioco, una foglia dà la sua velocità, l'uccellino si sveglia o si addormenta, un punto dell'atlante sceglie la sua arena, Play o la sua coppia avviano.

Con il telefono in verticale la tavoletta sta sopra il campo, e il rotolo pende da lei.

## License

Proprietary. All rights reserved. See [LICENSE](LICENSE).
