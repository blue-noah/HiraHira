# 24. Amiga 1200: Rust con le chiamate di sistema, 640×512 interlacciato a 64 colori con il copper, Copperline

## Stato

Accettata il 15 dicembre 2026 per il passo 2 del piano `porting-amiga.md`: toolchain e "hello AGA", provati in Copperline con la ROM AROS. La prova di Rust su m68k è fallita per errori del backend m68k di LLVM; ripetuta con quattro correzioni nostre al backend, è riuscita (piano, sezione 8). Rivista lo stesso giorno: l'utente ha scelto tutto in Rust, l'opzione (c) del piano, e la prima versione giocabile è in `amiga/hirahira-amiga`. Il C resta la via d'uscita. Rivista ancora lo stesso giorno per gli sprite dell'hardware e la palette con il loro banco, e poi per lo sboccio con la palette e i petali. Rivista ancora, sul ramo `feat/amiga-hires`, per la scelta dell'utente dello schermo 640×512 PAL hires interlacciato a 64 colori, con il copper che ricarica a bande i colori del dipinto, i dipinti chunky compressi e gli sprite hires interlacciati: il lowres a 256 colori non è più un obiettivo e resta sul ramo `feat/amiga-bloom`. Rivista, sullo stesso ramo, per i bitplane interleaved e il blitter che disegna il campo e l'ema, approvati dall'utente. Rivista infine il 16 dicembre 2026: il riferimento delle misure è una Kickstart 3.1 vera, la ROM AROS deve continuare a bastare, e il gioco cambia buffer da sé nelle liste del copper del sistema, senza `ChangeScreenBuffer`; il playfield resta singolo. Rivista lo stesso giorno per i quadrati di atterraggio, che l'utente ha voluto nel campo disegnati dal blitter, liberando gli sprite 1 e 7, per `FMODE` con la Kickstart, e per i banchi di colore per fiore. Estende gli ADR 0002, 0003 e 0006.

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
- gli asset stanno su disco, in `HiraHira.dat` accanto all'eseguibile, e si leggono una stagione alla volta, la prossima mentre si gioca (dal 16 dicembre 2026; prima entravano nell'eseguibile, che sull'A1200 di serie sta in Chip RAM, e con la ROM AROS lasciavano 21 KB liberi con lo schermo aperto: piano, sezione 5);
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

Scelta dell'utente del 15 dicembre 2026, che sostituisce il 320×256 lowres a 256 colori (rimasto sul ramo `feat/amiga-bloom`, non più un obiettivo):

- **640×512 PAL hires interlacciato, 6 bitplane, 50 semiquadri al secondo.** Il pixel è largo 16/15 della sua altezza come nel lowres, e il dipinto riempie lo schermo tagliato in 4:3. Correzioni precedenti: 320×192 tra due bande nere, poi 320×256.
- **Le celle sono larghe 48 pixel e alte 40, i fiori di 40×40:** il campo di 6×12 celle è di 288×480, da (128, 16), e ogni fiore sta 4 pixel dentro la sua cella; l'ema è di 140×188 da x = 442. Prima le celle erano di 40×40 e il campo di 240×480: con 48 pixel tra due fiori vicini restano almeno 9 pixel vuoti, dove il copper può cambiare il banco degli sprite a metà riga, e una riga di cella sono tre parole intere, che il blitter copia senza maschere. La disposizione è in `crates/hirahira_assets/src/amiga/layout.rs`, condiviso da strumento e gioco.
- **Il kakejiku, l'ema e il velo sotto il campo sono nel dipinto,** come prima.
- **I fiori** hanno un contorno di 2 pixel, il lato in ombra, a destra e sotto.
- **64 colori a 24 bit, e il copper:** 0–2 inchiostro e carta; 3–23 i 21 colori dei fiori della stagione; 24–31 lo sboccio; 32–47 il gruppo A e 48–63 il gruppo B del dipinto. Lo schermo è diviso in 16 bande di 32 righe; il dipinto ha 17 serie di 16 colori, e una `UCopList` ricarica un gruppo mentre si mostra l'altro: alla banda *k* si carica la serie *k* + 1 nel gruppo che la banda dopo userà, in 4 righe. I colori a 24 bit passano da `BPLCON3`: prima il banco e le metà alte, poi `LOCT` e le metà basse. Il convertitore sceglie ogni serie per le due bande in cui vive, con un k-means a gruppi, e retina con Floyd e Steinberg a metà forza in Oklab, tra i colori validi riga per riga; nelle 4 righe di ricarica il gruppo che cambia non si usa (`crates/hirahira_assets/src/amiga/copper.rs`).
- **Il copper con la ROM AROS:** la `UCopList` contiene solo un salto (`COP2LC` e `COPJMP2`) verso una di due liste del copper nostre, in Chip RAM. AROS ricopia la `UCopList` nella coda della lista del copper della BitMap, che ha posto per circa 570 istruzioni: le 723 del programma la sfondavano e corrompevano la memoria. Le liste sono due perché i colori cambiano senza strappi: si scrive quella che non si vede e il salto va lì con il buffer dopo. Così una dissolvenza agisce su tutti i 64 colori e su tutte le bande insieme, e nessuna banda resta a metà.
- **I dipinti** sono chunky, un byte per pixel, compressi con un LZ nostro a byte e nibble (`crates/hirahira_assets/src/amiga/pack.rs`, decodificatore `no_std` in `amiga/hirahira-amiga/src/unpack.rs`): al cambio di stagione si decomprimono riga per riga in un anello di 64 KB, ogni riga si converte a piani con un c2p a fusioni (`planar.rs`) nel buffer nascosto, e il blitter copia il dipinto nell'altro buffer, e a piani nella Chip RAM del gioco le parti sotto il campo e sotto l'ema; in chunky resta solo la parte sotto il pannello di debug. Anche le tavole dei fiori e le cifre sono chunky compresse. Tutto sta in un ADF da 880 KB.
- **Il gioco si compila per il 68020** (`target-cpu=M68020`), e gira sull'A1200 di serie, 68EC020 a 14 MHz con 2 MB di sola Chip RAM: lì le ottimizzazioni si misurano e si decidono, con il profilo `amiga/a1200-stock.toml` di Copperline accanto a `a1200.toml`. Sull'A1200 di serie, dopo il gioco e lo schermo, restano circa 54 KB di Chip RAM con la ROM AROS e 244 KB con la Kickstart 3.1 (dal 16 dicembre 2026, con i banchi per fiore nell'eseguibile: erano 83 e 273).
- **I bitplane sono interleaved** (`SA_Interleaved`): in una riga i 6 piani stanno uno dopo l'altro, e il sistema scrive il modulo nella lista del copper. Il c2p, l'esportatore e la decompressione non cambiano.
- **Il campo e l'ema li disegna il blitter**, con le chiamate di sistema: una cella si copia dal buffer mostrato, o si rifà dal dipinto sotto il campo con un blit con la maschera per fiore, su tutti i 6 piani insieme; lo stesso per le due parti dell'ema e le cifre. I blit di un fotogramma vanno al sistema in una coda con un solo `QBlit`; la routine del nodo li fa partire uno dopo l'altro nell'interrupt del blitter, la CPU intanto prepara colori e sprite, e aspetta il segnale della fine solo prima di cambiare buffer. `BLTPRI` resta spento: sull'A1200 di serie in Copperline non accorcia l'attesa e rallenta la CPU.
- **Il cambio di buffer senza `ChangeScreenBuffer`.** Con la ROM AROS costava circa 3 ms a semiquadro sul 68030 e 10 sull'A1200 di serie; con la Kickstart 3.1 non ricopiava la `UCopList` nelle liste del sistema, e il salto alla lista con i colori nuovi non arrivava sullo schermo. Il gioco cerca, nelle liste del semiquadro lungo e del corto dove cominciano le istruzioni del suo ViewPort (`CopLStart` e `CopSStart` della `DspIns`, riempite da tutte e due le ROM), i `MOVE` dei puntatori dei bitplane e del salto, e ne riscrive i valori: ogni lista tiene la sua riga, quindi la parità è giusta anche quando un giro salta un semiquadro. Scrive dopo la coda dei blit e fuori dalle righe in cui il copper li legge, e se il sistema rifà le liste ritrova i posti. Non nella nostra lista: il copper ci arriva troppo tardi, alla prima riga dello schermo, per scrivere dodici puntatori prima che i bitplane comincino a leggere. Il secondo buffer lo dà ancora `AllocScreenBuffer`.

### Gli sprite dell'hardware

Gli sprite sono hires (`SPRES`), larghi 64 pixel, e lo schermo è interlacciato: ogni catena di dati si prepara per il semiquadro che viene, con le righe pari o dispari dell'immagine, e il gioco legge la parità da `VPOSR`. Il core resta a 60 tick al secondo, 6 tick ogni 5 semiquadri; il campo cambia a 25 Hz, una volta ogni due semiquadri, gli sprite a ogni semiquadro. La coppia si sposta di mezzo pixel hires in orizzontale, 35 ns con il bit `SH0` di `SPRxCTL`, e di una riga dello schermo, mezza riga del semiquadro, in verticale.

| Canale | Banco | Cosa |
| --- | --- | --- |
| 0 | pari, 225–227 | il puntatore di Intuition, vuoto |
| 2 e 3, 4 e 5, uniti | dispari, 241–255 | la coppia che cade, larga 80 pixel: due strisce unite di 64, 128 pixel in tutto |
| 1 e 7 | dispari | liberi, per i banchi di colore per fiore e uno strato in più |
| 6 | pari, 237–239 | i petali dello sboccio |

**I banchi per fiore** (16 dicembre 2026): ogni fiore della stagione, i sei posti e la brina, ha un banco suo di 15 colori a 24 bit, scelto dall'esportatore sulle celle a pieno colore (`sprites-<stagione>.hhb`, `crates/hirahira_assets/src/amiga/banks.rs`), con i fotogrammi già nei quattro piani degli sprite uniti. Il copper carica i 7 banchi nei colori 64–175 dopo il campo, una volta per semiquadro, e la coppia punta `BPLCON4` (`OSPRM`) al banco del suo fiore. Se i due fiori sono diversi, il copper cambia `BPLCON4` riga per riga: alla prima riga del fiore di sotto, e sulle righe che hanno tutti e due i fiori nel vuoto tra loro, su un punto della griglia di 8 pixel hires ad almeno un pixel da tutti e due, poi torna al banco del fiore di sinistra all'inizio della riga dopo (`sprites::plan`); il banco nuovo si vede dal pixel `4 × at − 248` di un'attesa al colour clock `at`, misurato in Copperline con la cattura VCD dei registri. L'esportatore salva il primo e l'ultimo pixel disegnato di ogni riga di ogni fotogramma. I cambi stanno in blocchi fuori dalla lista, in una Chip RAM a parte in una sola pagina di 64 KB: a ogni posto della lista (l'inizio di ogni fascia) un salto con `COP2LC`/`COPJMP2` va al blocco o al ritorno, e il gioco riscrive solo la metà bassa dell'indirizzo; i blocchi si scrivono prima del vertical blank, nell'area che il copper non legge, e se le catene degli sprite arrivano tardi i banchi aspettano che il fascio passi la coppia. Il gioco decomprime solo il fotogramma che la coppia mostra, e quello che verrà, con il tempo che avanza: tutti i fiori della stagione decompressi, 40 KB, non stanno nella Chip RAM dell'A1200 di serie con AROS. Solo le righe dove due fiori diversi non lasciano un punto (si toccano, o il vuoto non ha un colour clock libero: fiori aperti o girati di 30° e 60°, a metà rotazione) fanno prendere alla coppia il banco fuso da 240, scelto quando nasce la coppia tra i colori fissi dei due fiori: il ripiego, l'unico momento in cui il gioco sceglie colori durante la partita, ora in meno dell'1 % dei semiquadri con la coppia. `BPLCON4` vale `0x00EF` in cima alla lista solo finché non c'è una coppia. Con il sistema: `GetSprite`, `pointerclass` largo 64; a mano, come prima, le catene in Chip RAM e i puntatori dei canali nella lista del copper. Con la Kickstart 3.1 il sistema lascia gli sprite larghi 16 (`FMODE` `$3`) anche con il puntatore largo 64: la nostra lista scrive allora in cima `FMODE` con i bit degli sprite larghi 64 e quelli dei bitplane del sistema.

**I quadrati di atterraggio** (16 dicembre 2026) sono nel campo, non più sugli sprite 1 e 7: la cella di atterraggio è sempre vuota, e il quadrato è un contenuto in più della cella vuota, nella logica delle celle cambiate e del doppio buffer. Un blit cookie-cut scrive le due parole intere della cella con A la maschera, B il colore pieno del tono chiaro del fiore e C il dipinto a piani in Chip RAM, tutti e 6 i piani; la parola a metà con la cella vicina si rimette dal dipinto e riceve il quadrato con C dallo schermo. Due maschere, per colonne pari e dispari, e un colore pieno per posto, 8,6 KB di Chip RAM. Lati orizzontali di 2 righe e verticali di 2 pixel hires. Le celle dei quadrati si compongono per prime, dentro il limite di 6 celle per fotogramma, a 25 Hz.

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
- **320×256 lowres a 256 colori,** la scelta di prima, sul ramo `feat/amiga-bloom`: il dipinto aveva 160 colori senza il copper, ma il pixel è grosso e i fiori di 20 pixel perdono i dettagli. L'utente ha scelto il 640×512 interlacciato, che tremola un poco sulle linee orizzontali sottili.
- **HAM8.** Non si combina con il disegno a celle e la palette fissa dei fiori.
- **La `UCopList` con tutto il programma del copper.** È la via pulita, ma con la ROM AROS sfonda la lista della BitMap (sopra).

## Conseguenze

- Con Rust il core non si riscrive: è lo stesso delle altre piattaforme, e l'impronta in Copperline controlla il compilatore m68k. Il nostro llc va in CI (passo 1 corretto), e le patch si riapplicano a ogni nuovo nightly.
- Con lo schermo hires i pixel sono quattro volte quelli del lowres: il dipinto si carica in circa 1,7 s, a schermo spento, e il campo si ridisegna a 25 Hz invece che a 50. Sul 68030 con la ROM AROS il gioco oggi fa circa 25 giri al secondo invece di 50: il c2p è in assembler, il resto del codice caldo andrà nella stessa direzione (piano, sezione 10).
- La partita di riferimento dà ancora `8007f19c`.
- Con 8 bitplane lowres il blitter non bastava a ridisegnare il campo a ogni fotogramma, e il gioco componeva le celle con la CPU (piano, sezione 4). Sullo schermo hires a 6 piani interleaved il blitter rifà solo le celle cambiate, in parallelo con la CPU, sempre senza prendere il sistema: sul 68030 la calma salta l'1 % dei semiquadri invece del 19 %, e nessuno con il cambio di buffer nostro e le immagini della coppia preparate in anticipo, e sull'A1200 di serie il lavoro della calma scende da 72 a 40 ms a semiquadro (piano, sezione 10, "Il blitter"), poi a 21 ms con le ottimizzazioni per l'A1200 di serie e a 15 ms (16 con AROS) con il secondo giro del 17 dicembre 2026, a 13,5 ms (14 con AROS) con il terzo, lo stesso giorno, e a 10 ms (10,4 con AROS) con il quarto, che compila il gioco con `opt-level` 3 (piano, "L'A1200 di serie").
- **Durante la partita il task del gioco ha priorità 21**, una più di input.device, e riprende quella di prima prima di chiudere lo schermo: dopo il vertical blank le catene degli sprite si devono scrivere prima della riga finta, e con AROS il lavoro del sistema al vertical blank passava prima in un semiquadro su sette, e la coppia arrivava in ritardo. Il sistema gira quando il gioco aspetta il vertical blank o il blitter, a ogni semiquadro.
- Prima della scelta di Rust: il core andava riscritto in C, solo interi, e una prova di identità con le tracce del core Rust lo teneva uguale.
- La CI ha un job `amiga`: compila nell'immagine fissata e prova l'eseguibile in Copperline con la ROM AROS.
- Per giocare con la Kickstart vera serve una ROM comprata, per esempio con Amiga Forever di Cloanto. Né il file né il suo percorso vanno nel repository: `make` lo prende dalla variabile d'ambiente `KICKSTART`. Le misure si fanno con la Kickstart 3.1, e il gioco si prova anche con la ROM AROS: con tutte e due la partita dà `8007f19c`, e sul 68030 la calma non salta semiquadri (piano, sezione 10).
- Se il backend m68k di LLVM viene corretto, `make rust-probe` lo dirà, e il passo 1 può tornare al core Rust come libreria.
- Con le nostre patch il backend è già corretto per il core: se l'utente sceglie Rust, il nostro llc entra nella CI e le patch vanno riapplicate a ogni nuovo nightly.
