# 24. Amiga 1200: Rust con le chiamate di sistema, 320×256 a 256 colori, Copperline

## Stato

Accettata il 15 dicembre 2026 per il passo 2 del piano `porting-amiga.md`: toolchain e "hello AGA", provati in Copperline con la ROM AROS. La prova di Rust su m68k è fallita per errori del backend m68k di LLVM; ripetuta con quattro correzioni nostre al backend, è riuscita (piano, sezione 8). Rivista lo stesso giorno: l'utente ha scelto tutto in Rust, l'opzione (c) del piano, e la prima versione giocabile è in `amiga/hirahira-amiga`. Il C resta la via d'uscita. Rivista ancora lo stesso giorno per gli sprite dell'hardware e la palette con il loro banco, e poi per lo sboccio con la palette e i petali. Estende gli ADR 0002, 0003 e 0006.

## Contesto

HiraHira deve girare su un Amiga 1200 espanso, con le stesse partite delle altre piattaforme: stesso seme e stessi pulsanti danno lo stesso campo (ADR 0003). Servono:

- un linguaggio e un compilatore per il 68030, che producano eseguibili Hunk di AmigaOS;
- un modo di usare il chipset AGA che resti pulito verso il sistema;
- una risoluzione e una palette che reggano i dipinti del giardino;
- un emulatore per le prove di ogni giorno sul Mac e per la CI.

Il gioco Rust usa wgpu, winit e cpal, che non esistono per AmigaOS. Il core invece è `no_std`, senza allocazioni e senza dipendenze, e potrebbe compilare per m68k.

## Decisione

### Linguaggio e compilatore

**Dal 15 dicembre 2026, Rust.** Il gioco è un crate `no_std` fuori dal workspace, `amiga/hirahira-amiga`, che usa `hirahira_core` e `hirahira_garden` così come sono, per `m68k-unknown-none-elf`:

- rustc nightly con `-C save-temps` lascia il bitcode dopo la LTO; lo compila il nostro llc, l'LLVM del nightly con sette patch al backend m68k (`amiga/llvm-patches/`), con il modello di codice "large"; ld di GNU binutils e vlink fanno l'eseguibile Hunk;
- le librerie di AmigaOS si chiamano con binding scritti a mano, base della libreria più LVO, attraverso una funzione in assembler GNU (`src/call.s`). Niente libnix: `_start` è nostro;
- gli asset entrano nell'eseguibile: un solo file, niente codice per leggere dal disco, e il cambio di stagione non aspetta il floppy (piano, sezione 5);
- il cancello è l'impronta della partita di riferimento in Copperline, `8007f19c`, dalla prova (`make rust-probe-patched`) e dal gioco (`make game-demo`);
- se il backend sbagliasse in un modo che non si può aggirare né correggere, si torna al C descritto qui sotto.

Fino al 15 dicembre 2026, e come via d'uscita:

- **C99** con le estensioni GNU che servono agli header dell'NDK (`-std=gnu99`), compilato da **amiga-gcc di bebbo** (Stefan Franke). Si usa la build di AmigaPorts con GCC 16.2, impacchettata da Stefan Reinauer nell'immagine `docker.io/stefanreinauer/amiga-gcc:gcc-v16.2-20261201`, **fissata per digest** nel `Makefile`. L'immagine contiene anche:
  - vasm e vlink di Volker Barthelmann e Frank Wille;
  - l'NDK 3.2 e libnix;
  - gli amitools, utili al passo 8 per i dischi.
- L'immagine esiste **solo per amd64**. Sul Mac gira emulata da podman o docker, e per compilare C basta.
- `make amiga`, nella cartella `amiga/`, lancia il container con docker o podman. In CI compila nello stesso container.
- Si compila per il 68020, come l'A1200 di serie, e si ottimizza per il 68030 (`-m68020 -mtune=68030`). Si usa libnix, senza ixemul.
- **Rust no, per ora** (superato: sopra). La prova di fattibilità del passo 2 ha compilato `hirahira_core` così com'è per `m68k-unknown-none-elf`, con il nightly del 13 dicembre 2026 e LLVM 23.1.7. Ne è uscito un eseguibile Hunk di 10 KB che parte e finisce, ma gioca una partita diversa: l'impronta è `367c0065` invece di `8007f19c`. Il backend m68k produce codice sbagliato in due punti, descritti nel piano, sezione 8: una `move.l` che cambia i flag tra un confronto e il salto, e una costante `0xFFFF` caricata con `movea.w`, che la estende con il segno. Non si aggira nel nostro codice: capita in qualunque `select`. `make rust-probe` ripete la prova, ed è il cancello per tornare a Rust.
- **La prova con il nostro llc.** Bisecando ancora sono usciti altri due errori: `divu.l` e `divs.l` codificati male, e l'indice perso negli indirizzi sulla pila. Corretti tutti e quattro con patch locali in `amiga/llvm-patches/`, che non si propongono a LLVM, l'llc del nightly con il solo target M68k compila il bitcode di rustc, e la partita dà `8007f19c` con ogni `opt-level` provato (`make rust-probe-patched`). La raccomandazione del piano è passare a tutto in Rust, con llc in CI; finché l'utente non decide, vale quanto sopra.

### Il sistema operativo

- **Solo chiamate di sistema.** Schermo Intuition con `OpenScreenTags`, palette con `SA_Colors32` e `LoadRGB32`, disegno con le funzioni di graphics.library, input da IDCMP. Il multitasking resta acceso, l'uscita è pulita per costruzione e non serve WHDLoad.
- Il fuoco del joystick si legge con `ReadJoyPort` di lowlevel.library, se c'è. Altrimenti si legge, senza scriverlo, il bit del fuoco della porta A del CIA-A.
- Prima di aprire lo schermo, se il chipset non è in modo AGA, si chiama `SetChipRev(SETCHIPREV_BEST)`, la funzione pubblica che C:SetPatch chiama all'avvio. Serve con la ROM AROS avviata senza disco di sistema: lì il chipset resta in modo ECS, e uno schermo da 6 a 8 bitplane appare nero.
- Si chiede al database dei modi video se `PAL_MONITOR_ID | LORES_KEY` arriva a 8 bitplane, invece di guardare il chipset. Così un giorno basterà chiedere un modo RTG.

### Lo schermo

- **320×256 PAL lowres, 8 bitplane, 50 Hz.** Il dipinto riempie lo schermo: un pixel PAL lowres è largo 16/15 della sua altezza, quindi 320×256 è un 4:3, e del dipinto 16:9 si tiene la parte centrale in 4:3, tutta l'altezza. Si può spostare il taglio o dare un dipinto già in 4:3 (`assets/build/amiga/README.md`). Correzione del 15 dicembre 2026: prima il 16:9 stava intero in 320×192, tra due bande nere.
- **Le celle sono di 20×20 pixel**, quindi il campo di 6×12 celle visibili è di 120×240 pixel, con 8 righe sopra e sotto, e il pannello sta a destra. Correzione del 15 dicembre 2026, scelta dell'utente insieme al dipinto a tutto schermo: per qualche ora le celle sono state di 16×16, con il campo alto quanto il 16:9 tra le bande.
- **Il kakejiku, l'ema e il velo sotto il campo sono nel dipinto**: li dipinge `hirahira-assets` nei colori fissi, prima della riduzione del dipinto a 160 colori, e al gioco non costano nulla. Solo i quattro colori della stagione, la seta e il cordino, cambiano con il dipinto: il gioco li fonde al cambio di stagione.
- **I fiori** hanno un contorno di un pixel nel tono più scuro della loro famiglia di colore, dalla palette fissa, solo a destra e sotto come un'ombra, che li stacca dai dipinti dello stesso colore. Dove le forme del catalogo sono troppo fini, i modelli dell'Amiga usano rig semplificati: il gioco su macOS e nel browser non cambia.
- **Palette di 256 colori a 24 bit:** i 64 fissi, per fiori e interfaccia, negli indici 0–63; i 160 del dipinto della stagione in 64–223; i 16 del gioco in 224–239, il banco degli sprite pari, con i sette colori riservati dello sboccio, il puntatore e i petali; i 16 del banco della coppia in 240–255, degli sprite dispari e uniti. Correzioni del 15 dicembre 2026: prima il dipinto ne aveva 192, fino al 255, poi 176 con gli sprite. Il dipinto si riduce e si porta a 160 colori con la diffusione dell'errore di Floyd e Steinberg. Il convertitore provvisorio del passo 2 è `amiga/tools/background.py`; dal passo 3 l'esportatore è `hirahira-assets amiga`, e gli indici sono in `assets/build/amiga/README.md`.

### Gli sprite dell'hardware

Dal 15 dicembre 2026 ciò che si muove sopra il campo va sugli sprite dell'AGA, larghi 64 pixel: la coppia che cade sui canali 2 e 3 uniti, a 15 colori; i quadrati di atterraggio sul canale 5, da solo, nei posti 9 e 10 del banco della coppia, dove si mettono i toni chiari dei due fiori; i petali dello sboccio sui canali 4 e 6, da soli, con tre colori ciascuno nel banco del gioco. Il canale 0 resta al puntatore di Intuition, vuoto; 1 e 7 restano liberi, perché da soli leggerebbero i colori della coppia. I fiori posati restano nel campo composto dalla CPU. Lo sboccio non usa sprite: le celle del gruppo si ridisegnano una volta in sette colori riservati, e l'animazione, il lampo e la dissolvenza nel velo, è solo palette.

- **Con il sistema:** `GetSprite` e `FreeSprite` per i canali; la larghezza di 64 la mette Intuition, perché il puntatore vuoto è un oggetto di `pointerclass` largo 64; `VideoControl` per il banco dei colori; una `UCopList` sul ViewPort per puntare i canali alle catene.
- **A mano, perché con la ROM AROS le funzioni non reggono:** le catene di dati degli sprite, con le parole di controllo, le scrive il gioco nella sua Chip RAM, invece di `AllocSpriteDataA` e `ChangeExtSpriteA`; il banco dei colori lo mette anche un `CMOVE` di `BPLCON4` nella `UCopList`; la posizione dello schermo per gli sprite è misurata. Niente presa del chipset: si scrive solo nella Chip RAM nostra e nella `UCopList`, che il sistema fonde nelle sue liste del copper.
- **I colori:** `BPLCON4` dà ai canali pari il banco da 224 e ai dispari quello da 240. A ogni coppia nuova si scelgono 15 colori tra i 64 fissi, quelli dei due fiori, fondendo i meno usati nei più vicini, e si caricano con `LoadRGB32` da 240; i colori dello sboccio e dei petali si caricano da 224 quando cambiano.
- **Se manca qualcosa,** `pointerclass` o un canale, la coppia e le sagome tornano nel campo composto.

Il piano, sezione 4, descrive il perché di ogni passo e le misure.

### Emulatori

- **Copperline** è l'emulatore principale:
  - è scritto in Rust, con licenza GPL-3.0-or-later, ed è attivo: la 1.4.0 è del 12 dicembre 2026;
  - emula OCS, ECS e AGA al colour clock, l'A1200 con 030 e la RAM dell'acceleratrice;
  - parte con la ROM AROS inclusa, senza file da procurarsi;
  - `--run` avvia un eseguibile dalla cartella della build, e senza finestra (`--exit-on-return`, `--expect-screenshot`, `--native-screenshots`) dà alla CI il codice di uscita del programma e il confronto dello schermo pixel per pixel. Lo schermo catturato sul Mac e su Linux è identico.
  - `amiga/a1200.toml` descrive la macchina di riferimento.
- **WinUAE** resta il secondo riferimento per l'accuratezza. Dalla 6.1.0 dell'8 dicembre 2026 c'è anche un'applicazione nativa per macOS su Apple Silicon, nella release di `reinauer/WinUAE`.
- **Un A1200 vero** per la prova finale, al passo 8.
- Scartati:
  - Amiberry, la prima scelta del piano: gira su macOS (su questo Mac c'è la 8.3.0), ma Copperline dà in più la prova senza finestra, con il codice di uscita e il confronto dello schermo, che usiamo in CI;
  - FS-UAE, che è attivo, con la 3.2.35 stabile e la 5.0 in prova, ma non aggiunge niente a Copperline e WinUAE;
  - vAmiga, che emula A500, A1000 e A2000 con OCS ed ECS, senza AGA.

## Licenze

La base di codice Amiga è separata dal gioco Rust, ma vale lo stesso principio dell'ADR 0006: nell'eseguibile entrano solo codice nostro e librerie che permettono un programma proprietario. Gli strumenti di build possono avere altre licenze, purché non finiscano nel programma.

| Componente | Licenza | Dove sta | Conseguenza |
| --- | --- | --- | --- |
| GCC, binutils | GPL-3.0; libgcc con la GCC Runtime Library Exception | nell'immagine | il compilatore non contagia il programma; l'eccezione copre libgcc collegata |
| libnix | pubblico dominio | collegata nell'eseguibile | nessun obbligo |
| NDK 3.2 di Hyperion | proprietaria, distribuibile liberamente per sviluppare | header e stub, nell'immagine | gli header servono a compilare; non si ridistribuisce l'NDK |
| vasm, vlink | licenza degli autori, novembre 2026: uso libero, anche commerciale; vietato distribuire versioni modificate e usarli per addestrare modelli di apprendimento automatico | nell'immagine | gli eseguibili prodotti sono nostri. I sorgenti non sono più scaricabili dal sito degli autori: li prendiamo solo dall'immagine |
| ptplayer di Frank Wille | pubblico dominio | non ancora usato | si può includere nell'eseguibile senza obblighi |
| Pillow | HPND | solo nel convertitore provvisorio | strumento di build |
| Copperline | GPL-3.0-or-later | sul Mac e in CI | strumento. Se un giorno il sito incorporerà il lettore web di Copperline, la pagina dovrà portare la licenza e il link ai sorgenti; il gioco resta un programma separato che l'emulatore carica |
| ROM AROS | AROS Public License 1.1 | dentro Copperline | per le prove e per un eventuale lettore web; le Kickstart vere non si possono ridistribuire |
| WinUAE | GPL-2.0 | strumento | — |
| Rust nightly, Debian | MIT/Apache, varie | immagine della prova di Rust | strumenti di build |

## Alternative scartate

- **Rust per tutto il codice Amiga.** Non c'è un target AmigaOS. `m68k-unknown-none-elf` è tier 3, chiede il nightly e `-Z build-std`, e oggi sbaglia il codice (sopra). Il formato Hunk va prodotto a mano: vlink converte da ELF, ma il backend indirizza `.rodata` con offset relativi al PC a 16 bit, quindi codice e costanti devono stare nello stesso hunk.
- **Core Rust collegato al C come libreria statica.** È l'opzione più attraente, perché il determinismo verrebbe per costruzione. Ma oltre all'errore del backend il collegamento misto non è risolto: ld di bebbo va in crash con l'archivio ELF di rustc, e vlink rifiuta alcuni oggetti Hunk di libnix e libgcc dell'immagine.
- **Programmare direttamente il chipset**, con presa del sistema, copperlist e blitter nostri. Sarebbe più veloce, ma serve più assembler, l'uscita va scritta a mano e il gioco non girerebbe su AROS, sulle schede RTG o con WHDLoad assente. Resta la via di fuga per i punti caldi, al passo 4, se le chiamate di sistema non reggono i 50 fotogrammi al secondo.
- **640×512 interlacciato, o HAM8.** L'interlacciato tremola; HAM8 non si combina con il disegno a celle e la palette fissa dei fiori.

## Conseguenze

- Con Rust il core non si riscrive: è lo stesso delle altre piattaforme, e l'impronta in Copperline controlla il compilatore m68k. Il nostro llc va in CI (passo 1 corretto), e le patch si riapplicano a ogni nuovo nightly.
- Con 8 bitplane il blitter non basta a ridisegnare il campo a ogni fotogramma: il gioco compone le celle con la CPU, sempre senza prendere il sistema (piano, sezione 4).
- Prima della scelta di Rust: il core andava riscritto in C, solo interi, e una prova di identità con le tracce del core Rust lo teneva uguale.
- La CI ha un job `amiga`: compila nell'immagine fissata e prova l'eseguibile in Copperline con la ROM AROS.
- Per giocare con la Kickstart vera serve una ROM comprata, per esempio con Amiga Forever di Cloanto. Il file non va nel repository.
- Se il backend m68k di LLVM viene corretto, `make rust-probe` lo dirà, e il passo 1 può tornare al core Rust come libreria.
- Con le nostre patch il backend è già corretto per il core: se l'utente sceglie Rust, il nostro llc entra nella CI e le patch vanno riapplicate a ogni nuovo nightly.
