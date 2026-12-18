# Piano: HiraHira su Amiga 1200 espanso

Obiettivo dell'utente: portare HiraHira su un Amiga 1200 espanso, con le stesse partite delle altre piattaforme. Il piano è stato approvato il 15 dicembre 2026 e poi corretto in tre punti, decisi con l'utente lo stesso giorno: Copperline come emulatore principale, solo chiamate del sistema operativo, e una prova di Rust su m68k. Dopo la prova l'utente ha scelto l'opzione (c), tutto in Rust (sezione 8). Le scelte tecniche sono nell'ADR 0024.

**In sintesi.**

- **La macchina:** A1200 PAL AGA, Kickstart 3.1 o 3.2, 2 MB di Chip RAM, acceleratrice 68030 a 50 MHz con 16 MB di Fast RAM, senza FPU.
- **Il codice:** tutto in Rust, `no_std`, per `m68k-unknown-none-elf`, compilato dal nostro llc con le correzioni del backend m68k. Usa solo le chiamate di AmigaOS, Intuition e graphics.library, senza prendere il sistema, con binding scritti a mano.
- **Lo schermo:** 640×512 PAL hires interlacciato, 50 semiquadri al secondo, 64 colori AGA con il copper che ricarica a bande i colori del dipinto. Il dipinto riempie lo schermo: del 16:9 si tiene il centro in 4:3. Il campo è di 240×480 pixel, con celle di 40×40, dentro il kakejiku; l'ema sta a destra. Kakejiku, ema e velo sotto il campo sono dipinti nel dipinto. Il 320×256 a 256 colori di prima resta sul ramo `feat/amiga-bloom` e non è più un obiettivo (sezione 2).
- **Le partite:** il core gira a 60 tick al secondo e lo schermo a 50 fotogrammi: si avanzano 6 tick ogni 5 fotogrammi.
- **Le prove:** Copperline, sul Mac e in CI, con la ROM AROS; dal 16 dicembre 2026 le misure con una Kickstart 3.1 vera, che non va nel repository; WinUAE come secondo riferimento; un A1200 vero alla fine.
- **Rust:** la prova del passo 2 ha compilato il core per il 68030, ma il backend m68k di LLVM sbagliava il codice. Con quattro correzioni nostre al backend il core gioca la stessa partita del Mac, e l'utente ha scelto tutto in Rust. Il gioco ne ha trovate altre due (sezione 8).
- **Lo stato:** la prima versione giocabile, su disco ADF, è in `amiga/hirahira-amiga` (sezione 10).

## 1. Decisioni prese

Tutte del 15 dicembre 2026.

| Tema | Decisione |
| --- | --- |
| Macchina di riferimento | A1200 PAL AGA, Kickstart 3.1 o 3.2, 2 MB di Chip RAM, 68030 a 50 MHz con 16 MB di Fast RAM, FPU non richiesta |
| Linguaggio | Rust, `no_std`, per `m68k-unknown-none-elf` con il nostro llc: l'opzione (c) della sezione 8, scelta dall'utente dopo la prova. Il C, con `m68k-amigaos-gcc` di bebbo, resta la via d'uscita se il backend sbagliasse in modo che non si possa aggirare |
| Sistema | solo chiamate di sistema (sezione 4); niente presa del sistema e niente WHDLoad |
| Schermo | **640×512 PAL hires interlacciato, 6 bitplane, 64 colori con il copper; celle di 40×40, campo di 240×480 da (128, 16)**, scelta dell'utente sul ramo `feat/amiga-hires` (sezione 2, "Lo schermo hires"). Prima: 320×256 PAL lowres, 50 Hz, 8 bitplane, doppio buffer; il dipinto a tutto schermo, tagliato in 4:3; celle di 20×20 pixel, campo di 120×240 con 8 righe sopra e sotto (corretto due volte lo stesso giorno: per qualche ora celle di 16×16 con il dipinto 16:9 intero tra due bande nere, poi di nuovo 20×20 a tutto schermo, scelta dell'utente) |
| Palette | **64 colori: 0–2 inchiostro e carta, 3–23 i fiori della stagione, 24–31 lo sboccio, 32–63 due gruppi del dipinto ricaricati dal copper ogni 32 righe; gli sprite in 224–255** (sezione 2). Prima: 64 colori fissi per fiori e interfaccia negli indici 0–63, 160 per il dipinto della stagione in 64–223, 16 per il gioco in 224–239 (lo sboccio, i petali, il puntatore) e 16 per la coppia sugli sprite in 240–255 (corretto due volte: il dipinto ne aveva 192, poi 176 con gli sprite, 160 con lo sboccio) |
| Ciò che si muove | la coppia che cade e i petali dello sboccio sono sugli sprite dell'hardware, larghi 64 pixel; i fiori posati e, dal 16 dicembre 2026, i quadrati di dove atterrerà la coppia restano nel campo, disegnati dal blitter, e lo sboccio lo fa la palette (sezione 4, "Gli sprite dell'hardware" e "Lo sboccio") |
| Emulatori | Copperline per ogni giorno e per la CI, WinUAE come secondo riferimento, poi un A1200 vero |
| Rust | prova fatta al passo 2, fallita per il backend m68k di LLVM; riuscita con il nostro llc corretto (sezione 8). Scelto tutto in Rust: il core non si riscrive |
| Esclusi | la disposizione in verticale e il tocco |

## 2. La macchina e lo schermo

### La macchina

- **A1200 PAL con chipset AGA.** Lo schermo PAL va a 50 Hz.
- **Kickstart 3.1 o 3.2.** Per le prove c'è anche la ROM AROS inclusa in Copperline: con quella "hello AGA" funziona già.
- **2 MB di Chip RAM**, quella che vedono il chipset e Paula.
- **Un'acceleratrice 68030 a 50 MHz con 16 MB di Fast RAM**, come una Blizzard 1230. Il 68030 serve al gioco, non al core: il core in Rust, anche se compilato male, gioca 20 000 tick in meno di un secondo emulato (sezione 8). La FPU non serve: si lavora solo con interi e virgola fissa.

### Lo schermo

- **320×256 PAL lowres a 8 bitplane**, cioè 256 colori da una palette a 24 bit.
- **Il dipinto riempie lo schermo.** Un pixel PAL lowres è largo `(4/3) / (320/256) = 16/15` della sua altezza: 320×256 pixel riempiono un monitor 4:3. Del dipinto 16:9 si tiene la parte centrale in 4:3, tutta l'altezza; il taglio si può spostare dipinto per dipinto, o si può dare un dipinto già in 4:3 (`assets/build/amiga/README.md`). Correzione del 15 dicembre 2026: prima il 16:9 stava intero in 320×192, tra due bande nere di 32 righe.
- **Le celle sono di 20×20 pixel:** il campo di 6×12 celle visibili misura 120×240 pixel, da x = 64, su una parola, e dalla riga 8 alla 247. Attorno c'è il kakejiku, a destra l'ema con le nicchie delle prossime coppie e il punteggio. La disposizione sta in un solo file, `crates/hirahira_assets/src/amiga/layout.rs`, che lo strumento degli asset e il gioco condividono.
- **Kakejiku, ema e velo sono nel dipinto.** Li dipinge `hirahira-assets` nei colori fissi: la seta a spina di pesce nei tre toni della stagione con il filetto d'oro, i bastoni laccati con i pomoli, l'ema di legno venato con il tetto, le nicchie incise e la carta washi; sotto il campo il velo del desktop, scurito e smorzato con la stessa formula, prima della riduzione del dipinto a 160 colori. Al gioco non costano nulla: solo i quattro colori della stagione, seta e cordino, vengono dal dipinto, e il gioco li fonde al cambio di stagione.
- **I fiori** hanno un contorno di un pixel nel tono più scuro della loro famiglia di colore, preso dalla palette fissa, solo a destra e sotto, come un'ombra: con il velo sotto il campo basta quello, e il fiore resta più leggero. Le tre varianti, tutto attorno, a destra e sotto, nessuno, sono confrontate nelle immagini del 15 dicembre; si cambia con `Outline::CHOSEN`. I fiori con forme fini hanno modelli semplificati solo per l'Amiga.
- **Doppio buffer** con `AllocScreenBuffer` e `ChangeScreenBuffer`, che ci sono da AmigaOS 3.0. Si aspetta il vertical blank con `WaitTOF`.
- **La palette:**
  - i primi 64, da 0 a 63, sono fissi: le famiglie di colore dei 6 posti (giallo, blu, cremisi, bianco, rosa, viola) con le loro sfumature, più nero, inchiostro, carta, legno, lacca e oro; solo i quattro della stagione, seta e cordino, cambiano con il dipinto;
  - i 160 da 64 a 223 sono del dipinto della stagione mostrata;
  - i 16 da 224 a 239 sono del gioco, il banco degli sprite pari: i sette colori riservati dello sboccio, i tre del puntatore e i tre di ognuno dei due canali dei petali;
  - gli ultimi 16, da 240 a 255, sono il banco degli sprite dispari: il colore 240 è il trasparente, gli altri 15 sono i colori della coppia che cade, scelti tra i fissi a ogni coppia nuova. Il dipinto lascia neri tutti e 32. Gli indici sono in `assets/build/amiga/README.md`.
- **I dipinti** si tagliano in 4:3, si riducono a 320×256 e si portano a 160 colori con la diffusione dell'errore. Correzioni: prima erano 192, fino al 255, poi 176 con gli sprite; i 16 tolti per lo sboccio costano poco, perché i dipinti hanno grandi zone di colore simile e la diffusione dell'errore li ricompone. Le anteprime delle quattro stagioni del giardino sono da approvare (sezione 11).

### Lo schermo hires

Scelta dell'utente del 15 dicembre 2026, sul ramo `feat/amiga-hires`, nato da `feat/amiga-bloom`. Il 320×256 lowres a 256 colori descritto sopra **non è più un obiettivo**: resta sul ramo `feat/amiga-bloom`, con le sue misure (sezione 10).

- **640×512 PAL hires interlacciato, 6 bitplane.** Il pixel è largo 16/15 della sua altezza come nel lowres: il dipinto riempie ancora lo schermo, tagliato in 4:3. Lo schermo si apre con `PAL_MONITOR_ID | HIRESLACE_KEY` (`0x00029004`).
- **Celle larghe 48 e alte 40, fiori di 40×40** (prima celle di 40×40, fino al 16 dicembre 2026): il campo di 6×12 celle è di 288×480 pixel da (128, 16), il fiore 4 pixel dentro la cella, l'ema di 140×188 da x = 442. Tutto in `layout.rs`.
- **Il contorno dei fiori** è di 2 pixel, sul lato in ombra, a destra e sotto.
- **I colori sono 64**, con il copper:
  - 0–2 inchiostro, inchiostro a due terzi e carta; 3–20 i 18 colori dei fiori della stagione; 21–23 i tre toni del ghiaccio della brina, uguali in ogni stagione; 24–31 lo sboccio;
  - 32–47 il gruppo A e 48–63 il gruppo B del dipinto. Lo schermo è diviso in 16 fasce di 32 righe; il dipinto ha 17 insiemi di 16 colori. In cima si caricano A ← insieme 1 e B ← insieme 0; all'inizio della fascia *b*, da 1 a 15, il copper ricarica il gruppo di *b* con l'insieme *b* + 1, in 4 righe in cui quel gruppo non si usa. Ogni insieme vive due fasce, e ogni fascia vede 32 colori del dipinto;
  - i colori a 24 bit passano da `BPLCON3`: prima il banco e i 4 bit alti di ogni colore, poi `LOCT` e i 4 bassi;
  - gli sprite leggono i banchi da 224 e da 240 (`BPLCON4` = `0x00EF`): i loro 32 colori non toccano lo schermo.
- **Il convertitore** (`crates/hirahira_assets/src/amiga/copper.rs`) sceglie gli insiemi con un k-means a gruppi, ciascuno per le due fasce in cui vive, e retina con Floyd e Steinberg a metà forza in Oklab, tra i colori validi riga per riga. Kakejiku, ema e velo non si retinano.
- **Il programma del copper** sono 723 istruzioni: una `WAIT` e i puntatori e la riga finta dei 7 canali degli sprite; `BPLCON4`; i primi due insiemi, i colori dello sboccio e quelli degli sprite; poi, per 15 fasce, una `WAIT` e i 16 colori del gruppo da ricaricare, in due passate. Con la ROM AROS la `UCopList` non lo può contenere: AROS la ricopia nella coda della lista del copper della BitMap, che ha posto per meno di 570 istruzioni contando quelle dei bitplane, e la sfonda (in Copperline la memoria si corrompeva). La `UCopList` contiene quindi solo un salto, `COP2LC` e `COPJMP2`, verso una delle due liste del copper del gioco, in Chip RAM, che finiscono con la fine del quadro. Il sistema riscrive `COP2LC` a ogni vertical blank, quindi il salto riparte a ogni quadro.
- **Due liste, per i colori senza strappi.** Quando i colori cambiano, per una dissolvenza o lo sboccio, il gioco scrive la lista che non si vede e cambia il valore del salto nella `UCopList`; il sistema la rilegge a ogni `ChangeScreenBuffer`, e i colori nuovi arrivano tutti insieme con il buffer nuovo. Così la dissolvenza agisce su tutti i 64 colori e su tutte le fasce, e nessuna fascia resta a metà. All'avvio il gioco confronta la lista con il programma, parola per parola: 0 differenze.
- **I dipinti sono chunky**, un byte per pixel, compressi con un LZ nostro (sezione 5); al cambio di stagione si decomprimono riga per riga in un anello di 64 KB, ogni riga si converte a piani nel buffer nascosto con un c2p a fusioni (`planar.rs`), e il blitter copia lo schermo nell'altro buffer, a schermo spento.

## 3. Il tempo

- Il core avanza a **60 tick al secondo**, lo schermo a **50 fotogrammi al secondo**. Per tenere le partite identiche alle altre piattaforme si avanzano **6 tick ogni 5 fotogrammi**: uno per fotogramma e due nel quinto. Fa 60 tick in 50 fotogrammi.
- I pulsanti si leggono una volta per fotogramma e valgono per tutti i tick di quel fotogramma, come sulle altre piattaforme quando un fotogramma porta più tick.
- Le animazioni del presenter seguono i fotogrammi, non i tick, con molle e gravità in virgola fissa 16.16.

## 4. Architettura

Clean architecture come nel gioco Rust (ADR 0002). Correzione dopo la scelta di Rust: niente core in C. Il gioco è il crate `amiga/hirahira-amiga`, fuori dal workspace, che usa `hirahira_core` e `hirahira_garden` così come sono:

| Modulo | Cosa fa | Dove si prova |
| --- | --- | --- |
| `controls` | tasti raw e joystick diventano i `Buttons` del core; 6 tick ogni 5 fotogrammi; i fotogrammi passati dall'EClock | sul Mac, `cargo test` |
| `look` | che cosa disegnare: posizioni e fotogrammi dei fiori, sagome, anteprime, le decorazioni di kakejiku ed ema | sul Mac, anche con la partita di riferimento |
| `motion` | la coppia al pixel, fotogramma per fotogramma: caduta, scivolata e rotazione con le molle del desktop, in virgola fissa | sul Mac |
| `sprites` | gli sprite dell'hardware senza chiamate: i 15 colori del banco, i fiori nei suoi posti, le immagini larghe 64 e le catene di dati che legge il DMA | sul Mac |
| `field` | le celle del campo, composte dalla CPU in chunky sopra il dipinto | sul Mac |
| `formats` | i dipinti `.hhp`, le tavole `.hhs` e le misure del font (dal ramo `feat/amiga-hires`; prima ILBM e `.planes`) | sul Mac |
| `unpack` | il decodificatore LZ dei dipinti e delle tavole, `no_std` e senza `unsafe` | sul Mac, anche dalle prove del codificatore in `hirahira_assets` |
| `planar` | il c2p: 16 pixel chunky in 8 parole, una per piano, a fusioni | sul Mac, contro il giro bit per bit |
| `copper` | il programma del copper: le fasce, i colori a 24 bit, gli sprite | sul Mac |
| `sys` | i binding a mano: exec, graphics, intuition, dos, lowlevel e timer.device, con la base della libreria e l'LVO | solo sull'Amiga |
| `display`, `app`, `assets` | schermo e doppio buffer, il ciclo del gioco, gli asset nell'eseguibile | solo sull'Amiga |

Le chiamate passano da `src/call.s`: una funzione in assembler GNU che carica d0–d7 e a0–a5 da una struttura, mette la base in a6 e salta all'LVO. `_start` è lì, senza libnix. Audio, menu e impostazioni, che verranno, avranno i loro moduli.

### Solo chiamate di sistema

Il gioco usa il sistema operativo invece di programmare direttamente il chipset:

- **Lo schermo:** schermo Intuition 320×256 a 256 colori, aperto con `OpenScreenTags`.
- **Il doppio buffer:** `AllocScreenBuffer` e `ChangeScreenBuffer`, con `WaitTOF`.
- **I disegni:** `BltBitMap` per ridisegnare lo schermo intero dal dipinto dopo il cambio di stagione. Le celle del campo e le parti dell'ema che cambiano le componeva la CPU (correzione del passo 4, sotto); sullo schermo hires a 6 piani interleaved le fa di nuovo il blitter, con una coda di `QBlit` in parallelo con la CPU (sezione 10, "Il blitter").
- **La palette:** fusioni di stagione e grigio della pausa con `LoadRGB32` e `SetRGB32`.
- **Le sfumature del copper**, se serviranno, solo con una `UCopList` di sistema (`CWAIT`, `CMOVE`), senza toccare i registri.
- **Gli sprite dell'hardware:** `GetSprite`, il puntatore di `pointerclass` largo 64 e una `UCopList`; le catene di dati le scrive il gioco in Chip RAM, perché `ChangeExtSpriteA` con la ROM AROS non regge (sotto, "Gli sprite dell'hardware").
- **L'input:** tastiera e mouse da IDCMP, joystick e pad CD32 con `ReadJoyPort` di lowlevel.library. La libreria sta sul disco del Workbench 3.1, non nella ROM: se manca, il fuoco si legge dal CIA-A, senza scrivere.
- **Il chipset AGA:** se non è acceso si chiama `SetChipRev(SETCHIPREV_BEST)`, come fa C:SetPatch all'avvio. Con la ROM AROS senza disco di sistema serve: senza, uno schermo da 6 a 8 bitplane appare nero.

**Vantaggi.**

- Gira anche su A4000, su AmigaOS 3.2, negli emulatori con la ROM AROS e con gli acceleratori moderni.
- Un giorno potrà aprire uno schermo su una scheda grafica RTG, con Picasso96 o CyberGraphX, con i dipinti a più colori. Non ora, ma `gfx/` lo deve permettere: chiede il modo video al database dei modi, invece di dare per scontato il chipset.
- Il multitasking resta attivo, l'uscita è pulita per costruzione e non serve WHDLoad.
- Molto meno assembler, forse nessuno.

**Rischi.**

- Le chiamate di sistema costano più dell'accesso diretto. Si misura al passo 4, sul profilo 030 a 50 MHz, con il caso peggiore: una raffica con molti fiori e particelle.
- Se lì non reggono i 50 fotogrammi al secondo, si passa all'accesso diretto solo nei punti caldi, sempre in modo pulito: per esempio le blittate con `OwnBlitter` e `QBlit`.

**Misurato al passo 4.** Con 8 bitplane in lowres il chipset lascia poco del bus della Chip RAM a blitter e CPU. In Copperline, sul 68030 a 50 MHz con la ROM AROS:

- ripristinare ogni fotogramma il campo e l'ema dal dipinto con `BltBitMap` costava 16 ms, e 16 fiori con `BltMaskBitMapRastPort` altri 24 ms: 48 ms a fotogramma, contro i 20 del budget;
- ora la CPU tiene in Fast RAM il campo composto, a piani, e ci compone solo le celle cambiate, dal dipinto e dai fiori ritagliati lì; poi scrive in Chip RAM le celle cambiate dall'ultima volta che si è disegnato in quel buffer. Le celle sono di 20 pixel: la riga di una cella sta sempre in una parola lunga che comincia su una parola, spostata di 0, 4, 8 o 12 bit, e si scrive con una sola scrittura a 32 bit per riga e piano. Allo stesso modo si ricompongono le nicchie e la carta dell'ema quando cambiano anteprime o punteggio, e si scrivono solo le righe cambiate: `BltMaskBitMapRastPort` non si usa più. Niente accesso diretto al chipset.
- che cosa c'è in una cella resta astratto, una pila di sprite (`field.rs`): con gli sprite dell'hardware, sotto, nel campo composto restano solo i fiori posati.

### Gli sprite dell'hardware

Dal 15 dicembre 2026 la coppia che cade e i quadrati di dove atterrerà non passano più dal campo composto: sono sugli sprite dell'AGA, larghi 64 pixel. Così la coppia scende morbida, un pixel alla volta, scivola di lato e ruota come sul desktop, senza ricomporre celle. Con lo sboccio anche i petali sono sugli sprite.

| Canale | Banco | Cosa |
| --- | --- | --- |
| 0 | pari, 225–227 | il puntatore di Intuition, vuoto |
| 1 | dispari | libero: da solo leggerebbe tre colori della coppia |
| 2 e 3, uniti | dispari, 241–255 | la coppia che cade: un'immagine di 64 × 40 righe con i due fiori, il fisso sopra l'altro |
| 4 | pari, 233–235 | i petali del tipo di fiore con più celle nello sboccio |
| 5 | dispari, 249–251 | i quadrati di atterraggio: un pezzo se sono vicini, due se no, riusando il canale più in basso |
| 6 | pari, 237–239 | i petali del secondo tipo |
| 7 | dispari | libero, come l'1 |

**I colori.** `BPLCON4` dà a ogni metà degli sprite il suo banco: i canali pari leggono quello da 224, i dispari e quelli uniti quello da 240. Uno sprite da solo usa tre colori del suo banco, il canale *n* i colori 4 × (*n* / 2) + 1, + 2 e + 3. Nel banco della coppia il 240 è il trasparente. A ogni coppia nuova si scelgono 15 colori tra i 64 fissi: tutti quelli dei sette fotogrammi dei due posti, e se sono più di 15 si fonde il meno usato con il più vicino, pesando il verde di più, finché ne restano 15. Le distanze tra i 64 colori fissi si calcolano una volta per dipinto: scegliere costa un quinto. I due fiori della coppia vengono quindi sempre dalle loro famiglie di colore, con il contorno e le foglie. Il tono chiaro di ognuno dei due fiori si mette poi nei posti 9 e 10 del banco, quelli che il canale 5 legge da solo: così i quadrati di atterraggio prendono il colore del loro fiore senza un banco in più, e la coppia non cambia, perché i suoi pixel seguono il posto. Il banco della coppia che viene dopo si prepara due fiori a fotogramma mentre l'altra cade, e si mostra appena non c'è una coppia: sul 68020 tutti insieme costavano 80 ms. Si caricano solo i 16 colori del banco, con `LoadRGB32`, due volte, una per buffer; così anche il banco del gioco, da 224, quando cambiano i colori dello sboccio o dei petali.

**I quadrati di atterraggio** sono un contorno con gli angoli tolti, grande come un fiore aperto, nel tono chiaro della famiglia del fiore che atterra: sul velo si leggono bene. Hanno preso il posto delle sagome a scacchi, che l'utente non voleva. Sullo schermo hires, dal 16 dicembre 2026, non sono più sugli sprite: li disegna il blitter nel campo (sotto, "Gli sprite sullo schermo hires").

**Lo sboccio.** Le celle di un gruppo che sboccia si ridisegnano una volta, nei sette colori riservati del banco del gioco (224, 228–232, 236: quelli che nessuno sprite pari legge); poi l'animazione è solo palette. Si scelgono i sette colori come per la coppia, tra quelli dei fiori aperti del gruppo; i sette vanno prima verso la luce, il bianco caldo della carta tinto di un quarto con la seta chiara della stagione, per 10/36 della raffica, più forte a ogni anello della catena, e poi verso il tono medio del velo sotto il campo, fino a 35/36. Quando il core toglie i fiori, ogni cella si ricompone una volta con il dipinto. Un solo gruppo alla volta ha i colori: se ne arriva un altro mentre le celle di quello di prima non sono ancora tornate al dipinto, aspetta, e le sue celle restano fiori aperti. Prepararlo costa circa 27 ms sul 68030: si fa in tre o quattro fotogrammi, e il lampo si stringe nel tempo che resta. Le celle cambiate si ricompongono al più 4 per fotogramma, prima quelle del gioco, dal basso, poi quelle che tornano al dipinto, poi quelle che entrano nello sboccio, dall'alto, come un'onda: il core non aspetta, si ritarda solo il disegno.

**I petali.** Quando la carica dello sboccio finisce, i due tipi di fiore con più celle prendono un canale ciascuno, 4 e 6, con i loro tre toni, corpo, luce e ombra, nei colori del gioco; la brina usa i grigi. Partono uno o due petali per cella, al più 16 in tutto, di 7 × 5 pixel in cinque disegni che girano. Vanno col vento verso destra, ondeggiano e cadono piano, come sul desktop, per poco più di 2 s. Ogni canale si riusa in verticale: i petali ordinati per riga diventano pezzi della catena, e un petalo che non entra nel pezzo, largo al più 64 pixel, salta quel fotogramma.

**Che cosa fa il sistema e che cosa no.** Provato in Copperline con la ROM AROS:

- `GetSprite` prenota i canali 2–6, come chiede il sistema, e `FreeSprite` li restituisce all'uscita;
- la larghezza di 64 pixel la mette il sistema: il puntatore vuoto è un oggetto di `pointerclass` largo 64 (`POINTERA_WordWidth` 4), e da lì Intuition scrive i bit degli sprite in `FMODE` per tutto lo schermo. Senza `pointerclass` si torna al puntatore di `SetPointer`, e la coppia al campo composto. Con la Kickstart 3.1 no: lì `FMODE` resta `$3`, e i bit degli sprite li scrive la nostra lista del copper (sezione 10, "I quadrati col blitter");
- `VideoControl` con `VTAG_SPEVEN_BASE_SET` a 224 e `VTAG_SPODD_BASE_SET` a 240 si chiama, per le Kickstart vere; la ROM AROS lo registra ma non lo applica, e il banco lo mette anche la `UCopList` con un `CMOVE` di `BPLCON4`;
- i dati degli sprite no: con la ROM AROS `AllocSpriteDataA` dà un `ExtSprite` senza dati e non accetta `SPRITEA_Attached`, e `ChangeExtSpriteA` con quello sprite blocca la macchina qualche fotogramma dopo. Le catene di dati, con le parole di controllo, le scrive il gioco nella sua Chip RAM, 4 KB per canale;
- i puntatori dei canali li mette una `UCopList` sul ViewPort dello schermo, che il sistema fonde nelle liste del copper di tutti e due i buffer: all'inizio dello schermo `CMOVE` di `SPRxPT` verso la catena e di `SPRxPOS` e `SPRxCTL` per una riga finta, la riga 2. Serve la riga finta: il DMA legge le parole di controllo nel vertical blank, prima che il copper arrivi al ViewPort, e solo così ne legge di nuove. Dopo, il DMA segue la catena da solo;
- le catene si preparano in Fast RAM con il fotogramma, e si copiano in Chip RAM, solo le parole cambiate, subito dopo il cambio di buffer, insieme al campo che va sullo schermo. Se il fascio, letto con `VBeamPos`, è già dentro il campo, si aspetta il vertical blank dopo. Sul 68030 non succede mai; sull'A1200 di serie una volta ogni 12 fotogrammi circa.

`HSTART` e `VSTART` dello schermo, 128 e 44, sono misurati in Copperline: le parole `DxOffset` e `DyOffset` del ViewPort e della View con la ROM AROS sono zero. Con una Kickstart vera vanno riverificati.

**Gli sprite sullo schermo hires** (ramo `feat/amiga-hires`). Gli sprite sono hires (`SPRES` nella lista del copper), larghi 64 pixel di schermo, e lo schermo è interlacciato: un semiquadro mostra solo le righe pari o solo le dispari. Ogni catena si prepara quindi per il semiquadro che viene, con le righe della sua parità, e la parità si legge da `VPOSR` (il bit `LOF`) subito dopo `WaitTOF`; se il semiquadro non è quello previsto, le catene si rifanno. La coppia è larga 80 pixel quando è di traverso: due coppie di canali uniti, una striscia di 128 pixel.

| Canale | Banco | Cosa |
| --- | --- | --- |
| 0 | pari, 225–227 | il puntatore di Intuition, vuoto |
| 2 e 3, 4 e 5, uniti | dispari: il banco del fiore, 64–175, o 241–255 | la coppia che cade: i 15 colori del banco di ogni fiore, o del banco fuso |
| 6 | pari, 237–239 | i petali dello sboccio, con i tre toni del tipo di fiore con più celle |
| 1 e 7 | dispari | liberi, per uno strato in più |

La scelta: le due coppie unite servono alla coppia larga 80 pixel; resta il canale 6 per i petali, uno solo invece di due come nel lowres. Fino al 16 dicembre 2026 i canali 1 e 7 portavano i due quadrati di atterraggio: da soli leggevano i posti 1–3 e 13–15 del banco della coppia, quindi i toni chiari stavano lì e la coppia aveva 13 colori. Ora i quadrati sono nel campo, disegnati dal blitter, e la coppia ha tutti e 15 i colori del suo banco.

**I quadrati nel campo.** La cella di atterraggio è sempre vuota: sotto c'è solo il dipinto, già a piani in Chip RAM. Il quadrato è un contenuto in più della cella vuota, nella logica delle celle cambiate e del doppio buffer (`blitter::Square`, `Field::cell`). Sulle due parole intere della cella un solo blit cookie-cut, D = A·B + ¬A·C, scrive quadrato e dipinto insieme, tutti e 6 i piani: A è la maschera, B il colore pieno, C il dipinto in Chip RAM, non lo schermo. La terza parola è a metà con la cella vicina: lì C deve essere lo schermo, per lasciare i pixel della vicina, e la cella si rimette dal dipinto con la copia con la maschera di sempre, poi il quadrato sopra, con un blit di una parola. Tre blit in tutto, 3600 cicli del blitter per cella contro i 4560 di un fiore. Si cancella con la copia della cella dal dipinto, come una cella vuota. La maschera c'è due volte, per le colonne pari e per le dispari, spostata di 8 pixel; il colore è un blocco pieno per posto, nel tono chiaro del fiore preso dai colori dei fiori del campo (3–23): la forma la dà la maschera, quindi un blocco serve tutte e due le colonne. In Chip RAM sono 8,6 KB; le due catene dei canali 1 e 7 che non servono più erano 8 KB.

La forma è quella di prima: lati orizzontali di 2 righe, una per semiquadro, perché con l'interlacciato non sfarfallino, e lati verticali di 2 pixel hires. Due pixel hires sono larghi quanto un pixel lowres, cioè quanto due righe interlacciate sono alte (un pixel PAL hires interlacciato è largo 16/15 della sua altezza): il contorno ha lo stesso spessore su tutti i lati. Un pixel solo, 35 ns, su un monitor RGB o un televisore si sfrangia nel colore del dipinto vicino e nelle zone chiare del velo quasi sparisce; tre lo farebbero più pesante dei lati orizzontali.

Il quadrato si aggiorna con il campo, a 25 Hz. Le celle dove un quadrato compare o se ne va si compongono per prime, prima delle altre celle cambiate e dentro lo stesso limite di 6 per fotogramma (`field::advance`): così il quadrato compare nel primo fotogramma che si disegna dopo il tick in cui la coppia cambia colonna o atterra. Lo sboccio usa i colori 24–31 dello schermo, non più quelli degli sprite. Il core gira sempre a 60 tick al secondo, 6 tick ogni 5 semiquadri; il campo composto si ridisegna a 25 Hz, un semiquadro sì e uno no, e gli sprite si muovono a ogni semiquadro.

### Le impostazioni

Le impostazioni si scrivono nello stesso formato TOML, versione 1, del gioco Rust (ADR 0013). Correzione al piano approvato: come fanno i programmi di sistema, si leggono da `ENV:HiraHira.prefs`, la copia in RAM che AmigaDOS fa all'avvio, e si salvano in `ENV:` e in `ENVARC:HiraHira.prefs`, che resta dopo il riavvio.

## 5. Asset e memoria

Gli asset si generano dal Rust esistente, con un nuovo binario in `hirahira_assets` (passo 3):

- **I fiori:** 6 posti per ogni stagione, 7 fotogrammi ciascuno di 20×20 pixel, con il contorno, in 8 bitplane con la maschera.
- **Gli sfondi:** tagliati in 4:3, ridotti a 320×256, con kakejiku, ema e velo dipinti sopra, e portati a 160 colori con la diffusione dell'errore, dopo i 64 colori fissi; gli ultimi 32 restano al gioco e agli sprite.
- **Le cifre del punteggio:** a sette tratti di pennello come sul desktop, alte 14 pixel.
- **Il font:** EB Garamond come bitmap. Con la SIL Open Font License, la licenza accompagna il disco (ADR 0021).
- **L'audio:** campioni a 8 bit, a circa 16 kHz; la musica riarrangiata per 4 canali.

Il convertitore provvisorio del passo 2, `amiga/tools/background.py`, fa già gli sfondi: 768 byte di palette e 8 bitplane da 40×256 byte, 82 688 byte in tutto.

**La memoria.** In Chip RAM ci sono solo i dati che il chipset deve leggere:

| Cosa | Quanto |
| --- | --- |
| due schermi da 320×256 a 8 bitplane | 160 KB |
| il dipinto della stagione mostrata, per ridisegnare lo sfondo dopo il cambio di stagione | 80 KB |
| i fiori della stagione mostrata: 6 × 16 fotogrammi, 2 byte × 16 righe × 8 bitplane più la maschera | circa 27 KB |
| durante l'onda del cambio di stagione, anche i fiori della stagione che arriva | circa 27 KB |
| i campioni audio, che Paula legge dalla Chip RAM | da stabilire al passo 6 |

Tutto il resto sta in Fast RAM: il codice, gli altri dipinti e i fiori delle altre stagioni, compressi o no. Si copiano in Chip RAM al cambio di stagione.

**Nel gioco, dentro l'eseguibile.** Gli asset di `assets/build/amiga` entrano nell'eseguibile con `include_bytes!`, in una sezione loro: i quattro dipinti del giardino in ILBM compresso, con kakejiku ed ema già dipinti, le quattro tavole dei fiori e le cifre del punteggio con le loro misure. Sono 377 KB, e l'eseguibile ne pesa 435. La scelta, contro il caricarli dal disco:

- **pro:** un solo file, che parte uguale dal CLI, dal Workbench e dal disco ADF, senza percorsi né assign; niente codice di dos.library per leggere e controllare file; AmigaOS lo carica tutto all'avvio, in Fast RAM se c'è; il cambio di stagione non aspetta il floppy, che legge circa 20 KB al secondo;
- **contro:** i dipinti di tutte le stagioni stanno in memoria anche se se ne vede uno. Sono 296 KB: poca cosa sui 16 MB di Fast RAM, un ottavo dei 2 MB di un A1200 di serie;
- **quando cambiare:** con le altre arene, o con dipinti per la RTG, i dipinti andranno su disco e si leggeranno al cambio di stagione, mentre lo schermo è spento.

La memoria oggi: in Chip RAM i due buffer dello schermo, il dipinto con kakejiku ed ema e le catene dei cinque canali degli sprite, circa 260 KB. In Fast RAM, oltre all'eseguibile, circa 195 KB (stima: erano 160 prima dello sboccio): il dipinto sotto il campo e sotto le parti dell'ema che cambiano, il campo e l'ema composti, i fiori della stagione mostrata e le cifre, ritagliati riga per riga, i fiori aperti nei colori dello sboccio, i quadrati, la tavola delle distanze tra i 64 colori fissi (16 KB), e per gli sprite gli stessi fiori colore per colore, quelli di due coppie nei posti del loro banco, i petali e le catene da copiare.

**Sullo schermo hires** (ramo `feat/amiga-hires`) gli asset cambiano formato:

- **i dipinti** sono `.hhp`: 640×512, un byte per pixel, compressi con un LZ nostro a byte e nibble, con i 24 colori fissi e i 17 insiemi da 16 del copper nell'intestazione. Il codificatore è `crates/hirahira_assets/src/amiga/pack.rs`, con un parsing ottimo sulle copie trovate; il decodificatore è `amiga/hirahira-amiga/src/unpack.rs`, `no_std`, senza `unsafe` e senza allocazioni, provato dalle prove del codificatore con `#[path]`. I quattro del giardino pesano da 114 a 142 KB, da 2,3 a 2,9 volte meno dei 320 KB in chunky;
- **le tavole dei fiori** sono `.hhs`, chunky compresse: 7 colonne × 6 righe di celle da 40 (il lato di un fiore), i sei fotogrammi dei sei posti e la brina, circa 10 KB a stagione; anche le cifre, 620 byte;
- **la brina** è ridisegnata dal rig `FROST` del desktop, ridotta da 160 a 40 pixel, nei tre toni del ghiaccio, 21–23, uguali in ogni stagione, con il contorno nell'ombra;
- l'eseguibile pesa 678 KB e il disco ADF ne usa 675 KiB su 880: restano 204 KiB.

Al cambio di stagione il gioco decomprime il dipinto riga per riga in un anello di 103 righe, dentro il campo composto, e converte ogni riga a piani nel buffer nascosto; il blitter copia poi lo schermo nell'altro buffer. In chunky restano solo le parti del dipinto sotto il campo, l'ema che cambia e il pannello di debug, circa 141 KB; non c'è più uno sfondo a piani. In Chip RAM: due buffer da 640×512 a 6 piani, 480 KB, più le catene degli sprite, due per canale, e le due liste del copper. Sull'A1200 di serie tutto sta in Chip RAM, eseguibile compreso: dopo lo schermo restano circa 20 KB (correzione del 15 dicembre 2026: prima lo sfondo a piani e il dipinto intero in chunky, 566 KB, e lì lo schermo non si apriva).

**Dal disco, dal 16 dicembre 2026.** Gli asset delle stagioni non sono più nell'eseguibile: `make game` mette in fila in `HiraHira.dat`, stagione per stagione, il dipinto `.hhp`, la tavola dei fiori `.hhs` e i banchi `.hhb`; nell'eseguibile restano le cifre e le loro misure, e le dimensioni dei pezzi per trovarli nel file. Il gioco tiene una stagione sola, in un buffer grande quanto la più grande, e del dipinto mostrato tiene a parte l'intestazione con i colori. La prima stagione si legge prima di aprire lo schermo; la prossima si legge mentre si gioca, a pacchetti di dos.library asincroni (`ACTION_SEEK` e `ACTION_READ` sulla porta del file, un passo per semiquadro), e al cambio di stagione il gioco la aspetta solo se non è ancora arrivata. Dal floppy a velocità vera, in Copperline: la prima stagione in 7,2 s con la Kickstart 3.1 e 7,8 s con AROS, circa 22 KB/s; le altre arrivate sempre prima del cambio, attesa 0. Il dipinto si decomprime in assembler (`hirahira_unpack` in `call.s`) in un buffer scorrevole, il buffer dello schermo che non si vede mentre lo schermo è spento: la finestra dell'LZ è 64 KB, e quando il buffer è pieno si tengono solo gli ultimi 64 KB. L'eseguibile pesa 168 KB e `HiraHira.dat` 638 KB; il disco ADF ci sta. Sull'A1200 di serie, con lo schermo aperto, restano 628 KB di Chip RAM con la Kickstart 3.1 e 438 KB con AROS.

## 6. Audio

Paula ha 4 canali a 8 bit: 3 per la musica e 1 per gli effetti. Le opzioni, in ordine di preferenza:

| Opzione | Cosa fa | Costi |
| --- | --- | --- |
| `audio.device` | il device di sistema: si allocano i 4 canali e si mandano i campioni con `CMD_WRITE` | quasi niente CPU, perché suona Paula da sola con il DMA. La musica va sequenziata da noi, nota per nota, con richieste di I/O e un timer: più codice e una precisione di circa un fotogramma |
| AHI | il sistema audio che funziona anche con le schede sonore | mixa sulla CPU: sul 68030 costa una parte del tempo che serve al disegno. La licenza va verificata prima di usarlo |
| ptplayer di Frank Wille | un player ProTracker in assembler, con gli effetti su un canale scelto | pubblico dominio. Scrive i registri di Paula, quindi si usa solo dopo aver allocato i 4 canali con `audio.device`, il modo pulito di prenderli. Solo se `audio.device` non basta |

La musica si riarrangia per 4 canali, uno dei rischi della sezione 11.

## 7. Emulatori e prove

### Copperline, l'emulatore principale

[Copperline](https://github.com/CopperlineHQ/Copperline) è un emulatore Amiga scritto in Rust, con licenza GPL-3.0-or-later. Verificato il 15 dicembre 2026 sul repository ufficiale:

- **La versione:** 1.4.0, del 12 dicembre 2026. Il progetto è nato a giugno 2026 e ha una release ogni settimana o due.
- **L'accuratezza:** emula OCS, ECS e AGA al colour clock. Ha i profili dall'A1000 all'A4000, e per l'A1200 si sceglie 68030, frequenza e RAM dell'acceleratrice. `amiga/a1200.toml` descrive la macchina di riferimento; la frequenza diventa 49,66 MHz, il multiplo del colour clock più vicino.
- **La ROM:** parte con la ROM AROS inclusa, senza file da procurarsi.
- **L'installazione sul Mac:**
  - con Homebrew, `brew tap copperlinehq/copperline https://github.com/CopperlineHQ/Copperline`, `brew trust copperlinehq/copperline`, `brew install copperline`. La formula compila dai sorgenti, con Rust;
  - oppure il disco `.dmg` universale della release. Non è firmato da Apple, quindi Gatekeeper lo rifiuta se arriva da un browser. Su questo Mac è installata la 1.4.0 in `/Applications`, presa con `gh` e verificata con le somme SHA-256 della release.
- **La riga di comando:** `--run` avvia un eseguibile dalla cartella della build. `--exit-on-return` finisce quando il programma esce e restituisce il suo codice di uscita. `--expect-screenshot` con `--native-screenshots` confronta lo schermo a 320×256, pixel per pixel. Tutto funziona senza finestra, quindi in CI. Il risultato non dipende dalla macchina: lo schermo di "hello AGA" catturato sul Mac e in Linux è identico.

**Prove automatiche.** Copperline è deterministico: le stesse azioni danno la stessa esecuzione. Ci sono due strade:

- **Le tracce.** Una build di prova del gioco scrive, per ogni tick, l'impronta di stato ed eventi sulla porta di debug di WinUAE, a `$BFFF00`. Copperline la stampa sulla console dell'host, e la CI la confronta con la traccia del core Rust. Così la prova di identità del passo 1 gira anche sul 68030 emulato, e controlla pure il compilatore. Su un Amiga vero quegli indirizzi sono registri del CIA-B: si scrive solo se c'è la trappola uaelib a `$F0FF60`, che esiste solo negli emulatori.
- **Gli input.** Gli script di input (`--script`, `--joy-after`, `--press-after`) e la registrazione (`--record-input`) premono tasti e joystick in istanti emulati precisi. Con `--expect-screenshot` controllano partite intere, menu compreso. Servono dal passo 4 in poi.

**Il sito.** Copperline ha un "publishing kit" che fa un'unica pagina HTML con l'emulatore in WebAssembly, la ROM AROS e il disco del gioco. La versione Amiga potrebbe quindi girare sul sito. Tre condizioni:

- il gioco deve funzionare con la ROM AROS: le Kickstart vere non si possono ridistribuire. Con le sole chiamate di sistema è già così per "hello AGA";
- la pagina deve portare la licenza GPL di Copperline e il link ai sorgenti, e la licenza APL della ROM AROS. Il gioco resta un programma separato, caricato come disco;
- il peso della pagina e la velocità nei browser dei telefoni vanno misurati.

Da decidere dopo il passo 8.

### WinUAE, il secondo riferimento

WinUAE è il riferimento storico per l'accuratezza, con debugger e profilazione. Dalla 6.1.0 dell'8 dicembre 2026 c'è anche un'applicazione nativa per macOS su Apple Silicon, nella release di `reinauer/WinUAE` su GitHub. Serve a confermare su un secondo emulatore ciò che si vede in Copperline, che è giovane: le temporizzazioni del passo 4 e l'audio del passo 6.

### L'hardware vero

La prova finale, al passo 8, su un A1200 con 030.

### Scartati

| Emulatore | Perché |
| --- | --- |
| Amiberry | la prima scelta del piano; gira su macOS ed è installato su questo Mac (8.3.0), ma Copperline dà in più la prova senza finestra |
| FS-UAE | attivo (3.2.35 stabile, 5.0 in prova a dicembre 2026), ma non aggiunge niente a Copperline e WinUAE |
| vAmiga | emula A500, A1000 e A2000, con OCS ed ECS: niente AGA |

## 8. La prova di Rust

Il core di HiraHira è già `no_std`, senza allocazioni e senza dipendenze. Se compilasse bene per il 68030, non andrebbe riscritto in C e il determinismo sarebbe garantito per costruzione. La prova del passo 2 lo verifica.

### Com'è fatta

- **`amiga/rust-core`:** un crate fuori dal workspace che usa `hirahira_core` così com'è. Gioca la partita di riferimento del test `the_same_seed_and_buttons_replay_the_same_game`, con seme 2026, 20 000 tick e i pulsanti da uno xorshift con seme 11. Ne calcola un'impronta FNV-1a di eventi, campo, punteggio e coppie, uguale su ogni macchina: ogni intero entra come 8 byte little-endian. Sul Mac l'impronta è `8007f19c`, e un test lo verifica.
- **`amiga/rust-probe`:** un eseguibile tutto in Rust, senza libnix, che gioca la partita e dice se l'impronta è quella del Mac.
- **La toolchain:**
  - Rust nightly del 13 dicembre 2026, con LLVM 23.1.7, target `m68k-unknown-none-elf` (tier 3), `-C target-cpu=M68030`, `-Z build-std=core,compiler_builtins` e `compiler-builtins-mem`;
  - rustc gira nativo in un'immagine nostra, `amiga/rust-probe/Containerfile`, arm64 sul Mac e amd64 in CI. L'immagine amiga-gcc esiste solo per amd64, e sul Mac rustc emulato da qemu va in crash;
  - ld di GNU binutils per m68k raccoglie gli oggetti in un solo ELF rilocabile, con codice e costanti nella stessa sezione e senza le sezioni irraggiungibili (`rust-probe/one-hunk.ld`, `--gc-sections`). Serve perché il backend indirizza `.rodata` con offset relativi al PC a 16 bit, che nel formato Hunk non passano da un hunk all'altro;
  - vlink, dall'immagine amiga-gcc, ne fa un eseguibile Hunk.
- `make rust-probe` fa tutto e lancia l'eseguibile in Copperline.

### Il risultato con l'LLVM del nightly

- **Compila e si collega:** un eseguibile Hunk di 10 KB, contro gli 87 KB di "hello AGA", che sono quasi tutti il dipinto.
- **È veloce:** la partita di 20 000 tick, cioè 5 minuti e mezzo di gioco, dura circa 0,9 secondi emulati sul 68030 a 50 MHz. Meno di un millesimo del tempo che rappresenta. Il dato è indicativo: è stato misurato con il codice sbagliato, e non è stato rifatto con quello giusto.
- **Ma gioca un'altra partita:** l'impronta è `367c0065` invece di `8007f19c`. Con `opt-level` diversi cambia, sul core di prima delle arene: `s` dava un'altra impronta sbagliata, 1 non finiva, `z` andava in panico, 0 non si collegava perché il codice supera i salti a 16 bit.

### Perché: errori del backend m68k di LLVM

Bisecando si arriva alla geometria del campo: `Position::offset` usa `u8::checked_add_signed`, e in certi cicli la somma è sbagliata. Il caso minimo, in `rust-probe/src/lib.rs`:

```rust
for index in 0..=2u8 {
    for by in -1..=1i8 {
        let sum = black_box(index).checked_add_signed(black_box(by)).map_or(0xFFFF, u32::from);
        // sum vale 0xFFFFFFFF per 0 - 1 e l'indice stesso per 1 - 1 e 2 - 1: 3 somme su 9 sbagliate
    }
}
```

Il codice generato mostra i primi due errori:

```text
addb  %sp@(14),%d6     ; la somma
scs   %d4              ; il riporto
cmpib #0,%d3
smi   %d3
eorb  %d4,%d3          ; i flag dicono se la somma è valida...
movel %a0,%d3          ; ...ma questa copia li cambia: MOVE verso un registro dati scrive N e Z
bnes  ...              ; e il salto legge i flag della copia
```

1. **I flag.** Il backend inserisce una copia tra registri, `move.l %a0,%d3`, tra l'istruzione che imposta i flag e il salto condizionato. Sul 68000 una `move` verso un registro dati scrive i flag N e Z, quindi il salto decide sulla copia e non sul confronto. Il backend non considera la copia una scrittura del registro dei flag, quindi ogni passo dopo l'allocazione dei registri può metterla lì.
2. **La costante.** `0xFFFF` va in un registro indirizzi con `movea.w #-1`, che la estende con il segno: diventa `0xFFFFFFFF`.

Corretti questi due, le 9 somme tornano giuste ma l'impronta resta sbagliata. Altri due errori, trovati bisecando la partita tick per tick:

3. **La divisione.** `divu.l` e `divs.l` a 32 bit si codificano come `divul` e `divsl`, con due registri: il quoziente e il resto. Se sono diversi, la CPU scrive il resto nel secondo. Il backend lo lascia a zero, quindi una divisione con il quoziente fuori da d0 cancella d0. Il testo assembler è giusto: l'errore si vede solo nell'oggetto, e GNU objdump lo mostra (`divull %d7,%d0,%d6`).
4. **L'indice perso.** L'indirizzo di un oggetto sulla pila più un registro diventa l'indirizzo dell'oggetto: il registro si perde nella scelta del modo di indirizzamento. Colpiva `memcpy` di compiler-builtins con sorgenti non allineate, che scriveva due byte di zeri: lo stato del generatore casuale perdeva i 16 bit alti alla prima copia della partita.

Un quinto, visto e non corretto: `and.l #65535, %aN`, un'istruzione che non esiste, che l'encoder trasforma in silenzio in un AND sul registro dati con lo stesso numero. Compare solo in funzioni di compiler-builtins per `f16` e numeri complessi, che non entrano nella prova.

Nessuno si aggira nel nostro codice: il primo capita in qualunque `select` lowered come salto, il quarto in qualunque indirizzo sulla pila più un registro. Come deciso con l'utente, non si aprono segnalazioni né PR verso LLVM o Rust.

### La prova con il nostro llc

Le quattro correzioni sono patch nostre, in `amiga/llvm-patches/`, con le prove nello stile di LLVM: ognuna fallisce con l'LLVM del nightly e passa con le patch, e passano tutte le 175 prove del backend m68k. Il README spiega base, applicazione e costruzione.

- **Senza ricompilare rustc.** rustc compila con `-C save-temps`, che lascia il bitcode; lo compila il nostro llc, con le opzioni che rustc dà al suo LLVM; poi ld e vlink come prima. Con l'llc originale questa catena dà lo stesso codice di rustc, funzione per funzione. `make rust-probe-patched` fa tutto.
- **llc** è l'LLVM 23.1.7 del nightly, con il solo target M68k, Release con le asserzioni. Sul Mac con M4: 6 minuti e 53 secondi la prima volta, circa 5 secondi dopo una modifica al backend; 2,8 GB di sorgenti e 771 MB di build, fuori dal repository, in `~/.cache/hirahira/llvm-m68k`.
- **Il risultato:** la partita di riferimento dà `8007f19c`, la stessa impronta del Mac, e le 9 somme sono giuste. Vale per tutti gli `opt-level` provati, con un eseguibile di 13 KB:

| `opt-level` | Impronta | Somme sbagliate |
| --- | --- | --- |
| 2, quello di `Cargo.toml` | `8007f19c` | 0 su 9 |
| 3 | `8007f19c` | 0 su 9 |
| `s` | `8007f19c` | 0 su 9 |
| `z` | `8007f19c` | 0 su 9 |
| 1 | `8007f19c` | 0 su 9 |

Il criterio della prova è quindi soddisfatto. Resta un rischio: cinque errori in un core piccolo dicono che il backend ne ha altri, e il codice della piattaforma (grafica, chiamate di sistema, assembler inline) toccherà parti che la prova non ha toccato. Per questo l'impronta in Copperline va tenuta come cancello in CI.

**In CI**, llc non c'è ancora. Due modi, con costi stimati: un'immagine con llc già compilato, ricostruita solo quando cambiano le patch, oppure la cache di Actions con la chiave fatta dal commit e dalle patch. Su un runner standard da 2 core la compilazione dura probabilmente da 1 a 2 ore, una volta per ogni cambio delle patch; llc pesa 83 MB. Il repository è privato, quindi quei minuti si contano nella quota di Actions.

### Le opzioni

| Opzione | Cosa | Stato |
| --- | --- | --- |
| (a) tutto in C | il core riscritto in C, con la prova delle tracce; piattaforma, grafica e audio in C con le chiamate di sistema | possibile, ma non serve più per il compilatore: costa una seconda base di codice da tenere uguale |
| (b) core in Rust | il crate del core come libreria statica, con piattaforma, grafica e audio in C | il core compila giusto con il nostro llc. Resta aperto il collegamento misto: ld di bebbo va in crash sull'archivio ELF di rustc (un'asserzione in `bfd/amigaos.c` e un segmentation fault), e vlink rifiuta alcuni oggetti Hunk di libnix e libgcc dell'immagine (`Misplaced HUNK_END`, `Misplaced HUNK_ABSRELOC32`) |
| (c) tutto in Rust | binding scritti a mano alle librerie di AmigaOS: base della libreria e offset LVO, chiamate in assembler inline o con piccoli stub vasm | **raccomandata**. Il core compila giusto con il nostro llc; il resto della catena è provato: `_start` senza libnix, eseguibile Hunk di 13 KB, ld e vlink |

**Raccomandazione:** (c), tutto in Rust, che è anche l'obiettivo dichiarato dall'utente. Evita il collegamento misto, che in (b) resta da risolvere, ed evita la seconda base di codice di (a). Le condizioni:

- llc con le nostre patch entra nella CI, con un'immagine o con la cache, e `make rust-probe-patched` diventa un controllo del job `amiga`;
- ogni errore nuovo del backend si corregge con una patch e una prova in `amiga/llvm-patches/`, come questi quattro;
- a ogni nuovo nightly le patch si riapplicano sul suo LLVM;
- se il backend sbagliasse troppo spesso nel codice della piattaforma, si torna ad (a): il C resta la via di uscita.

**Decisione dell'utente, 15 dicembre 2026: (c), tutto in Rust**, con il nostro llc. Il C resta la via d'uscita solo se il backend sbagliasse in un modo che non si può aggirare. Il passo 1 della roadmap cambia: non più il core in C, ma llc in CI e il cancello dell'impronta (sezione 10).

### Il gioco in Rust

La prima versione giocabile è il crate `amiga/hirahira-amiga` (sezione 4), compilato con la stessa catena della prova: rustc con `-C save-temps`, il nostro llc, ld e vlink. Due differenze:

- **Il modello di codice "large".** Il codice del gioco supera i 32 KB, e con il modello "small" il backend indirizza ogni dato con `lea (sym,%pc)` a 16 bit: vlink rifiuta i riferimenti fuori portata (`Error 25: 16bit R_PC reference out of range`). Con `-code-model=large` i dati si indirizzano con `move.l #sym`, una rilocazione assoluta a 32 bit che il formato Hunk sa spostare: codice, dati e asset possono stare in hunk separati (`hirahira-amiga/game.ld`).
- **`call.s`.** Una funzione in assembler GNU, assemblata da `m68k-linux-gnu-as`, chiama le librerie: carica d0–d7 e a0–a5 da una struttura, mette la base in a6 e salta all'LVO. `_start` è lì.

La dimostrazione (`HiraHira DEMO`, `make game-demo`) gioca la partita di riferimento con il gioco intero, schermo e disegno compresi, e dà `8007f19c`: lo stesso core, nello stesso eseguibile del gioco. Con `HiraHira DEMO SUMMER` (o `SPRING`, `AUTUMN`, `WINTER`; `make game-run GAME_ARGS="DEMO WINTER"`) la dimostrazione comincia in quella stagione del giardino, per le schermate: cambia solo il dipinto, la partita e l'impronta restano le stesse.

**Due errori nuovi del backend**, il sesto e il settimo, trovati dal gioco e corretti come i primi quattro, con una patch e una prova in `amiga/llvm-patches/`:

6. **Il riporto letto da X** (patch 0005). `(select (x == 0), y, -1)` diventa un OR con una maschera fatta dal riporto di `cmp x, 1`, e la maschera era `subx d,d`. SUBX legge il flag X, ma CMP e TST non lo scrivono: la maschera veniva dal riporto lasciato da un'addizione di prima. `u32::try_from(u64).unwrap_or(u32::MAX)` dava `u32::MAX` per valori piccoli. Ora è `scs` più `ext`, che leggono C.
7. **Le MOVEM unite nell'ordine sbagliato** (patch 0006). Il passo che unisce in una sola MOVEM i salvataggi di registri in slot vicini della pila aggiungeva un registro sotto la catena se era più basso del più alto, non di tutti. MOVEM scrive in ordine di registro dall'indirizzo più basso, quindi due valori si scambiavano lo slot: la base di intuition.library tornava come un altro valore e il gioco saltava a `0 - 612`.

Nessuno dei due si poteva aggirare in modo affidabile nel nostro codice, e nessuno chiedeva di tornare al C: ognuno è una correzione di poche righe nel backend. Con sette patch passano le 177 prove del backend, e `make rust-probe-patched` dà ancora `8007f19c`. La settima è venuta dalla coppia che cade: il fiore che gira restava fuori colonna, perché l'angolo letto dalla posa di prima era sbagliato.

**Il linker nostro.** L'utente ha proposto di sostituire vlink con un linker scritto da noi in Rust, da ELF m68k a Hunk, per avere un'immagine solo Rust, nativa su arm64 e amd64. È sensato: i sorgenti di vlink non si scaricano più dal sito degli autori e l'immagine che lo contiene esiste solo per amd64. Ma il collegamento non è il problema: lo fa già la catena ld e vlink. Il linker si scrive quando si sceglie (b) o (c), come primo lavoro. Dovrà gestire `HUNK_HEADER`, `HUNK_CODE`, `HUNK_DATA`, `HUNK_BSS`, `HUNK_RELOC32` e `HUNK_END`, le rilocazioni `R_68K_32`, `R_68K_PC16` e `R_68K_PC32`, codice e costanti nello stesso hunk e la raccolta delle sezioni irraggiungibili.

## 9. Toolchain

- **L'immagine del C:** `docker.io/stefanreinauer/amiga-gcc:gcc-v16.2-20261201`, fissata per digest. Contiene amiga-gcc di bebbo con GCC 16.2, nella build di AmigaPorts, vasm, vlink, l'NDK 3.2 e gli amitools. Pesa circa 1 GB ed esiste solo per amd64: sul Mac gira emulata, e per compilare C basta.
- **Le licenze** sono nell'ADR 0024. Due correzioni:
  - vasm e vlink, nella licenza di novembre 2026, non sono più limitati all'uso non commerciale: l'uso è libero, ma è vietato distribuirne versioni modificate e usarli per addestrare modelli di apprendimento automatico;
  - i loro sorgenti non si scaricano più dal sito degli autori: i link danno 404 e li si prende solo dall'immagine.
- **Il repository di bebbo:** è passato da GitHub, dove non c'è più, a Codeberg e a `franke.ms/git`.
- **L'immagine della prova di Rust:** circa 950 MB, nativa.

## 10. Roadmap

Ogni passo è una PR.

| # | PR | Contenuto | Criteri di accettazione |
| --- | --- | --- | --- |
| 1 | llc in CI e cancello dell'impronta | Corretto dopo la scelta di Rust: niente core in C. llc con le nostre patch entra nella CI, con un'immagine o con la cache (sezione 8), e `make rust-probe-patched` e `make game-demo` diventano controlli del job `amiga` | in CI l'impronta `8007f19c` sul 68030 emulato, dalla prova e dal gioco |
| 2 | Toolchain e "hello AGA" | immagine fissata, `make amiga`, schermo 320×256 a 256 colori con un dipinto, attesa di un tasto o del fuoco, uscita pulita; job di CI; prova di Rust | eseguibile Hunk; in CI lo schermo uguale pixel per pixel e l'uscita con 0 in Copperline con la ROM AROS |
| 3 | Esportatore degli asset | nuovo binario in `hirahira_assets`: fiori, sfondi, font, audio | asset rigenerabili e identici |
| 4 | Campo giocabile | binding di AmigaOS in Rust, sessione, 6 tick ogni 5 fotogrammi, disegno del campo con il doppio buffer, disco ADF | 50 fotogrammi al secondo sul profilo 030 nel caso peggiore, misurati in Copperline e in WinUAE |
| 5 | Animazioni | presenter in virgola fissa, onda del cambio di stagione, fusioni di palette | prove con gli script di input e gli schermi attesi |
| 6 | Audio | `audio.device`, musica a 3 canali ed effetti su 1 | ascolto approvato dall'utente |
| 7 | Menu e impostazioni | il menu in inglese, `ENV:` ed `ENVARC:` | impostazioni che restano dopo il riavvio dell'emulatore |
| 8 | Distribuzione | archivio LHA e disco HDF; la prova su un A1200 vero | partita completa sull'hardware |

**Stato.** Il passo 2 è nella PR "Toolchain e hello AGA":

- `amiga/Makefile` con `make amiga`, `make run`, `make check` e `make rust-probe`;
- `amiga/hello/hello.c` apre lo schermo, mostra il dipinto della primavera a 192 colori e torna al Workbench o alla shell con un tasto, un clic o il fuoco del joystick. Provato in Copperline con la ROM AROS: lo schermo è identico pixel per pixel all'immagine del convertitore, e l'uscita è pulita;
- il job `amiga` della CI compila nell'immagine e fa la stessa prova in Copperline;
- la prova di Rust è nella sezione 8.

Il passo 8 non prevede più WHDLoad: con le sole chiamate di sistema non serve.

**Stato, 15 dicembre 2026: la prima versione giocabile.** Sul ramo locale `feat/amiga-port`, non ancora in una PR, c'è la decisione (c) e il grosso del passo 4:

- `amiga/hirahira-amiga`: il gioco tutto in Rust, `make game`, `make game-run`, `make game-demo` e `make adf`. Il disco ADF parte in Copperline con la ROM AROS: `copperline --config amiga/a1200.toml --floppy-speed 0 amiga/build/hirahira.adf`;
- si gioca: la coppia scende, si sposta, ruota e cade veloce; i fiori si posano, i gruppi sbocciano e spariscono, con un'animazione semplice (girano e si chiudono); quando il campo è pieno l'onda li chiude dall'alto e la stagione cambia, con il dipinto e la palette che si spengono e si riaccendono. L'ema mostra il punteggio e le prossime due coppie;
- tastiera (frecce, Z e X, anche W, S e Q; A e D non più, sotto) e joystick con `ReadJoyPort` di lowlevel.library, o dai registri se manca: il fuoco ruota. Esc esce pulito, con 0;
- la stagione di partenza viene dalla data del sistema; un A1200 senza orologio parte dal primo gennaio 1978, quindi in inverno;
- niente suono, niente menu, niente punteggi migliori, niente pausa: il core non ha una fine della partita, e quando il campo è pieno si passa alla stagione dopo, come sulle altre piattaforme.

**Le misure**, in Copperline 1.4.0 con la ROM AROS, che lascia spenta la cache dati del 68030. Il gioco misura ogni fotogramma con l'EClock e le scrive sulla console dell'emulatore:

| Macchina | Lavoro medio a fotogramma | Peggiore mentre i fiori sbocciano | Fotogrammi in ritardo | Cambio di dipinto |
| --- | --- | --- | --- | --- |
| A1200 con 68030 a 50 MHz e Fast RAM, partita di riferimento intera (344 s) | 7,5 ms | 39,9 ms | 4,4 % | 0,42 s, a schermo spento |
| lo stesso, i primi 120 s | 6,9 ms | 35,3 ms | 2,9 % | 0,42 s |
| A1200 di serie, 68EC020 a 14 MHz, solo Chip RAM, 120 s | 50,2 ms | 172 ms | tutti: circa 12 fotogrammi al secondo | 1,83 s |

Misure del 15 dicembre 2026, con le celle di 20 pixel, il dipinto a tutto schermo e l'ema composto dalla CPU. Con le celle di 16 pixel erano, nello stesso ordine: 5,8 ms, 30,8 ms e 6,8 %; 5,4 ms, 27,9 ms e 5,1 %; sull'A1200 di serie 33,6 ms, 112 ms e circa 19 fotogrammi al secondo. Le celle più grandi costano: ogni cella ha 400 pixel invece di 256, e la sua riga sta in una parola lunga invece che in una parola. I fotogrammi in ritardo sono meno di prima perché l'ema non usa più `BltMaskBitMapRastPort`, che costava più di un millisecondo a fiore o cifra.

Sul 68030 i 50 fotogrammi al secondo reggono quasi sempre: il budget è di 20 ms, e il lavoro medio ne usa poco più di un terzo. Sforano i fotogrammi in cui cambiano molte celle insieme, cioè gli sbocci grandi, le cadute dopo uno sboccio e l'onda di fine stagione: comporre una cella costa circa 0,9 ms e scriverla in un buffer circa 0,5 ms. Sull'A1200 di serie il gioco va a circa 12 fotogrammi al secondo; il tempo del gioco resta giusto, perché a ogni giro il core fa i tick dei fotogrammi passati davvero, misurati con l'EClock, fino a tre.

**Stato, 15 dicembre 2026: gli sprite dell'hardware.** Sul ramo locale `feat/amiga-sprites` la coppia che cade e le sagome sono sugli sprite (sezione 4): la coppia scende un pixel alla volta, scivola di lato con il rimbalzo della molla e ruota passando per la diagonale, come sul desktop (`motion.rs`). La partita di riferimento dà ancora `8007f19c`. Le stesse misure, con gli sprite:

| Macchina | Lavoro medio a fotogramma | Peggiore mentre i fiori sbocciano | Fotogrammi in ritardo | Fotogramma peggiore |
| --- | --- | --- | --- | --- |
| 68030, partita di riferimento intera | 7,6 ms (era 7,5) | 38,4 ms (era 39,9) | 4,7 % (era 4,4) | 0,56 s (era 0,42), al cambio di dipinto |
| 68030, i primi 120 s | 7,1 ms (era 6,9) | 34,2 ms (era 35,3) | 3,7 % (era 2,9) | 0,56 s (era 0,42) |
| A1200 di serie, 120 s | 56,7 ms (era 50,2) | 157 ms (era 172) | tutti: circa 11 fotogrammi al secondo (erano 12) | 2,5 s (era 1,8) |

Gli sbocci costano meno, perché la coppia non sporca più le celle del campo. Costano di più la coppia sugli sprite a ogni fotogramma, 5–6 ms sull'A1200 di serie e meno di 1 ms sul 68030, e il caricamento dei 16 colori del banco a ogni coppia, due volte: sono loro i fotogrammi in ritardo in più sul 68030. Al cambio di stagione si convertono i 42 fiori della stagione colore per colore, meno di 80 ms sul 68030, a schermo spento: pixel per pixel erano 200. Sull'A1200 di serie le catene si copiano in Chip RAM mentre il fascio è già nel campo una volta ogni 12 fotogrammi circa, e allora si aspetta un fotogramma.

**Stato, 15 dicembre 2026: lo sboccio con la palette.** Sul ramo locale `feat/amiga-bloom` lo sboccio non ricompone più le celle a ogni passo dell'animazione: le ridisegna una volta nei sette colori riservati, e il lampo e la dissolvenza nel velo sono solo palette; le celle cambiate si ricompongono al più 4 per fotogramma; i petali volano sugli sprite 4 e 6, e i quadrati di atterraggio sul 5 (sezione 4). La partita di riferimento dà ancora `8007f19c`. Le misure, prima e dopo, e con lo sboccio spento del tutto (i fiori restano aperti fino a sparire) come riferimento:

| Macchina | Lavoro medio | Peggiore mentre sbocciano | Peggiore senza cambio di dipinto | Oltre 20 ms | In ritardo, di cui mentre sbocciano | Fotogrammi al secondo |
| --- | --- | --- | --- | --- | --- | --- |
| 68030, partita intera, prima | 7,6 ms | 38,4 ms | 38,4 ms | 296 | 749, 315 | 46,0 |
| 68030, partita intera, senza sboccio | 6,8 ms | 22,3 ms | 28,5 ms | 118 | 460, 22 | 46,8 |
| 68030, partita intera, dopo | 8,0 ms | 27,3 ms | 28,4 ms | 296 | 693, 94 | 45,8 |
| 68030, 120 s, prima | 7,1 ms | 34,2 ms | 34,2 ms | 73 | 203, 88 | 46,9 |
| 68030, 120 s, dopo | 7,7 ms | 24,1 ms | 28,0 ms | 68 | 184, 27 | 46,8 |
| A1200 di serie, 120 s, prima | 56,7 ms | 157 ms | 176 ms | tutti | tutti | 11,5 |
| A1200 di serie, 120 s, senza sboccio | 48,3 ms | 97 ms | 190 ms | tutti | tutti | 12,8 |
| A1200 di serie, 120 s, dopo | 63,3 ms | 124 ms | 190 ms | tutti | tutti | 10,3 |

Sul 68030 i fotogrammi in ritardo mentre i fiori sbocciano sono un terzo di prima, e il peggiore senza cambio di dipinto, 28 ms, è quello che c'è anche senza sboccio: un fotogramma che recupera più tick del core insieme, o il banco della coppia convertito tutto in una volta quando non è pronto (circa 20 ms). Lo sboccio da solo ora costa al più 7–8 ms in un fotogramma. Il lavoro medio sale di circa 0,5 ms: i petali, le cinque catene degli sprite e lo sboccio guardato a ogni fotogramma. Sull'A1200 di serie gli sbocci costano meno, ma il lavoro medio sale del 12 %: i petali e le catene in più si pagano a ogni fotogramma, e lì un fotogramma è già tre volte il budget.

**Stato, 15 dicembre 2026: lo schermo hires.** Sul ramo locale `feat/amiga-hires`, nato da `feat/amiga-bloom`, il gioco è su 640×512 interlacciato a 64 colori con il copper (sezione 2, "Lo schermo hires"): celle di 40, i dipinti chunky compressi, gli sprite hires interlacciati, lo sboccio nei colori 24–31, la brina ridisegnata. Il lowres resta su `feat/amiga-bloom` e non è più un obiettivo. La partita di riferimento dà ancora `8007f19c`, e la lista del copper è uguale al programma (0 differenze). Le misure, nella partita intera, sul 68030 a 50 MHz in Copperline con la ROM AROS, cache dei dati spenta:

| Misura | Valore |
| --- | --- |
| giri del ciclo al secondo (un giro per semiquadro, l'obiettivo è 50) | 24,9; il campo si ridisegna a un giro sì e uno no, circa 12,5 volte al secondo |
| lavoro medio a giro, compresi i cambi di dipinto | 26,1 ms; oltre 20 ms in 4487 giri su 10 039 |
| semiquadri saltati, sprite arrivati in ritardo, catene rifatte per la parità sbagliata | 4857, 2741, 3580 |
| peggiore senza cambio di dipinto | 105 ms |
| disegno del campo e dell'ema, medio (compresi i ridisegni interi al cambio di stagione) | 23,6 ms |
| colori nella lista del copper e nella palette, quando cambiano | 3,1 ms in media, 10,9 al più |
| sprite a semiquadro: coppia, quadrati, petali | 9,9 ms in media: 3,8, 2,6 e 1,6; al più 44 ms |
| cambio di dipinto, a schermo spento | decompressione da 1,24 s (inverno) a 1,53 s (estate), c2p 0,19 s |
| pila usata | 8,3 KB su 16 |
| eseguibile, disco ADF | 678 KB; l'ADF ne usa 675 KiB su 880 |

Il gioco si gioca e la partita è giusta, perché il core fa i tick del tempo passato davvero, ma non regge i 50 semiquadri al secondo: la metà dei semiquadri si salta, e la coppia si muove circa 25 volte al secondo invece di 50. Il costo è quasi tutto nel codice che il backend m68k di LLVM genera: tiene costanti e variabili sulla pila e le ricarica, e con la cache dei dati spenta ogni accesso costa. Il c2p in Rust costava 0,6 s per il dipinto; riscritto in assembler in `call.s` (`hirahira_c2p16` e `hirahira_c2p_row`), 0,19 s, e i giri al secondo sono passati da 21,2 a 24,9.

Trovati e corretti durante il lavoro:

- **la pila sfondata:** il programma del copper è di circa 6 KB, e il gioco ne teneva tre copie sulla pila per rifarlo, più due liste di parole da 3 KB: con 16 KB di pila si scriveva sotto, nella coda dell'hunk degli asset, proprio sulle cifre. Ora il programma si rifà sul posto (`Program::rebuild`, `Program::EMPTY`) e le parole si scrivono direttamente in Chip RAM. Il gioco misura la pila che usa: 8,3 KB;
- **la `UCopList` troppo lunga** per la ROM AROS (sezione 2): ora salta alle liste del gioco;
- **il decodificatore**: le copie corte, quasi tutte, byte per byte invece di chiamare `memmove`.

**Stato, 15 dicembre 2026: spingere l'A1200.** Sullo stesso ramo, dopo che l'utente ha provato l'hires. L'obiettivo: i momenti di calma a 50 semiquadri al secondo, e il 68020 dell'A1200 di serie come macchina su cui si decide se un'ottimizzazione vale.

- **Il livello di debug, D.** Un tasto fa il giro: spento, numeri, numeri e barra dei colori. Prima era F10, perché D spostava a destra; poi l'utente ha scelto D e ha tolto A e D dallo spostamento, che resta alle frecce. W, S e Q restano come prima, senza le loro compagne: W gira, S scende, Q gira all'indietro. I numeri stanno in un pannello di 160×64 sotto l'ema, da (400, 216), con la carta e l'inchiostro fissi (colori 1 e 2), e si rifanno due volte al secondo: aggiornamenti e semiquadri al secondo, ms per semiquadro, medio e peggiore, semiquadri saltati, sprite in ritardo, pila, momento (calma, sboccio, petali, cambio) e il costo di ogni parte (core, disegno, sprite, colori). Sotto l'ema il pannello copre solo dipinto: non tocca il campo né le parti dell'ema che cambiano, e la sua riscrittura, 160×64 pixel due volte al secondo, si somma al disegno solo quando cambia. La barra scrive `COLOR00` all'inizio di ogni parte, ma aspetta che finiscano le righe in cui il copper carica colori in un altro banco (`Program::banked_lines`), così non cambia mai un colore del dipinto; il sistema rimette il colore 0 a ogni quadro. Spento, il livello costa un confronto a semiquadro. Il rapporto sulla console, all'uscita, divide ogni misura per momento.
- **Il 68020.** Il gioco si compila per il 68020 (`target-cpu=M68020`, `GAME_CPU` nel `Makefile`), e gira uguale sul 68030. `amiga/a1200-stock.toml` è il profilo di Copperline dell'A1200 di serie: 68EC020 a 14 MHz e 2 MB di Chip RAM, senza Fast RAM. `make game-run MACHINE=a1200-stock.toml` e `make game-demo MACHINE=…` scelgono la macchina.
- **La Chip RAM dell'A1200 di serie.** Prima il gioco non apriva lo schermo: dopo il caricamento restano 1,1 MB di Chip RAM, e il gioco ne voleva 1,4. Ora:
  - il dipinto non si tiene più intero in chunky (320 KB) né in un terzo bitmap (246 KB): si decomprime riga per riga in un anello di 103 righe (64,4 KB, più della finestra di 64 KB del formato), dentro il campo composto che si ricompone comunque; ogni riga si converte a piani nel buffer nascosto, e il blitter copia lo schermo nell'altro buffer, a schermo spento. In chunky restano solo le parti sotto il campo, sotto l'ema che cambia e sotto il pannello di debug (circa 141 KB);
  - sull'A1200 di serie: 1,13 MB liberi all'avvio, 0,61 MB prima dello schermo, circa 20 KB con lo schermo aperto. L'eseguibile è di 685 KB: 118 di codice e 567 di asset, di cui 526 i quattro dipinti del giardino;
  - il cambio di dipinto costa di più: decomprimere a righe con il c2p di ogni riga, 2,1–2,3 s sul 68030 (erano 1,5 + 0,2), circa 6 s sull'A1200 di serie, a schermo spento;
  - con la ROM AROS e poca memoria, `OpenScreen` e `AllocScreenBuffer` hanno liberato due volte lo stesso blocco ("Memory freed twice", `FreeMem` chiamata dalla ROM) e poi la macchina si è fermata: succedeva solo prima di questo lavoro, quando la memoria non bastava, ed è della ROM AROS.
- **Gli sprite: due varianti per canale.** Ogni canale ha due catene in Chip RAM, una per riga pari e una per dispari del semiquadro interlacciato. Se un pezzo si sposta senza un'immagine nuova si scrivono solo le due parole di controllo, e il puntatore del canale nelle due liste del copper quando cambia la variante: 4 byte invece della catena intera (`sprites::Shown`, `Write`, `Display::commit`). I quadrati di atterraggio rifanno l'immagine quando cambia il fiore, non quando si spostano.
- **La coppia: un fiore per coppia di sprite.** Prima la coppia era un'immagine di 128 pixel sugli sprite 2–5, rifatta a ogni passo di una rotazione o di una scivolata: 13 ms sul 68030 e 64 ms sul 68020. Ora il perno sta sugli sprite 2 e 3, davanti, e il satellite sui 4 e 5, ognuno con la sua posizione: girare e scivolare scrivono solo le parole di controllo.
- **I colori del copper da soli.** Lo sboccio, il banco della coppia e i colori dei petali toccano solo colori che carica il copper; non rileggono più il dipinto né ricaricano due volte i 256 colori della palette di sistema.
- **La cache dei dati del 68030** si accende con `CacheControl` per la durata del gioco e si rimette com'era all'uscita. Copperline non ne modella i tempi: le misure non cambiano, il guadagno si vedrà su una scheda vera.
- **`FMODE`**: il gioco cerca nelle liste del copper della View (`LOFCprList` e `SHFCprList`) il valore che il sistema scrive, e lo stampa nel rapporto. Con la ROM AROS non c'è: il suo driver video scrive il registro altrove, e Copperline non mostra i registri del chipset dalla riga di comando. Con 6 piani hires deve essere almeno a 32 bit, se no lo schermo non si vedrebbe; se sia a 64 bit resta da misurare, con una Kickstart vera o in WinUAE. Aggiornato il 16 dicembre: il gioco legge `FMODE` dalle liste della `DspIns` del ViewPort, che anche la ROM AROS riempie. Con AROS è `$F`: bitplane a 64 bit e sprite larghi 64. Con la Kickstart 3.1 è `$3`, sprite larghi 16. Corretto il 16 dicembre: avevo scritto che sullo schermo gli sprite restavano larghi 64, ma con la Kickstart non si vedevano affatto. Il DMA leggeva le catene a 64 bit come pezzi vuoti, e la coppia, i quadrati e i petali mancavano, senza errori né salti nelle misure. Ora la nostra lista scrive in cima `FMODE` con i bit dei bitplane del sistema e quelli degli sprite larghi 64 (`Program::widen_sprites`), solo se il sistema li lascia spenti: con AROS resta un `NO-OP`.

Le misure, in Copperline 1.4.0 con la ROM AROS, 60 s sul 68030 e 90 s sull'A1200 di serie dall'avvio della dimostrazione. Lavoro, disegno, colori e sprite in ms per semiquadro mostrato, medio, e il peggiore del lavoro; "prima" è il ramo all'inizio del lavoro, compilato per il 68030 (sull'A1200 di serie: il primo gioco che apriva lo schermo, con lo stesso dipinto a righe):

| Macchina, momento | Semiquadri mostrati | Saltati | Sprite in ritardo | Lavoro medio / peggiore | Disegno | Colori | Sprite |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 68030, calma, prima | 826 | 428 | 198 | 17,4 / 74,0 | 10,9 | 4,3 | 8,8 |
| 68030, calma, dopo | 1015 | 250 | 27 | 11,9 / 63,7 | 9,5 | 3,8 | 4,0 |
| 68030, sboccio, prima | 291 | 178 | 100 | 18,0 / 64,1 | 14,6 | 11,2 | 4,4 |
| 68030, sboccio, dopo | 308 | 176 | 95 | 18,9 / 69,6 | 14,3 | 8,5 | 4,4 |
| 68030, petali, prima | 254 | 222 | 100 | 25,5 / 84,6 | 12,7 | 4,3 | 15,8 |
| 68030, petali, dopo | 295 | 183 | 142 | 22,1 / 74,6 | 10,9 | 3,8 | 10,2 |
| A1200 di serie, calma, prima | 237 | 378 | 148 | 111,6 / 319,5 | 62,7 | 22,4 | 56,5 |
| A1200 di serie, calma, dopo | 248 | 373 | 116 | 72,8 / 276,4 | 56,5 | 15,7 | 27,2 |
| A1200 di serie, sboccio, prima | 125 | 199 | 58 | 104,3 / 355,4 | 77,6 | 54,4 | 23,4 |
| A1200 di serie, sboccio, dopo | 151 | 239 | 64 | 96,8 / 392,1 | 84,7 | 31,1 | 22,9 |
| A1200 di serie, petali, prima | 103 | 206 | 84 | 187,2 / 398,1 | 65,9 | 21,6 | 107,6 |
| A1200 di serie, petali, dopo | 100 | 200 | 83 | 134,0 / 343,0 | 64,5 | 15,4 | 65,7 |

La partita di riferimento intera sul 68030 dà ancora `8007f19c`, prima e dopo; "prima" qui è già compilato per il 68020, con il livello di debug:

| Momento | Semiquadri mostrati | Saltati | Sprite in ritardo | Lavoro medio / peggiore |
| --- | --- | --- | --- | --- |
| calma, prima | 6577 | 3327 | 1455 | 18,2 / 78,1 |
| calma, dopo | 8359 | 1968 | 180 | 11,7 / 70,2 |
| sboccio, prima | 1488 | 1094 | 448 | 23,8 / 83,6 |
| sboccio, dopo | 1571 | 1012 | 508 | 20,8 / 77,1 |
| petali, prima | 869 | 685 | 335 | 26,9 / 94,8 |
| petali, dopo | 983 | 576 | 406 | 22,0 / 81,7 |
| cambio di stagione, prima | 1155 | 1471 | 439 | — |
| cambio di stagione, dopo | 1158 | 1039 | 251 | — |

Sull'A1200 di serie la partita intera dà anch'essa `8007f19c`, ma non finisce in 900 s emulati: il core recupera al più tre semiquadri a giro, e con giri da 75–140 ms il gioco lì va più piano del tempo vero. Dopo il lavoro, in tutta la partita: nella calma 3844 semiquadri mostrati e 5532 saltati, 1634 sprite in ritardo, lavoro medio 72,2 ms e peggiore 297; nello sboccio 104,6 ms, nei petali 126,3.

Nella calma sul 68030 gli sprite in ritardo sono passati da 198 a 27 in un minuto e il lavoro medio da 17,4 a 11,9 ms, sotto il budget di 20; i semiquadri saltati restano, perché il disegno del campo, 9,5 ms in media, si somma a sprite e colori e nei semiquadri in cui cambiano celle supera i 20 ms. Sull'A1200 di serie il lavoro medio della calma è sceso di un terzo, ma resta quasi quattro volte il budget: il disegno pesa più di tutto il resto insieme. Le sonde di misura, tolte prima dei commit, dicevano dove: sul 68020 un'ema ricomposta costa 25 ms, comporre le celle cambiate 10 ms e scriverle 15 ms, a ogni semiquadro le pile delle celle 3,6 ms, la lista delle celle cambiate 3,7 ms e gli sprite del campo 4,7 ms.

**Le proposte**, per cambi grandi che l'utente deve decidere. Le prime tre, il blitter per le celle, il blitter con la maschera e i bitplane interleaved, sono state approvate e fatte ("Il blitter", sotto); le altre restano proposte.

- **Il blitter per le celle.** Oggi ogni cella cambiata si compone in Fast RAM, o in Chip RAM sull'A1200 di serie, e si scrive con il c2p in tutti e due i buffer: due c2p per cella. Il blitter può copiare la cella dal buffer appena mostrato a quello nascosto (6 piani, 40×40: circa 6 × 40 × 3 parole), in parallelo con la CPU, che intanto prepara gli sprite; un `QBlit` o un'attesa del blitter prima del cambio di buffer. Sull'A1200 di serie toglie metà del costo della scrittura delle celle; con `BLTPRI` acceso il blitter ruba alla CPU tutti i cicli liberi della Chip RAM, e lì la CPU legge il codice dalla Chip RAM: va misurato, con e senza. Lo stesso vale per il ripristino del dipinto sotto il pannello di debug e per le cifre dell'ema.
- **Il blitter con la maschera (cookie-cut)** per i fiori: servono i fiori a piani con la loro maschera, in Chip RAM (circa 42 fiori × 7 fotogrammi × 1,2 KB a piano), e la Chip RAM dell'A1200 di serie non ne ha. Con i dipinti letti dal disco (sotto) sì.
- **I bitplane interleaved per tutto lo schermo.** Le righe dei 6 piani una dopo l'altra (modulo = 5 righe): un blit con la maschera copre i 6 piani in una sola operazione invece di sei, e la CPU scrive una cella con un solo puntatore che avanza. Costi: l'esportatore scrive i dipinti già a piani interleaved, o il c2p di riga scrive nell'ordine nuovo (`planar.rs`, il c2p in assembler, `Planes::write`); con `AllocBitMap` e `BMF_INTERLEAVED` lo schermo resta del sistema; il copper non cambia, i puntatori dei piani li scrive il sistema. È il prerequisito delle due proposte sopra.
- **Il doppio playfield.** AGA hires interlacciato con 2 × 4 piani: dietro il dipinto e il velo, davanti il campo, la coppia nel campo, l'ema e i numeri.
  - I colori: il playfield 2 sceglie il suo banco con `PF2OF` in `BPLCON3` (per esempio 16 colori da 16 a 31), il playfield 1 usa 0–15, con lo 0 trasparente; gli sprite restano su 224–255 con `BPLCON4`. Il copper ricarica a fasce i 16 colori del dipinto, come oggi, ma ogni fascia ne vede 16 invece di 32, più i fissi; davanti 15 colori e il trasparente, per i fiori di una stagione, la carta e l'inchiostro: oggi i fiori ne hanno 18 più i 3 della brina, quindi servirebbe una famiglia di colore in meno, o i colori che cambiano a fasce anche davanti.
  - Il guadagno: il dipinto non si ripristina più sotto le celle né sotto l'ema, e il velo non si ridisegna; una cella che si svuota è una cella di zeri nei piani davanti. Il campo e l'ema si possono spostare sopra il dipinto (parallasse) cambiando solo i puntatori o lo scorrimento di un playfield.
  - Il costo in DMA: hires a 640 pixel sono 160 cicli di colore per riga. Con `FMODE` = 3 (64 bit) un piano costa 10 cicli per riga: 6 piani 60 cicli, 8 piani 80; restano alla CPU e al blitter 100 cicli invece di 80, il 20 % in meno nelle righe dello schermo. Con `FMODE` a 32 bit un piano costa 20 cicli: 6 piani 120, 8 piani tutti i 160, che non si può. Il doppio playfield a 8 piani chiede quindi `FMODE` = 3, e sull'A1200 di serie, dove la CPU legge anche il codice dalla Chip RAM, rallenta tutto il resto; a 4 + 3 piani (7) i cicli sono 70, e davanti restano 7 colori.
  - Il velo: oggi è nel dipinto, nei colori della fascia. Dietro un doppio playfield lo si tiene nel dipinto (costa solo colori della fascia, come ora), o lo si fa davanti con un retino di un colore semitrasparente simulato, che con 15 colori costa uno di quelli.
  - La qualità: un'anteprima statica della primavera, fatta con l'esportatore vero, 16 colori per fascia di 32 righe e lo stesso retino di oggi, accanto al dipinto di adesso, è in `doppio/confronto-intero.png` e `doppio/confronto-zoom.png` tra i file consegnati. I rosa dell'albero e il velo sono un poco più piatti, il resto quasi uguale. La simulazione è ottimista: non toglie le 4 righe di ricarica di ogni fascia.
  - Le varianti miste: il doppio playfield solo nelle fasce del campo, cambiando `BPLCON0` dal copper (il campo occupa quasi tutta l'altezza, quindi serve a poco); o il dipinto a 6 piani com'è e il campo su un terzo piano di sprite riusati, che l'AGA non ha.
- **I dipinti dal disco.** I quattro dipinti del giardino sono 526 KB dei 685 dell'eseguibile, in Chip RAM sull'A1200 di serie. Leggerli dal disco al cambio di stagione libera circa 390 KB di Chip RAM, quanto serve per i fiori a piani con la maschera; costa qualche secondo di floppy a schermo spento, o meno da disco fisso.
- **`FMODE` e `BLTPRI`**: `FMODE` si legge con una Kickstart vera (sopra); `BLTPRI` si misura con le celle copiate dal blitter. Se il sistema lascia `FMODE` a 32 bit, i 6 piani prendono 120 dei 160 cicli di ogni riga, e scriverlo a 64 bit dal nostro copper ne libererebbe 60 per la CPU dell'A1200 di serie, che lì legge anche il codice: è la prima misura da fare su una macchina vera.

**Stato, 15 dicembre 2026: il blitter.** Sullo stesso ramo, dopo che l'utente ha approvato le prime tre proposte qui sopra. Le altre, il doppio playfield e i dipinti dal disco, restano proposte.

- **Il livello di debug con D.** A e D non spostano più la coppia, restano le frecce; D fa il giro del livello di debug. W gira, S scende e Q gira all'indietro, come prima: restano senza le loro compagne di WASD.
- **I bitplane interleaved.** Lo schermo si apre con `SA_Interleaved`: in una riga i 6 piani stanno uno dopo l'altro, 480 byte per riga. Non è servito toccare altro: il sistema scrive da sé il modulo nella lista del copper, il c2p scrive attraverso `BytesPerRow` e i puntatori dei piani della BitMap, e l'esportatore e la decompressione lavorano su righe chunky, che non vedono la disposizione dei piani. Il gioco controlla all'apertura che i due buffer siano davvero interleaved. Le catture del campo e dell'ema sono uguali pixel per pixel a prima.
- **Il campo con il blitter.** Una cella cambiata si copia dal buffer mostrato, se lì c'è già com'è, o si rifà: il dipinto sotto il campo, a piani in Chip RAM, poi un blit con la maschera (cookie-cut, D = A·B + ¬A·C) per ogni fiore della pila, su tutti i 6 piani insieme. Le copie di parole intere leggono solo A (due cicli per parola invece di quattro): una cella sono due parole intere e mezza, 8 cicli per riga di un piano invece di 12. L'ema è divisa in due parti, le nicchie con le anteprime e la carta con il punteggio, che si rifanno una alla volta; le cifre sono immagini con la maschera, con una parola in più per lo spostamento. Il modello del blitter in `blitter.rs` fa gli stessi blit sul Mac, e le prove li confrontano con il campo composto in chunky di prima.
- **CPU e blitter insieme.** I blit di un fotogramma vanno in una coda (`blits.rs`) e al sistema con un solo `QBlit`: la routine del nodo (`call.s`) fa partire il blit dopo nell'interrupt del blitter, e la pulizia manda un segnale al task. La CPU intanto scrive i colori e prepara gli sprite del semiquadro dopo, e aspetta il segnale con `Wait` solo prima del cambio di buffer: nessuna attesa attiva.
- **La Chip RAM.** Il dipinto chunky sotto il campo e sotto l'ema, il campo composto e l'immagine dell'ema non ci sono più; al loro posto il dipinto a piani sotto il campo (86 KB) e sotto l'ema, e le immagini con la maschera dei fiori aperti e in bocciolo, della brina e dei fiori portati via (25 immagini da 2,8 KB) e delle cifre. Gli altri fotogrammi, nascita e rotazione, sono solo della coppia, sugli sprite. L'anello della decompressione sta nel buffer mostrato, nero mentre si dipinge. Sull'A1200 di serie, con lo schermo aperto, restano 103 KB di Chip RAM invece di 26.
- **Gli sprite più leggeri.** Nella calma i semiquadri lenti erano quelli in cui la coppia o i quadrati di atterraggio avevano un'immagine nuova: fino a 10 e 14 ms sul 68030. Il fiore ora va dai pixel indicizzati ai piani con una chiamata del c2p per riga, senza l'immagine chunky, e il quadrato di atterraggio è una maschera di bit fissa messa nei piani del suo colore. Il giro dei petali usa lo stesso c2p per riga.
- **Lo sboccio un passo per fotogramma**: i colori, poi le immagini dei fiori portati via, solo dei tipi della raffica, una per fotogramma: l'inizio di uno sboccio costava fino a 80 ms sul 68030. Le righe in cui il copper carica un altro banco si ricontano solo quando cambia il programma, non quando cambiano solo i valori dei colori: i colori dello sboccio costano la metà.
- **La coppia al mezzo pixel.** La coppia che scivola o gira si sposta di mezzo pixel hires, 35 ns, il passo più fine degli sprite AGA (il bit `SH0` di `SPRxCTL`), cioè un quarto di pixel lowres. In verticale le righe sono già le mezze righe del semiquadro interlacciato. Più fotogrammi di rotazione non li ho fatti: ognuno chiede una riga in più alla tavola dei fiori di ogni stagione (11 KB in chunky, nella Chip RAM sull'A1200 di serie) e una conversione in più per fiore a ogni rotazione, proprio dove gli sprite costavano di più.
- **`BLTPRI`** si accende con l'argomento `NASTY` per la durata della coda, e si spegne alla fine.

Le misure nella partita di riferimento intera, in Copperline con la ROM AROS; "prima" è il ramo prima di questo lavoro (le stesse partite di "Spingere l'A1200"). Lavoro, disegno, colori, sprite e attesa dei blit in ms, medi; il disegno, i colori e l'attesa nei giri che disegnano, uno su due:

| Macchina, momento | Semiquadri mostrati | Saltati | Sprite in ritardo | Lavoro medio / peggiore | Disegno | Colori | Sprite | Attesa dei blit |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 68030, calma, prima | 8359 | 1968 | 180 | 11,7 / 70,2 | 9,6 | 3,8 | 3,9 | — |
| 68030, calma, dopo | 10 404 | 122 | 34 | 7,1 / 30,4 | 3,8 | 0,3 | 2,1 | 4,1 |
| 68030, sboccio, prima | 1571 | 1012 | 508 | 20,8 / 77,1 | 15,9 | 8,8 | 4,9 | — |
| 68030, sboccio, dopo | 2058 | 435 | 198 | 11,8 / 36,6 | 6,9 | 2,3 | 3,4 | 4,5 |
| 68030, petali, prima | 983 | 576 | 406 | 22,0 / 81,7 | 13,1 | 3,9 | 9,3 | — |
| 68030, petali, dopo | 1442 | 254 | 245 | 12,6 / 40,5 | 4,1 | 0,3 | 6,3 | 3,5 |
| A1200 di serie, calma, prima | 3844 | 5532 | 1634 | 72,2 / 297,0 | 61,2 | 15,7 | 24,8 | — |
| A1200 di serie, calma, dopo | 4048 | 5313 | 1740 | 40,4 / 112,5 | 19,6 | 2,8 | 15,0 | 11,6 |
| A1200 di serie, sboccio, prima | 1101 | 1692 | 427 | 104,6 / 454,5 | 97,6 | 33,1 | 23,9 | — |
| A1200 di serie, sboccio, dopo | 1173 | 1542 | 338 | 53,3 / 178,4 | 43,5 | 8,8 | 11,2 | 11,7 |
| A1200 di serie, petali, prima | 464 | 904 | 320 | 126,3 / 423,2 | 73,2 | 16,0 | 54,7 | — |
| A1200 di serie, petali, dopo | 517 | 952 | 355 | 78,4 / 186,5 | 21,3 | 3,1 | 36,3 | 11,9 |

La partita dà `8007f19c` su tutte e due le macchine.

"Colori", prima, comprendeva il cambio di buffer; dopo, il cambio è nell'attesa dei blit. Sul 68030, nella calma, i semiquadri saltati sono passati da 1968 a 122 (l'1,2 % di quelli della calma) e gli sprite in ritardo da 180 a 34; in un minuto dall'avvio della dimostrazione 5 saltati su 1289. Non è ancora "senza salti": i giri peggiori, fino a 30 ms, sono quelli in cui una coppia atterra e nello stesso giro cambiano l'ema, il banco e le immagini degli sprite. Nello sboccio e nei petali gli sprite in ritardo restano, 198 e 245: arrivano tardi quando il giro prima ha superato il semiquadro, e la coppia con loro. Per tenerla sempre puntuale bisognerebbe scrivere la coppia prima di tutto il resto anche quando le catene si rifanno di corsa, o dare ai petali un tetto di lavoro per semiquadro.

Dove va il tempo sull'A1200 di serie, nella calma, in un giro che disegna (ms): tick del core 8,2; il disegno, cioè le pile delle celle, le celle cambiate e la scelta dei blit, 19,6; i colori 2,8; gli sprite 15,0; l'attesa dei blit 11,6. Il blitter lavora mentre la CPU fa colori e sprite, ma lì la CPU legge il codice dalla Chip RAM e i due si dividono gli stessi cicli, già pochi con 6 piani hires: l'attesa resta, anche dopo 18 ms di colori e sprite. Il lavoro medio della calma è sceso da 72,2 a 40,4 ms, il doppio del budget di 20.

`BLTPRI` sull'A1200 di serie, nella stessa partita, acceso (`NASTY`) e spento:

| Momento | Lavoro medio / peggiore, spento | acceso | Disegno, spento / acceso | Attesa dei blit, spento / acceso |
| --- | --- | --- | --- | --- |
| calma | 40,4 / 112,5 | 41,3 / 129,0 | 19,6 / 22,2 | 11,6 / 11,5 |
| sboccio | 53,3 / 178,4 | 53,8 / 164,8 | 43,5 / 44,9 | 11,7 / 11,5 |
| petali | 78,4 / 186,5 | 79,2 / 189,3 | 21,3 / 24,6 | 11,9 / 11,8 |

Acceso, il blitter non finisce prima in modo che conti, e la CPU, che lavora in Chip RAM, rallenta: resta spento.

Trovato durante il lavoro: l'errore 10 del backend (sezione 8) torna con una scrittura in un elemento di un array `static mut`; le sonde di misura, tolte prima dei commit, lo hanno aggirato con un puntatore passato da `core::hint::black_box`. Non è un errore nuovo.

**Stato, 16 dicembre 2026: la Kickstart 3.1 e il cambio di buffer nostro.** Sullo stesso ramo. L'utente ha deciso di restare sul playfield singolo: il doppio playfield resta un confronto sul ramo `feat/amiga-dual`. Il riferimento delle misure diventa una Kickstart 3.1 vera (40.068 per A1200), e la ROM AROS deve continuare a bastare.

- **La ROM fuori dal repository.** La Kickstart è coperta da copyright e il suo percorso è personale: non sta né nei file né nei commit. `make` la prende dalla variabile d'ambiente `KICKSTART`, vuota per difetto, e la passa a Copperline come ROM (`KICKSTART=... make game-demo`); Copperline la accetta anche sulla riga di comando. `a1200.toml` non ha più la riga `rom` da riempire. Le configurazioni con la ROM usate per le misure stanno fuori dal repository.
- **Che cosa cambia con la Kickstart 3.1.** Lo schermo, il copper, gli sprite, il blitter con `QBlit` e la partita funzionano senza toccare il gioco, e l'impronta è `8007f19c` sulle due macchine. Un errore sì: `ChangeScreenBuffer` cambia i puntatori dei bitplane nelle liste del sistema ma non vi ricopia la `UCopList`, come fa la ROM AROS, quindi il salto alla nostra lista non cambiava mai, e i colori nuovi arrivavano sullo schermo solo quando si riscriveva la lista mostrata, una volta su due (visto in una cattura dei registri del chipset con `--waveform`). Il cambio di buffer nostro, sotto, lo corregge.
- **`ChangeScreenBuffer` costa con la ROM AROS, non con la Kickstart.** L'attesa prima del cambio, con la coda dei blit, è di 4,1 ms nella calma sul 68030 e di 11,6 sull'A1200 di serie con AROS, di 1,1 e 1,3 con la Kickstart; con il cambio nostro scende a 1,1 e 1,5 con AROS e resta uguale con la Kickstart. Il cambio costava quindi circa 3 ms sul 68030 e 10 sull'A1200 di serie con AROS, e quasi niente con la Kickstart: conferma l'ipotesi che la ROM AROS rifaccia le liste del copper a ogni cambio.
- **Il cambio di buffer dalle liste del copper.** Il gioco non chiama più `ChangeScreenBuffer` (`hooks.rs`, `Display::swap`). La `DspIns` del ViewPort dice dove cominciano le sue istruzioni nella lista del semiquadro lungo e in quella del corto (`CopLStart`, `CopSStart`): lì il gioco trova i `MOVE` dei sei puntatori dei bitplane e quelli del salto alla nostra lista, e per cambiare buffer ne riscrive i valori, 14 parole per lista. Ogni lista tiene la sua riga, quella del corto una più in basso: la parità è giusta anche se un giro salta un semiquadro. Prima si aspetta la coda dei blit, e si scrive fuori dalle righe in cui il copper legge quei `MOVE` (dalla riga 40 alla 44 con AROS, dalla 41 alla 44 con la Kickstart): il buffer arriva intero con il semiquadro dopo, o con questo se il copper non li ha ancora letti, e il buffer di prima si ridisegna dopo il vertical blank. Se il sistema rifà le sue liste, per esempio portando lo schermo davanti, il gioco se ne accorge e ritrova i posti. La ricerca è una funzione pura con le sue prove sul Mac. Le `LOFCprList` e `SHFCprList` della View la ROM AROS non le riempie, la `DspIns` sì: da lì ora si legge anche `FMODE`, che con AROS è `$F` e con la Kickstart `$3`.
- **Perché non nella nostra lista**, come chiedeva il brief: il copper ci arriva alla prima riga dello schermo, al colour clock 20 circa, e i bitplane cominciano a leggere a `DDFSTRT`, `$38`. Dodici `MOVE` ne prendono 96 (misurato: 8 colour clock per `MOVE`): la prima riga partirebbe dai puntatori del sistema, e le altre ne erediterebbero lo spostamento. Le liste del sistema scrivono i puntatori una riga prima, e sono già due, una per semiquadro.
- **La calma senza salti sul 68030.** I giri lenti della calma erano tre cose insieme. La nascita e la rotazione della coppia rifacevano le immagini dei due fiori a ogni fotogramma, 7,4 ms sul 68030: ora, scelto il banco, tutti i fotogrammi dei due fiori si convertono in anticipo, uno per giro e solo se ci sta nel semiquadro, e nascere e girare li copiano. Quando una coppia atterra i tick del core prendono da 8 a 11 ms: quel giro passa il fotogramma al giro dopo, una volta sola, se di solito il disegno sta nel semiquadro (sul 68030 sì, sull'A1200 di serie no). Dopo un semiquadro saltato le catene della coppia e dei quadrati si preparano e si scrivono prima dei petali, che costano di più: la coppia non arriva più tardi con loro. "In ritardo" ora conta solo la coppia e i quadrati.

La stessa partita di riferimento, intera, con lo stesso eseguibile di prima di questo lavoro, con la ROM AROS e con la Kickstart 3.1. Lavoro in ms per semiquadro mostrato, medio e peggiore; "attesa" è l'attesa della coda dei blit con il cambio di buffer, nei giri che disegnano:

| Macchina, momento | Mostrati, AROS / Kickstart | Saltati | In ritardo | Lavoro medio / peggiore, AROS | Kickstart | Attesa, AROS / Kickstart |
| --- | --- | --- | --- | --- | --- | --- |
| 68030, calma | 10 404 / 10 756 | 122 / 25 | 34 / 2 | 7,1 / 30,4 | 5,5 / 26,2 | 4,1 / 1,1 |
| 68030, sboccio | 2058 / 2335 | 435 / 171 | 198 / 69 | 11,8 / 36,6 | 9,8 / 30,5 | 4,5 / 1,3 |
| 68030, petali | 1442 / 1565 | 254 / 111 | 245 / 108 | 12,6 / 40,5 | 10,3 / 36,8 | 3,5 / 0,4 |
| 68030, cambio di dipinto | 1157 / 1157 | 794 / 546 | 308 / 324 | 75,2 | 72,4 | 5,8 / 2,7 |
| A1200 di serie, calma | 4048 / 4498 | 5313 / 4858 | 1740 / 1396 | 40,4 / 112,5 | 32,6 / 132,9 | 11,6 / 1,3 |
| A1200 di serie, sboccio | 1173 / 1170 | 1542 / 1527 | 338 / 164 | 53,3 / 178,4 | 46,1 / 182,9 | 11,7 / 1,3 |
| A1200 di serie, petali | 517 / 528 | 952 / 982 | 355 / 322 | 78,4 / 186,5 | 70,5 / 173,4 | 11,9 / 1,3 |
| A1200 di serie, cambio di dipinto | 1159 / 1161 | 1961 / 1941 | 760 / 693 | 191,1 | 182,0 | 12,1 / 2,1 |

Il dipinto nuovo si decomprime e si converte in 2,41 s sul 68030 con tutte e due le ROM, e si copia nell'altro buffer in 182–186 ms; sull'A1200 di serie il contatore del rapporto satura a 6,06 s, quindi ci vuole almeno tanto. Chip RAM libera con lo schermo aperto sull'A1200 di serie: 102 928 byte con AROS, 293 192 con la Kickstart; sul 68030 quasi uguale, 1,36 MB. Con la Kickstart nel rapporto non compaiono "Corrupt memory list" né "Memory freed twice"; con AROS non comparivano più già prima. Con la Kickstart `DIWSTRT` è `$2C81`, l'origine degli sprite che il gioco usava già, 128 e 44. Corretto il 16 dicembre: qui avevo scritto che la coppia cadeva giusta anche con la Kickstart, guardata nelle catture. Non era vero: con la Kickstart gli sprite non si vedevano (sopra, "`FMODE`"), e le catture che avevo guardato erano con AROS. Le misure di questa sezione con la Kickstart valgono per il lavoro della CPU, che scriveva le catene lo stesso, non per il DMA degli sprite.

Prima e dopo questo lavoro, nella stessa partita, con le due ROM:

| Macchina, ROM, momento | Mostrati, prima / dopo | Saltati | In ritardo | Lavoro medio / peggiore, prima | dopo | Attesa, prima / dopo |
| --- | --- | --- | --- | --- | --- | --- |
| 68030, Kickstart, calma | 10 756 / 10 801 | 25 / 0 | 2 / 0 | 5,5 / 26,2 | 5,8 / 16,5 | 1,1 / 0,8 |
| 68030, Kickstart, sboccio | 2335 / 2339 | 171 / 171 | 69 / 0 | 9,8 / 30,5 | 10,5 / 33,1 | 1,3 / 1,2 |
| 68030, Kickstart, petali | 1565 / 1658 | 111 / 16 | 108 / 0 | 10,3 / 36,8 | 10,0 / 35,8 | 0,4 / 0,4 |
| 68030, AROS, calma | 10 404 / 10 767 | 122 / 0 | 34 / 0 | 7,1 / 30,4 | 5,9 / 16,5 | 4,1 / 0,9 |
| 68030, AROS, sboccio | 2058 / 2334 | 435 / 175 | 198 / 0 | 11,8 / 36,6 | 10,6 / 31,1 | 4,5 / 1,2 |
| 68030, AROS, petali | 1442 / 1648 | 254 / 27 | 245 / 3 | 12,6 / 40,5 | 10,2 / 35,0 | 3,5 / 0,4 |
| A1200 di serie, Kickstart, calma | 4498 / 4482 | 4858 / 4883 | 1396 / 1353 | 32,6 / 132,9 | 34,0 / 135,5 | 1,3 / 1,5 |
| A1200 di serie, Kickstart, sboccio | 1170 / 1173 | 1527 / 1543 | 164 / 10 | 46,1 / 182,9 | 47,6 / 174,4 | 1,3 / 1,4 |
| A1200 di serie, Kickstart, petali | 528 / 509 | 982 / 954 | 322 / 180 | 70,5 / 173,4 | 71,0 / 173,5 | 1,3 / 1,4 |
| A1200 di serie, AROS, calma | 4048 / 4405 | 5313 / 4859 | 1740 / 1839 | 40,4 / 112,5 | 35,0 / 137,4 | 11,6 / 1,5 |
| A1200 di serie, AROS, sboccio | 1173 / 1177 | 1542 / 1546 | 338 / 217 | 53,3 / 178,4 | 49,4 / 191,4 | 11,7 / 1,5 |
| A1200 di serie, AROS, petali | 517 / 533 | 952 / 1008 | 355 / 242 | 78,4 / 186,5 | 73,4 / 179,0 | 11,9 / 1,5 |

La partita dà `8007f19c` sulle due macchine con le due ROM. Sul 68030, nella calma, i semiquadri saltati sono 0 su circa 10 800 con tutte e due le ROM, e il giro peggiore è di 16,5 ms; la coppia non è mai in ritardo nella calma e nello sboccio, e nei petali 3 volte con AROS. Nello sboccio i salti restano, circa 170: lì il giro peggiore è il disegno delle celle nei colori dello sboccio, fino a 17 ms. Sull'A1200 di serie il lavoro resta sopra i 30 ms: con la Kickstart il cambio di buffer nostro non cambia quasi niente, con AROS toglie 10 ms di attesa, ma i semiquadri che avanzano vanno alla coppia che si rifà dopo i salti. La coppia lì arriva ancora in ritardo, perché tutto il giro supera il semiquadro. La Chip RAM libera sull'A1200 di serie scende di 24 KB, a 78 552 byte con AROS e 268 816 con la Kickstart: 15 KB sono le immagini della coppia preparate in anticipo.

**Stato, 16 dicembre 2026: i quadrati col blitter.** Sullo stesso ramo, su richiesta dell'utente. I quadrati di atterraggio passano dagli sprite 1 e 7 al campo, disegnati dal blitter (sezione 4, "I quadrati nel campo"), la coppia ha tutti e 15 i colori del suo banco, e i canali 1 e 7 restano liberi per il passo dopo: i banchi di colore per fiore e uno strato in più. Lungo la strada una correzione: con la Kickstart 3.1 gli sprite non si vedevano, perché il sistema lascia `FMODE` a `$3`, sprite larghi 16, e il DMA leggeva le nostre catene a 64 bit come pezzi vuoti; ora la nostra lista scrive i bit degli sprite larghi in cima (sezione 2, "`FMODE`").

- **Colore: una maschera e un blocco pieno, non un'immagine per tono.** Le due vie misurate: un'immagine a 6 piani per ogni tono (14 posti, 14 × 1440 byte, un blit per cella come per un fiore) o una maschera sola con il colore messo piano per piano (un blit per piano, 12 in tutto, con la funzione logica che scrive uno o zero dove c'è la maschera). Una prova nel gioco, 20 ripetizioni di 2 celle, dice per cella: quadrato con la maschera e il blocco pieno 1,36 ms sul 68030 e 1,94 sull'A1200 di serie con la Kickstart (1,39 e 2,10 con AROS); un fiore 1,67 e 2,31; la sola copia dal dipinto 0,71 e 1,09; il quadrato piano per piano 1,66 e 3,66 (1,75 e 4,33 con AROS). La maschera con il blocco pieno costa come la via per piani in memoria, 8,6 KB, e meno della metà del tempo sull'A1200 di serie, dove ogni blit in più costa l'attesa del blitter.
- **Lo spessore.** I lati verticali restano di 2 pixel hires (sezione 4).
- **Quando compare.** Le celle dei quadrati si compongono per prime nel giro che segue il tick in cui la coppia cambia colonna o atterra. Dal tick al semiquadro che lo mostra, nella partita intera, sul 68030 con la Kickstart: 1 semiquadro 1092 volte, 2 1953 volte, 3 179 volte, 4 o più 98 volte; con AROS quasi uguale. Uno o due semiquadri è il passo del campo a 25 Hz; tre o più sono i giri in cui l'atterraggio passa il fotogramma al giro dopo, come per la coppia. Sull'A1200 di serie quasi sempre 4 o più, perché lì il giro supera il semiquadro.
- **Le righe alterne** che l'agente della qualità vedeva in Copperline, quadrati e fiori a righe una sì e una no: non è un errore della parità delle catene. Le catture native di Copperline tessono due semiquadri in un quadro, e se tra i due la coppia o un quadrato si sposta si vedono le due posizioni a righe alterne. Nei semiquadri presi uno per uno, con le due ROM, la coppia ferma è piena in due semiquadri di fila, e i quadrati del blitter sono uguali nei due. L'unico difetto vero trovato è quello della Kickstart, sopra.

La partita di riferimento intera, prima e dopo, sulle due macchine con le due ROM. Lavoro in ms per semiquadro, medio e peggiore:

| Macchina, ROM, momento | Mostrati, prima / dopo | Saltati | In ritardo | Lavoro, prima | Lavoro, dopo |
| --- | --- | --- | --- | --- | --- |
| 68030, Kickstart, calma | 10 807 / 10 853 | 0 / 2 | 0 / 0 | 5,8 / 16,5 | 5,8 / 19,3 |
| 68030, Kickstart, sboccio | 2336 / 2341 | 173 / 172 | 0 / 0 | 10,5 / 30,8 | 10,4 / 30,6 |
| 68030, Kickstart, petali | 1656 / 1656 | 19 / 19 | 0 / 0 | 10,1 / 35,0 | 9,8 / 32,9 |
| 68030, AROS, calma | 10 756 / 10 801 | 0 / 3 | 0 / 0 | 6,0 / 16,6 | 5,9 / 20,0 |
| 68030, AROS, sboccio | 2331 / 2336 | 179 / 175 | 0 / 0 | 10,6 / 31,4 | 10,6 / 31,2 |
| 68030, AROS, petali | 1649 / 1650 | 27 / 24 | 2 / 0 | 10,2 / 38,5 | 10,0 / 32,9 |
| A1200 di serie, Kickstart, calma | 4473 / 4591 | 4874 / 4742 | 1360 / 1157 | 34,3 / 136,4 | 31,5 / 129,9 |
| A1200 di serie, Kickstart, sboccio | 1170 / 1168 | 1553 / 1542 | 15 / 8 | 48,6 / 186,0 | 47,8 / 166,8 |
| A1200 di serie, Kickstart, petali | 513 / 546 | 961 / 1025 | 175 / 163 | 72,3 / 175,8 | 69,3 / 163,1 |
| A1200 di serie, AROS, calma | 4448 / 4585 | 4899 / 4803 | 1784 / 1778 | 35,3 / 135,7 | 32,5 / 132,5 |
| A1200 di serie, AROS, sboccio | 1152 / 1170 | 1519 / 1540 | 210 / 203 | 49,7 / 188,1 | 49,7 / 155,2 |
| A1200 di serie, AROS, petali | 524 / 513 | 997 / 978 | 236 / 213 | 74,9 / 181,1 | 71,1 / 175,3 |

"Prima" è il gioco con la correzione di `FMODE` e i quadrati ancora sugli sprite. La partita dà `8007f19c` sulle due macchine con le due ROM. Sull'A1200 di serie il lavoro medio scende di 2–3 ms nella calma, perché non si scrivono più le catene di due canali a ogni semiquadro, e la coppia è meno spesso in ritardo. Sul 68030 la calma ha ora 2 o 3 semiquadri saltati su circa 10 800, e il giro peggiore sale da 16,5 a 19–20 ms: è l'atterraggio, che ora nello stesso giro ridisegna i due fiori posati, cancella i due quadrati di prima e disegna i due nuovi, circa 4 ms di blitter in più. Chip RAM libera con lo schermo: 448 byte in meno sul 68030; sull'A1200 di serie 7 KB in più, 85 448 byte con AROS e 275 712 con la Kickstart, perché le catene dei canali 1 e 7 pesavano più delle maschere.

**Stato, 16 dicembre 2026: i fiori che sparivano al cambio di stagione.** L'utente, sull'ADF dei quadrati con la Kickstart 3.1 sul 68030: dopo un cambio di stagione le coppie si appoggiavano su celle che sembravano vuote. Il core era giusto (`8007f19c`): i fiori c'erano nel gioco ma non sullo schermo. La causa: il dipinto nuovo si scrive in tutti e due i buffer, ma solo il buffer che si ridisegnava dimenticava che cosa aveva sopra; l'altro diceva di avere ancora le sue celle, e ogni cella rimasta uguale si copiava da lì, cioè dal solo dipinto, poi il secondo buffer copiava il primo. Lo stesso per l'ema. Veniva dal disegno col blitter (`181bbfd`): il gioco di prima, che componeva le celle con la CPU, non lo aveva, visto nelle catture dopo il secondo cambio di stagione della partita di riferimento con le due ROM. Ora tutti e due i buffer dimenticano celle ed ema quando si scrive il dipinto (`blitter::Buffers`, con la sua prova).

**Stato, 16 dicembre 2026: i banchi di colore per fiore, l'esportatore.** `hirahira-assets` scrive `sprites-<stagione>.hhb`: per i sei fiori e la brina, 15 colori a 24 bit scelti con il k-means in Oklab su tutti i fotogrammi del fiore, e i fotogrammi già nei quattro piani degli sprite uniti, compressi (`banks.rs`, circa 15 KB a stagione). I fiori arrivano da una sola funzione, `banks::flowers`, che per ora prende le celle ridotte di `blossoms.rs`, con il contorno nel colore più scuro del fiore. Gli altri asset escono uguali byte per byte. Il gioco non li legge ancora.

**Stato, 16 dicembre 2026: i banchi per fiore nel gioco.** Sullo stesso ramo, dal progetto approvato dall'utente.

- **I banchi nel copper.** Dopo l'ultima fascia del campo la lista carica i 7 banchi della stagione nei colori 64–175 (`BPLCON3` banchi 2–5, senza i trasparenti), una volta per semiquadro: servono solo agli sprite nel campo, e i registri li tengono fino al semiquadro dopo. La lista passa da circa 800 a circa 1100 istruzioni (`MAX_INSTRUCTIONS`).
- **Il banco della coppia** è `OSPRM` in `BPLCON4`: 4 + il tipo del fiore. In cima alla lista e all'inizio di ogni fascia c'è un'attesa con un `MOVE BPLCON4` (`SPLITS`, 18 posti); a ogni semiquadro il gioco riscrive in tutte e due le liste solo quelle parole (`Program::split_banks`, `Display::poke`). Due fiori uguali: un banco. Due fiori diversi uno sopra l'altro: il banco di sopra dalla cima, e quello di sotto dalla prima riga del fiore di sotto, con la parità della riga del semiquadro (`sprites::pair_banks`). Se quella riga cade nelle righe in cui la fascia ricarica i suoi colori, il cambio arriva dopo la ricarica: qualche riga in alto del fiore di sotto può avere ancora il banco di sopra. Non l'ho visto nelle catture e non l'ho misurato.
- **Due fiori diversi sulle stesse righe** (la coppia orizzontale, e a metà di una rotazione) prendono il ripiego (b): il banco fuso da 240 di prima, scelto con `Bank::choose` quando nasce una coppia di due tipi, con i fotogrammi convertiti colore per colore. È l'unico momento in cui il gioco sceglie colori durante la partita, e capita spesso: nella partita di riferimento il 61 % dei semiquadri con la coppia (sul 68030 4295 su 7069), 378 coppie. Nei tre semiquadri prima che il banco fuso sia pronto la coppia prende il banco del perno (circa 60 semiquadri sul 68030, 106–137 sull'A1200 di serie). Il cambio a metà riga (a), con la coppia ferma, non è stato provato.
- **Le immagini.** `sprites-<stagione>.hhb` ha un flusso compresso per fotogramma; al cambio di stagione il gioco carica i 7 banchi, e decomprime solo il fotogramma che la coppia mostra, quando cambia (960 byte, circa 2300 volte in una partita). Tutti i fiori decompressi al cambio di stagione, 40 KB nel Canvas, che sull'A1200 di serie è Chip RAM, non ci stavano con la ROM AROS (correzione del 16 dicembre 2026: non è `OpenScreen` che libera due volte un blocco; con la ROM AROS in Copperline ogni `AllocMem` che non trova posto finisce con l'avviso «Memory freed twice», anche uno da 3 MB con la memoria quasi tutta libera, e la lista dei blocchi liberi era coerente subito prima); un fiore intero alla volta faceva saltare 400 semiquadri della calma sul 68030.
- **I colori dello sboccio** riscrivevano tutta la lista del copper a ogni passo, e la lista più lunga raddoppiava i semiquadri saltati dello sboccio sul 68030: ora, se cambiano solo i colori dello sboccio e del banco del gioco, nella lista che non si vede si scrivono solo le loro parole.
- **Gli asset nuovi** del ramo `feat/amiga-qualita` sono uniti: i banchi si scelgono sulle celle a pieno colore di `cells/blossoms-<stagione>.png`, come sono nel file, con la maschera, le mezzetinte e il contorno dei fiori del campo.

Le misure, partita di riferimento, impronta `8007f19c` su tutte e due le macchine con tutte e due le ROM, 0 differenze nel copper; prima è `cefbaf9`, con il banco fuso per ogni coppia:

| | 68030 Kickstart | 68030 AROS | A1200 di serie Kickstart | A1200 di serie AROS |
| --- | --- | --- | --- | --- |
| calma, saltati | 6 → 17 | 6 → 19 | 4825 → 4976 | 4934 → 5085 |
| calma, coppia in ritardo | 0 → 0 | 0 → 0 | 1161 → 1465 | 1697 → 1782 |
| calma, lavoro medio e peggiore | 6,2 e 20,2 → 7,9 e 26,2 ms | 6,4 e 20,6 → 8,0 e 26,3 ms | 33,6 e 107,6 → 39,7 e 112,5 ms | 35,0 e 129,1 → 41,2 e 132,0 ms |
| sboccio, saltati | 199 → 189 | 212 → 210 | 1525 → 1551 | 1537 → 1561 |
| cambio di stagione, saltati; dipinto | 491 → 766; 2,57 s | 608 → 802; 2,58 s | 1893 → 1960; 6,25 s | 1918 → 1989; 6,25 s |
| Chip RAM libera con lo schermo | 1 364 048 → 1 361 648 | 1 361 024 → 1 358 624 | 273 224 → 244 248 | 82 960 → 53 976 |

Nella calma la coppia costa circa 1,5 ms in più a semiquadro sul 68030: il fotogramma decompresso quando cambia e le parole di `BPLCON4`. Sull'A1200 di serie la Chip RAM cala di 29 KB: i 70 KB dei quattro `sprites-*.hhb` stanno nell'eseguibile, che lì è in Chip RAM, meno i fotogrammi convertiti che non servono più.

**Stato, 16 dicembre 2026: il banco a metà riga, ramo `feat/amiga-celle48`.** Prova approvata dall'utente, in quattro passi.

- **Passo 1, il cambio a metà riga.** Un `MOVE BPLCON4` dopo un'attesa a metà riga cambia il banco di `OSPRM` per il resto della riga anche con gli sprite uniti e larghi 64, con tutte e due le ROM. Il punto: il `MOVE` scrive 4 colour clock dopo l'attesa, e il banco nuovo si vede dal pixel hires `4 × at − 248` (`copper::SWITCH_ORIGIN`). La prima misura, su tre cambi soli, dava `4 × at − 256`: 8 pixel di troppo, visti poi nelle catture come un pezzo del fiore di destra col banco di quello di sinistra. La misura giusta viene dalla cattura VCD dei registri di Copperline (`--waveform`), confrontata con lo schermo dello stesso semiquadro.
- **Passo 2, le celle larghe 48** (`f35e390`): tra due fiori vicini restano almeno 9 pixel vuoti (sezione 2).
- **Passo 3, i banchi riga per riga.** L'esportatore salva per ogni riga di ogni fotogramma il primo e l'ultimo pixel disegnato (`sprites-*.hhb` versione 2, 77 407 byte in tutto, prima 70 025). Il gioco fa un piano per semiquadro (`sprites::plan`): il banco di sinistra all'inizio di ogni riga, e sulle righe con due fiori diversi il cambio su un punto della griglia di 8 pixel nel vuoto tra loro, ad almeno un pixel da tutti e due. I cambi che non stanno nei posti fissi della lista (l'inizio di ogni fascia, e tre posti dentro la ricarica) vanno in blocchi in una Chip RAM a parte, in una pagina di 64 KB; ogni posto salta con `COP2LC`/`COPJMP2` al suo blocco o al ritorno, e il gioco cambia solo la metà bassa del salto. I blocchi si scrivono prima del vertical blank nell'area che il copper non legge; dopo restano le parole dei posti fissi e i salti. Tre errori trovati nelle catture e corretti: il ritorno del blocco prima della riga 256 del fascio saltava l'attesa della riga 255, e il copper ricaricava subito le fasce 14 e 15 (`Program::resume`); il punto 8 pixel più a destra (passo 1); e con le catene in ritardo gli sprite restano quelli di prima per un semiquadro, mentre i banchi nuovi arrivavano subito: ora aspettano che il fascio passi la coppia (`World::release_banks`).
- **Passo 4, togliere il banco fuso: non fatto.** Restano righe senza punto: fiori aperti o girati di 30° e 60° che si toccano o lasciano meno di un colour clock libero, a metà rotazione. Su tutte le pose (6 fotogrammi, 360°, 32 mezzi pixel, le 30 coppie di tipi diversi, 4 stagioni, 2 parità: 16 588 800 pose) 74 384 hanno almeno una riga senza punto, al più 6 righe; mai coi fotogrammi 1–3 (bocciolo, un terzo, due terzi), il più spesso tra 40° e 70° e tra 110° e 140°. Fianco a fianco e fermi (fotogrammi 0–3) c'è sempre un punto; il fotogramma girato di 60° messo a 0° no, in autunno per i tipi 2 e 5 a 2 mezzi pixel su 32. Quando una riga non ha punto la coppia prende il banco fuso, se è pronto.

Le misure, partita di riferimento, impronta `8007f19c` su tutte e due le macchine con tutte e due le ROM, 0 differenze nel copper; "prima" è `9ce28dc`:

| | 68030 Kickstart | 68030 AROS | A1200 di serie Kickstart | A1200 di serie AROS |
| --- | --- | --- | --- | --- |
| semiquadri col banco fuso | 4295 → 43 | 4239 → 44 | 2380 → 16 | 2322 → 22 |
| banco fuso non pronto | 61 → 2 | 59 → 1 | 106 → 1 | 137 → 0 |
| calma, saltati (coppia in ritardo) | 17 (0) → 21 (19) | 19 (0) → 26 (22) | 4976 (1465) → 4886 (1461) | 5085 (1782) → 4984 (1751) |
| calma, lavoro medio e peggiore | 7,9 e 26,2 → 7,1 e 25,1 ms | 8,0 e 26,3 → 7,2 e 25,2 ms | 39,7 e 112,5 → 41,5 e 175,4 ms | 41,2 e 132,0 → 43,2 e 180,9 ms |
| sboccio, saltati | 189 → 116 | 210 → 148 | 1551 → 1542 | 1561 → 1558 |
| petali, saltati | 84 → 40 | 101 → 47 | 959 → 1018 | 969 → 950 |
| cambio di stagione, saltati | 766 → 809 | 802 → 846 | 1960 → 2035 | 1989 → 2068 |
| Chip RAM libera con lo schermo | 1 361 648 → 1 339 656 | 1 358 624 → 1 336 632 | 244 248 → 211 496 | 53 976 → 21 120 |

Il copper: la lista passa da 961 a 1087 istruzioni (2178 parole); ogni posto ne esegue 6 in più per il salto e il ritorno, e i cambi nei blocchi sono in media 5,9 a semiquadro con la coppia sul 68030, al più 36. Nessun cambio arriva tardi per il conto del tempo del copper. Sul 68030 la calma ha 19–22 semiquadri con la coppia in ritardo, prima 0: dopo un semiquadro saltato il piano si rifà prima delle catene; non si vede il banco sbagliato, perché i banchi aspettano le catene. Sull'A1200 di serie la Chip RAM cala di altri 27 KB, l'eseguibile più grande (assets e codice) e i salti, 3,3 KB; il lavoro peggiore della calma sale di 50–63 ms.

**Stato, 16 dicembre 2026: l'A1200 di serie**, stesso ramo. Ottimizzazioni per il 68EC020 a 14 MHz con 2 MB di sola Chip RAM, misurate prima di scegliere, dal costo più grande; le celle da 48 e il banco fuso restano come sono. I passi, ciascuno con le sue misure nel commit:

- i tempi di debug sopra 6,06 s erano tagliati lì (`micros` andava in saturazione): i cambi di stagione dell'A1200 di serie duravano fino a 15 s;
- gli asset dal disco ("Dal disco", sezione 5), con la tavola dei fotogrammi già a piani al cambio di stagione e il World non più costruito sulla pila;
- le righe degli sprite copiate quattro parole alla volta, e scritte in Chip RAM a long;
- la decompressione in assembler, in un buffer scorrevole;
- niente copie a ogni semiquadro della lista degli sprite, delle pile delle celle e del piano dei banchi;
- `memcpy` e `memset` nostri in `call.s`, a long, al posto di quelli deboli di compiler_builtins: su m68k un `u32` è allineato a 2, e quelli copiavano quasi sempre a byte o a parole spostate. Da soli erano circa un quinto della calma sul 68020;
- le pile delle celle confrontate con un codice a long per strato: gli strati sono tutti byte, e il backend li leggeva e confrontava un byte alla volta, con una chiamata per cella.

Le misure, partita di riferimento, impronta `8007f19c` su tutte e due le macchine con tutte e due le ROM; "prima" è `b64f42a` con le misure corrette, "dopo" è `d32ccbb`. Il lavoro conta anche le attese, il WaitTOF prima di disegnare e il blitter alla fine:

| | 68030 Kickstart | 68030 AROS | A1200 di serie Kickstart | A1200 di serie AROS |
| --- | --- | --- | --- | --- |
| calma, saltati (coppia in ritardo) | 10 (10) → 0 (0) | 19 (19) → 0 (0) | 4817 (1494) → 3985 (1124) | 4901 (1844) → 4201 (1722) |
| calma, lavoro medio e peggiore | 7,1 e 25,1 → 4,2 e 18,4 ms | 7,2 e 25,3 → 4,3 e 18,6 ms | 41,1 e 181,2 → 21,4 e 99,1 ms | 43,1 e 181,1 → 22,6 e 103,8 ms |
| sboccio, lavoro medio | 10,2 → 7,6 ms | 10,3 → 7,7 ms | 49,5 → 38,6 ms | 50,8 → 39,7 ms |
| petali, lavoro medio | 11,0 → 7,5 ms | 11,2 → 7,6 ms | 78,6 → 52,2 ms | 79,0 → 53,9 ms |
| cambio di stagione, peggiore | 3,5 → 1,8 s | 3,5 → 1,8 s | 15,4 → 5,5 s | 15,6 → 5,6 s |
| dipinto, decompressione e c2p | 2,36 → 0,91 s | 2,37 → 0,92 s | 10,9 → 2,2 s | 11,1 → 2,3 s |
| Chip RAM libera con lo schermo | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 212 216 → 628 248 | 21 848 → 437 880 |

La calma dell'A1200 di serie resta sopra i 20 ms del semiquadro, e salta ancora circa quattro semiquadri su dieci (prima cinque): il gioco disegna un semiquadro su due, e il giro che disegna, sulla CPU, costa più di un semiquadro. Nel profilo della calma, dopo questi passi, il disegno (sprite del campo, pile delle celle, confronto con quello che c'è) e la preparazione della coppia (piano dei banchi, catene) sono i costi più grandi, poi il core e la ROM. Tra due compilazioni con lo stesso codice e i dati spostati la calma media è cambiata di 1 ms: differenze più piccole tra due passi non sono sicure.

**Stato, 17 dicembre 2026: l'A1200 di serie, secondo giro**, stesso ramo, da un profilo nuovo della calma (Kickstart 3.1, fotogrammi 2850–3149: il disegno un quarto della CPU, la preparazione della coppia un sesto, `memcpy` un undicesimo). I passi, ciascuno con le sue misure nel commit:

- le pile delle celle direttamente dalla partita (`look::field_cells`, `field::stack_cell`), senza la lista degli sprite con le coordinate dello schermo da cui si ritrovava la cella di ogni sprite: due terzi del disegno sul 68020. La lista tiene solo le anteprime dell'ema; una prova gioca 20 000 tick e confronta le due strade a ogni tick;
- le pile vuotate e confrontate sul posto: copiate per valore passavano da `memcpy`, più di un millisecondo a disegno;
- i 15 banchi delle coppie di due tipi scelti al cambio di stagione, invece che a ogni coppia nuova nel giro che disegna; la coppia legge i fotogrammi dove sono stati decompressi, senza copiarli;
- se il giro finisce dopo il vertical blank, le catene per il semiquadro che si aspetta si fanno mentre si aspetta: si rifacevano dopo il vertical blank, prima delle catene, e quasi tutti quei semiquadri arrivavano tardi;
- il task a priorità 21 durante la partita (ADR 0024).

Provati e lasciati: una cache degli sprite del campo per scena con una chiave di eventi e fasi (fuori dal gioco il 56 % dei tick, rifaceva 7594 disegni su 7994), e una cache del piano dei banchi spostato di righe (la coppia cambia colonna o mezzo pixel quasi a ogni semiquadro, e i punti di cambio stanno su una griglia di 8 pixel: 100 colpi su 6250). Il rumore della disposizione del codice, misurato spostando `_start` di 8, 20 e 50 `NOP`: circa 0,1 ms sulla calma media.

Le misure, partita di riferimento, impronta `8007f19c` su tutte e due le macchine con tutte e due le ROM; "prima" è `cb34b0a`, "dopo" è `cbbe24c`:

| | 68030 Kickstart | 68030 AROS | A1200 di serie Kickstart | A1200 di serie AROS |
| --- | --- | --- | --- | --- |
| calma, saltati | 0 → 0 | 0 → 0 | 3985 → 2549 | 4201 → 2742 |
| calma, coppia in ritardo | 0 → 0 | 0 → 0 | 1124 → 495 | 1722 → 616 |
| calma, lavoro medio e peggiore | 4,2 e 18,4 → 3,6 e 16,9 ms | 4,3 e 18,6 → 3,7 e 17,2 ms | 21,4 e 99,1 → 15,0 e 92,1 ms | 22,6 e 103,8 → 15,8 e 95,2 ms |
| sboccio, lavoro medio | 7,6 → 6,8 ms | 7,7 → 6,9 ms | 38,6 → 33,0 ms | 39,7 → 33,2 ms |
| petali, lavoro medio | 7,5 → 6,8 ms | 7,6 → 6,9 ms | 52,2 → 43,5 ms | 53,9 → 44,8 ms |
| Chip RAM libera con lo schermo | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 628 248 → 625 512 | 437 880 → 435 144 |

La calma media dell'A1200 di serie sta sotto i 20 ms, ma salta ancora circa un semiquadro su quattro: il giro che disegna costa circa 21 ms (i tick 6, il disegno 7,5, gli sprite del semiquadro dopo 5, i colori e l'attesa del blitter 2–3), quello che non disegna circa 11. La coppia in ritardo resta quasi solo nei semiquadri dopo un salto in cui il giro finisce troppo vicino al vertical blank per rifare le catene prima. Per non saltare più serve dividere il lavoro del giro che disegna tra i due semiquadri, o toglierne ancora tre o quattro millisecondi.

**Stato, 17 dicembre 2026: l'A1200 di serie, terzo giro**, stesso ramo, da un profilo nuovo della calma su `c4e1322` (Kickstart 3.1, fotogrammi 2850–3149). Nei semiquadri più pesanti, circa 33 ms, pesavano la preparazione della coppia (12–14 ms, più della metà nel piano dei banchi) e la scrittura dei banchi nel copper (4–7 ms), più del disegno. Il piano costava in media 4,1 ms a chiamata, fino a 11: circa 140 µs a riga per 28 righe. Sul 68020 dell'A1200 di serie le istruzioni e i dati sono tutti in Chip RAM, e un giro lungo costa quasi solo le letture. I passi, ciascuno con le sue misure nel commit:

- il piano guarda i due fiori come due "corsie", la riga dell'immagine che scende di due a riga, senza iteratori: 4,1 → 2,8 ms a chiamata;
- le pile delle celle si rifanno solo se cambiano le celle della partita (`look::CellsKey`: il campo, le celle della raffica, i quadrati d'arrivo); `field::advance` dice quante celle ha portato e quante ne restano, e un buffer che ha già le celle composte non si ripassa. Nella partita di riferimento le celle cambiano nel 63 % dei disegni della calma: il guadagno è nello sboccio, −3 ms;
- il piano guarda riga per riga solo dove due fiori di banchi diversi stanno sulle stesse righe; altrove salta da un bordo di un fiore all'altro, perché tra due bordi conta solo la prima riga con un fiore e l'ultima: 2,8 → 1,6 ms a chiamata. Una prova confronta il piano con quello di prima su 100 000 coppie a caso, anche con righe vuote dentro i fiori.

Provati e lasciati:

- una cache dei piani spostati di righe pari e di colonne della griglia: un colpo su cinque, e copiare i piani costava più di quanto risparmiava;
- un piano non inline: più lento;
- dividere il disegno tra i due semiquadri: nel semiquadro che non disegna, dopo il cambio di buffer, il buffer di dietro prendeva le celle già composte, che lì non cambiano, e il disegno dopo faceva solo quelle nuove. Il semiquadro senza disegno saliva di 1,8 ms, quello che disegna scendeva solo di 0,8, e i ritardi crescevano: sull'A1200 di serie blitter e CPU si dividono la stessa Chip RAM, e spostare i blit non toglie lavoro.

Il ritardo della partita non cambia: nessun passo sposta lavoro da un semiquadro all'altro.

Le misure, partita di riferimento, impronta `8007f19c` su tutte e due le macchine con tutte e due le ROM; "prima" è `c4e1322`, "dopo" è `5fc9ea4`:

| | 68030 Kickstart | 68030 AROS | A1200 di serie Kickstart | A1200 di serie AROS |
| --- | --- | --- | --- | --- |
| calma, saltati | 0 → 0 | 0 → 0 | 2549 → 2064 | 2742 → 2199 |
| calma, coppia in ritardo | 0 → 0 | 0 → 0 | 495 → 129 | 616 → 180 |
| calma, lavoro medio e peggiore | 3,6 e 16,9 → 3,3 e 16,6 ms | 3,7 e 17,2 → 3,5 e 16,8 ms | 15,0 e 92,1 → 13,5 e 88,1 ms | 15,8 e 95,2 → 14,0 e 88,9 ms |
| sboccio, lavoro medio | 6,8 → 6,3 ms | 6,9 → 6,4 ms | 33,0 → 29,7 ms | 33,2 → 30,3 ms |
| petali, lavoro medio | 6,8 → 6,5 ms | 6,9 → 6,6 ms | 43,5 → 44,1 ms | 44,8 → 45,1 ms |
| Chip RAM libera con lo schermo | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 625 512 → 622 584 | 435 144 → 432 216 |

Misurati a parte i giri della calma con la Kickstart, con i tempi delle parti: il semiquadro che non disegna sopra i 19 ms scende dal 16 al 7 % (mediana 4 ms, 90° percentile da 26 a 16 ms), quello che disegna resta sopra i 19 ms nel 44 % dei casi (mediana 16 ms, 90° percentile da 32 a 28 ms). Il giro che disegna costa in media 18,6 ms: il disegno 6,9, gli sprite del semiquadro dopo 5,2, i tick 2,0, le catene dopo il vertical blank 1,8, l'attesa del blitter 1,4, i colori 1,1. Per non saltare più bisogna togliere al giro che disegna ancora 4–5 ms, soprattutto nel disegno delle celle che cambiano e nei banchi della coppia (`Program::pair` e `write_pair`, circa 2 ms a semiquadro). Il core non è stato toccato.

**Stato, 17 dicembre 2026: l'A1200 di serie, quarto giro**, stesso ramo, da un profilo nuovo della calma su `e948ea2` (Kickstart 3.1, fotogrammi 2850–3149). Il giro che disegna costava in media 17,6 ms: il disegno 6,7, gli sprite del semiquadro dopo 5,4, i tick 1,9, le catene dopo il vertical blank 1,4, l'attesa del blitter 1,2, i colori 0,8. Nel disegno pesavano le pile delle celle rifatte tutte quando cambiava qualcosa, il confronto di tutte le 78 celle e l'ema ridisegnata a ogni giro; fuori dal disegno `memcmp` di `compiler_builtins`, circa 14 istruzioni a byte, e `amiga_call`, che a ogni chiamata di sistema azzera e carica un blocco di quattordici registri. I passi, ciascuno con le sue misure nel commit:

- il fascio e l'EClock letti senza il blocco dei registri: `VPOSR` e `VHPOSR` direttamente, l'EClock con `hirahira_read_eclock` in `call.s`;
- le pile delle celle si rifanno solo dove cambia il byte della cella nella partita, più le celle dei contorni della coppia (`field::Cells`, che prende il posto di `look::CellsKey`). Una prova gioca 20 000 tick a caso e confronta a ogni tick le pile con quelle rifatte da zero;
- il disegno confronta solo le celle segnate come cambiate, per ognuno dei due buffer;
- l'ema e i quadrati d'arrivo si rifanno solo se cambiano il punteggio o le due coppie dopo;
- `memcmp` e `bcmp` in assembler, un long alla volta. Non con `CMPM`: con quell'istruzione Copperline fermava il tempo emulato a metà partita, e il 68030 non finiva;
- le chiamate di sistema di ogni semiquadro (`WaitTOF`, `QBlit`, `Wait`, `Forbid`, `GetMsg`, `ReadJoyPort` e le altre che usano al più d0, d1, a0 e a1) passano da `hirahira_call4`, che salva solo a6;
- il gioco si compila con `opt-level` 3 invece di 2 (`GAME_OPT_LEVEL` nel `Makefile`; la prova resta a 2). L'eseguibile passa da 167 a 201 KB, la Chip RAM libera scende di 33 KB; sull'A1200 di serie la calma salta un quarto di semiquadri in meno. Il target di Cargo ora è uno per `opt-level`: llc prende il bitcode più recente, e tornando a un `opt-level` già compilato prendeva senza dirlo quello dell'altro;
- se mentre si preparano le catene prima del vertical blank ne passa un altro, si preparano ancora una volta: prima si rifacevano dopo il vertical blank, e la coppia arrivava tardi. Nei petali la coppia in ritardo si dimezza.

Provati e lasciati:

- leggere la partita cella per cella a ogni disegno, invece di confrontare i byte: più lento, 6,7 → 8,2 ms nel disegno;
- `opt-level` `s`: l'eseguibile pesa 147 KB, ma la calma salta 1799 semiquadri invece di 1234;
- funzioni e cicli allineati a 4 byte (`--align-all-functions=2 --align-loops=4` di llc): nessuna differenza oltre il rumore.

**Il rumore della disposizione del codice è più grande di quanto detto nel secondo giro.** Spostare `_start` di 8, 20 o 50 `NOP` sposta il codice di un multiplo di 4 byte, e cambia poco. Con uno spostamento di 2 byte modulo 4 la calma dell'A1200 di serie cambia di circa 25 semiquadri saltati su 1000–1400 e di circa 10 coppie in ritardo. Il gioco a `opt-level` 3 è stato misurato con cinque disposizioni: 943–971 saltati con la Kickstart e 1138–1161 con AROS, contro 1234–1282 e 1404–1446 a `opt-level` 2 con quattro disposizioni. Le differenze più piccole di queste tra due passi non sono sicure.

Le misure, partita di riferimento, impronta `8007f19c` su tutte e due le macchine con tutte e due le ROM; "prima" è `e948ea2`, "dopo" è `5f6b4df`:

| | 68030 Kickstart | 68030 AROS | A1200 di serie Kickstart | A1200 di serie AROS |
| --- | --- | --- | --- | --- |
| calma, saltati | 0 → 0 | 0 → 0 | 2064 → 940 | 2199 → 1160 |
| calma, coppia in ritardo | 0 → 0 | 0 → 0 | 129 → 24 | 180 → 46 |
| calma, lavoro medio e peggiore | 3,3 e 16,6 → 2,7 e 13,9 ms | 3,5 e 16,8 → 2,8 e 13,9 ms | 13,5 e 88,1 → 10,0 e 71,7 ms | 14,0 e 88,9 → 10,4 e 72,6 ms |
| sboccio, lavoro medio | 6,3 → 5,8 ms | 6,4 → 5,8 ms | 29,7 → 25,9 ms | 30,3 → 26,4 ms |
| petali, lavoro medio | 6,5 → 5,8 ms | 6,6 → 5,9 ms | 44,1 → 36,8 ms | 45,1 → 38,8 ms |
| cambio di stagione, saltati e coppia in ritardo | 620 e 0 → 366 e 0 | 661 e 0 → 501 e 0 | 1665 e 157 → 1530 e 11 | 1701 e 221 → 1610 e 291 |
| Chip RAM libera con lo schermo | 1 339 656 → 1 339 656 | 1 336 632 → 1 336 632 | 622 584 → 591 776 | 432 216 → 401 408 |

Misurati a parte i giri della calma con la Kickstart, con i tempi delle parti (le misure cominciano dal primo passo, che cambia la lettura dell'EClock): il giro che disegna scende da 17,6 a 12,9 ms in media, la mediana da 16 a 12 ms, il 90° percentile da 27 a 20 ms; sopra i 19 ms dal 41,5 al 18,4 % dei casi. Le parti, prima e dopo: il disegno 6,7 → 3,4 ms, gli sprite del semiquadro dopo 5,4 → 5,0, le catene dopo il vertical blank 1,4 → 1,4, i tick 1,9 → 1,3, l'attesa del blitter 1,2 → 1,0, i colori 0,8 → 0,6. Il giro che non disegna scende da 8,3 a 7,5 ms. La media è sotto i 15 ms dell'obiettivo, il 90° percentile no: per portarlo sotto i 19 ms bisogna togliere ancora 1–2 ms ai giri più pesanti, dove cambiano molte celle insieme, atterra una coppia, e il core fa i tick più lunghi (`Game::step` fino a 23 ms). Il core non è stato toccato.

Con AROS, sull'A1200 di serie, nel cambio di stagione la coppia arriva in ritardo in circa 290 semiquadri su 1160 (prima 221; con `opt-level` 3 senza l'ultimo passo, 316). Non viene dal lavoro del gioco. In 319 dei 1158 semiquadri del cambio l'attesa del vertical blank finisce in un semiquadro della stessa parità di quello prima: la successione lungo-corto dell'interlacciato salta un passo, e le catene pronte sono per la parità sbagliata. Con la Kickstart succede 3 volte, con AROS sul 68030 una. Solo 123 di quei 319 vengono dopo un `LoadRGB32` del gioco: la causa in AROS non è trovata. Il ritardo è di un semiquadro, solo durante la dissolvenza tra due stagioni.

Il ritardo della partita non cambia: nessun passo sposta lavoro da un semiquadro all'altro.

**Cosa resta**, oltre ai passi 5–8:

- il passo 1 corretto: llc in CI e i due cancelli dell'impronta;
- i 2 o 3 semiquadri saltati della calma sul 68030 all'atterraggio, da quando i quadrati sono nel blitter: il disegno dei due quadrati nuovi si potrebbe spostare al giro dopo solo in quel giro, ma allora non comparirebbero con la coppia;
- il caso peggiore sotto i 20 ms sul 68030: comporre le celle con meno lavoro per riga (il backend m68k salva molti registri sulla pila), o spostare sugli sprite liberi anche i fiori che cadono dopo uno sboccio; misurare con la cache dati accesa come la lascia SetPatch su una Kickstart vera; poi la conferma in WinUAE;
- **sullo schermo hires** la calma senza salti sul 68030 e la coppia puntuale nello sboccio e nei petali ci sono ("La Kickstart 3.1 e il cambio di buffer nostro", sopra); restano i salti dello sboccio, circa 170 in una partita, e la cache dei dati da misurare su una scheda vera;
- sull'A1200 di serie, `FMODE` e `BLTPRI` misurati su una macchina vera (in Copperline `BLTPRI` non aiuta), e la calma senza salti: la media è di 10 ms, ma il giro che disegna supera ancora i 19 ms in quasi un caso su cinque ("L'A1200 di serie, quarto giro", sopra); con AROS la coppia in ritardo nel cambio di stagione, quando l'interlacciato salta un semiquadro; il doppio playfield, se l'utente lo sceglie;
- il cambio di dipinto senza la pausa di 0,44 s (0,9 s sul 68030, 2,2 s sull'A1200 di serie, dal 16 dicembre 2026): ora il dipinto si decomprime a righe, e le righe si possono spargere sui semiquadri mentre il vecchio si spegne;
- le animazioni del passo 5: i fiori che cadono dopo uno sboccio, sugli sprite riusati in verticale o nel campo se sono troppi (i petali e lo sboccio con la palette ci sono, sul ramo `feat/amiga-bloom`); alla fine dell'onda i dischi nel tono del velo restano qualche decimo di secondo, finché le celle si ricompongono 4 alla volta;
- sull'A1200 di serie, le immagini della coppia: lì un'immagine costa circa 15 ms e non avanza tempo per prepararle in anticipo, e la coppia arriva in ritardo dopo i salti;
- gli sprite con la Kickstart 3.1: `HSTART` e `VSTART` sono gli stessi di AROS e gli sprite cadono giusti; restano da provare `VideoControl` per il banco e `ChangeExtSpriteA`, per scrivere meno a mano, e se con la Kickstart la `UCopList` regge tutto il programma del copper senza il salto (con AROS no, e il gioco deve funzionare con tutte e due);
- i banchi per fiore: il cambio a metà riga in WinUAE e su una macchina vera (misurato solo in Copperline); le righe senza punto, che tengono il banco fuso (togliere il ripiego vorrebbe celle più larghe, o fiori aperti più stretti); la coppia in ritardo dopo un semiquadro saltato sul 68030, da quando il piano si rifà prima delle catene;
- audio, menu, pausa e impostazioni (passi 6 e 7).

## 11. Rischi e punti aperti

| Tema | Nota |
| --- | --- |
| Espansione minima | misurato al passo 4: un A1200 di serie gioca, a circa 12 fotogrammi al secondo con le celle di 20 pixel, 11 con gli sprite, e con il tempo del gioco giusto (sezione 10). Sullo schermo hires il gioco si compila per il 68020 e sull'A1200 di serie apre lo schermo con circa 100 KB di Chip RAM liberi; con il blitter il lavoro della calma è di circa 40 ms a semiquadro, il doppio del budget, e lì il gioco va più piano del tempo vero ("Il blitter"). Le ottimizzazioni si decidono sul 68020 |
| Costo del disegno | sullo schermo hires il gioco va a circa 25 giri al secondo invece di 50, con il campo a 12,5 (sezione 10): il codice del backend m68k è lento con la cache dei dati spenta; il c2p è già in assembler. Prima, misurato al passo 4: con 8 bitplane il blitter non bastava, e il campo lo componeva la CPU (sezione 4); sullo schermo hires a 6 piani interleaved le celle e l'ema le fa il blitter, in parallelo con la CPU (sezione 10, "Il blitter"). Restano sopra i 20 ms gli sbocci grandi e l'onda di fine stagione, fino a 40 ms con le celle di 20 pixel |
| Dipinti a 160 colori | da approvare: le anteprime delle quattro stagioni sono state generate con il convertitore del passo 2. Sullo schermo hires i dipinti hanno 32 colori per fascia con il copper: la primavera in Copperline è uguale, pixel per pixel, al dipinto convertito, e quasi uguale all'anteprima dello studio |
| Musica a 4 canali | va riarrangiata: 3 canali per la musica e 1 per gli effetti |
| Una seconda base di codice | non c'è più: con la scelta di Rust il core è lo stesso delle altre piattaforme |
| Rust su m68k | il backend di LLVM del nightly sbaglia; con le nostre sette patch la prova e il gioco passano (sezione 8). Il gioco ne ha trovati tre nuovi: ne verranno altri, e l'impronta in Copperline è il cancello. Le patch vanno riapplicate a ogni nightly |
| La ROM AROS | il riferimento ora è la Kickstart 3.1, e il gioco deve funzionare con tutte e due (sezione 10, "La Kickstart 3.1 e il cambio di buffer nostro"). Con AROS `ChangeScreenBuffer` costava 3 ms a semiquadro sul 68030 e 10 sull'A1200 di serie, con la Kickstart non ricopiava la `UCopList`: il gioco ora cambia buffer da sé nelle liste del copper del sistema. Due comportamenti visti con la ROM AROS e aggirati nel gioco, senza `ChangeScreenBuffer` forse non più necessari ma non riprovati: il secondo buffer dello schermo nasceva con la lista del copper nera, e `LoadRGB32` cambia solo la lista del buffer mostrato. La palette si carica quindi due volte dopo i passi pieni delle fusioni. Per gli sprite, altri quattro: `ChangeExtSpriteA` blocca la macchina, `AllocSpriteDataA` non dà dati né sprite uniti, `VideoControl` non applica il banco degli sprite, e `DxOffset` e `DyOffset` sono zero; gli sprite si fanno quindi con una `UCopList` e catene scritte dal gioco (sezione 4). Con poca Chip RAM `OpenScreen` e `AllocScreenBuffer` liberano due volte lo stesso blocco e la macchina si ferma; il gioco ora lascia memoria a sufficienza. `FMODE` non sta nelle liste della View, ma in quelle della `DspIns` del ViewPort sì |
| Copperline è giovane | nato a giugno 2026: le misure importanti si confermano in WinUAE |
| La ROM | per giocare con una Kickstart vera serve una ROM comprata, per esempio con Amiga Forever di Cloanto. Né la ROM né il suo percorso vanno nel repository: `make` la prende dalla variabile d'ambiente `KICKSTART` |

## 12. Verifiche e correzioni rispetto al piano approvato

Verificato sul web il 15 dicembre 2026:

| Affermazione | Esito |
| --- | --- |
| `m68k-amigaos-gcc` di bebbo | giusta. Il repository è passato da GitHub a Codeberg e a `franke.ms/git`; l'immagine usata contiene la build di AmigaPorts con GCC 16.2 |
| Rust: niente target AmigaOS, backend m68k sperimentale, formato Hunk | giusta: c'è solo `m68k-unknown-none-elf`, tier 3; la prova e il gioco hanno trovato sette errori del backend, sei corretti da noi |
| ptplayer di Frank Wille, pubblico dominio | giusta: versione 6.4 del 26 giugno 2024 su Aminet, "released into the public domain", con un header C |
| vasm e vlink con licenza non commerciale | **corretta**: la licenza di novembre 2026 permette l'uso libero, vieta le versioni modificate e l'addestramento di modelli; i sorgenti non si scaricano più dal sito degli autori |
| vAmiga: solo A500, senza AGA | **corretta in parte**: emula A500, A1000 e A2000, con OCS ed ECS; niente AGA |
| FS-UAE: poco sviluppato | **corretta**: è attivo, con la 3.2.35 stabile e la 5.0 in prova a dicembre 2026 |
| WinUAE per accuratezza, debugger e profilazione | giusta; in più dalla 6.1.0 gira nativo su macOS per Apple Silicon |
| Amiberry per ogni giorno | sostituito da Copperline su proposta dell'utente; Amiberry c'è anche con Homebrew (`brew install --cask amiberry`, 8.5.0) |
| impostazioni in `ENVARC:HiraHira.prefs` | **corretta**: si legge da `ENV:` e si salva in `ENV:` e in `ENVARC:` |
| 6 tick ogni 5 fotogrammi | giusta: 50 × 6 / 5 = 60 |
| partita di riferimento con seme 2026 e 20 000 tick | giusta: è il test `the_same_seed_and_buttons_replay_the_same_game` del core, con i pulsanti dallo xorshift con seme 11 |
| campo di 120×240 pixel con celle di 20×20 | **corretta** sul ramo `feat/amiga-hires`: 240×480 con celle di 40×40, su 640×512 interlacciato. Prima giusta: 6 colonne × 12 righe visibili, con il dipinto a tutto schermo tagliato in 4:3. Per qualche ora, con il dipinto 16:9 intero tra le bande, le celle sono state di 16×16 e il campo di 96×192 |
| WHDLoad al passo 8 | tolto: con le sole chiamate di sistema non serve |
