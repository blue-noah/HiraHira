# Asset per Amiga 1200 AGA

Generati da `hirahira-assets amiga`: non modificarli a mano. Lo schermo è hires interlacciato PAL, 640 × 512 a 6 piani e 64 colori, con il copper che ricarica 32 colori del dipinto a fasce. Dipinti e tavole sono in chunky, compressi con un LZ nostro (`pack.rs` in `crates/hirahira_assets/src/amiga`, decodificatore `amiga/hirahira-amiga/src/unpack.rs`).

## La catena e i comandi

Tutto si prepara quando si fanno gli asset, nella massima qualità possibile: il costo è lì, non nel gioco.

1. **I modelli** (`make masters`, serve la GPU). L'esempio `amiga` di `hirahira_render` disegna ogni fiore, in ogni fotogramma, e le due brine con lo shader a pennellate del desktop: tessere tonde di 1280 pixel, 32 volte la cella, disegnate a 2560 e ridotte facendo la media in luce lineare con l'alfa premoltiplicata (4 campioni per pixel oltre all'orlo sfumato dello shader). Vanno in `assets/art/amiga/masters/`, PNG RGBA a 16 bit in luce lineare premoltiplicata con l'intestazione `masters.txt` (formato `hirahira-amiga-masters` alla versione 1, lato, supercampionamento, codifica). Sono circa 350 MB e non stanno nel repository; ci sta la loro impronta SHA-256, `assets/art/amiga/masters.sha256`, per sapere quando cambiano. Lo stesso comando ridisegna i font, `font-<misura>.png` e `.txt`.
2. **La riduzione** (`make amiga-assets`). `hirahira-assets amiga` riduce ogni tessera direttamente alla cella di 40 × 40 (`resample.rs`, `masters.rs`), in luce lineare con l'alfa premoltiplicata, con la stretta di 15/16 dei pixel PAL nella stessa passata: in orizzontale 34,1 pixel della tessera per pixel dello schermo, in verticale 32. Il filtro è quello che misura meglio per la famiglia (`amiga_choice`, sotto): per i fiori l'area esatta con un quarto di maschera di contrasto, per la brina Lanczos a tre lobi, per la brina semplice ancora l'area con un quarto di contrasto, per i dipinti Lanczos a tre lobi dalla sorgente.
3. **Le celle a pieno colore** (`cells/blossoms-<stagione>.png`, sotto): la maschera a un bit, le mezzetinte dell'orlo verso lo sfondo e il contorno.
4. **I colori e i file**: i 21 colori dei fiori della stagione, le tavole `.hhs`, le cifre, i font e i dipinti `.hhp`.

```sh
make assets          # 1 e 2 in ordine, più gli sfondi del desktop; FROST=simple sceglie la brina semplice
make masters         # solo i modelli e i font
make amiga-assets    # solo gli asset, dai modelli che ci sono
make assets-check    # rifà tutto in una cartella temporanea e dice quali file non corrispondono più
```

**Quando rifarli.** `make assets` quando cambiano i rig dei fiori o della brina, lo shader a pennellate, il renderer, i dipinti di `assets/art/backgrounds` o `assets/art/amiga`, o il codice di `hirahira_assets`. `make assets-check` lo dice: disegna di nuovo i modelli, confronta la loro impronta con `masters.sha256`, rifà gli asset e li confronta byte per byte con quelli del repository; esce con 1 e li elenca se qualcosa è cambiato. Gira in locale, non in CI. Lo stesso renderer sulla stessa macchina dà gli stessi byte; su un'altra GPU l'ultimo bit di qualche pixel dei modelli può cambiare, e con lui l'impronta.

Anteprime composte, fuori dal repository, con la scena di un `board.json`:

```sh
cargo run --release -p hirahira_assets --example amiga_preview -- assets/art assets/build/amiga <board.json> <cartella>
```

Le misure della catena: `amiga_choice` (filtri, maschera, cifre, dipinti, prima e dopo) e `amiga_quality` (stadio per stadio), in `assets/build/amiga-quality/README.md`.

Ogni `.jpeg` di `assets/art/backgrounds` diventa un dipinto: `mediterranean-spring.jpeg` non è nel repository, e il suo `.hhp` è stato fatto con una copia locale con i colori dei fiori di allora. `make assets-check` lo segnala come senza sorgente e non lo controlla.

**Un dipinto proprio per l'Amiga.** Se in `assets/art/amiga` c'è `<dipinto>.png` o `<dipinto>.jpeg`, con lo stesso nome del dipinto di `backgrounds`, si usa quello: per esempio una versione già in 4:3, che allora non si taglia. **Spostare il taglio**: `assets/art/amiga/crop.txt`, se c'è, ha una riga per dipinto, `<dipinto> <spostamento>`, da −1 (tutto a sinistra) a 1 (tutto a destra), 0 al centro; `#` comincia un commento:

```text
# il ciliegio in primavera sta a sinistra
garden-spring -0.4
```

## Pesi

| File | Byte | Flusso LZ / grezzo |
|------|-----:|-------------------:|
| `garden-spring.hhp` | 130 873 | 2,50 : 1 |
| `garden-summer.hhp` | 140 739 | 2,33 : 1 |
| `garden-autumn.hhp` | 133 026 | 2,46 : 1 |
| `garden-winter.hhp` | 110 437 | 2,97 : 1 |
| `mediterranean-spring.hhp` | 148 161 | 2,23 : 1 |
| `blossoms-<stagione>.hhs`, quattro | 11 071–11 859, 45 566 in tutto | 5,7–6,1 : 1 |
| `sprites-<stagione>.hhb`, quattro | 19 125–19 743, 77 407 in tutto | 2,3 : 1 |
| `digits.hhs` e `.metrics` | 620 e 60 | 12 : 1 |
| `font-12.planes` e `font-18.planes`, con i `.metrics` | 32 856 e 70 008, più 800 | non compressi |

Un dipinto grezzo è 640 × 512 = 327 680 byte. Dipinti, fiori e cifre fanno circa 710 KB: con circa 120 KB di codice stanno in un ADF (circa 860 KB utili). I font, 104 KB in piani, il gioco oggi non li carica.

## Schermo e colori

- **Dipinti**: a tutto schermo, senza bande. Un pixel PAL hires interlacciato è largo `(4/3) / (640/512) = 16/15` della sua altezza, quindi 640 × 512 riempiono un monitor 4:3: del 16:9 si tiene la parte centrale in 4:3, tutta l'altezza, e si tagliano i lati (o si sposta il taglio, sopra). Ridotto in luce lineare con Lanczos.
- **Il velo** sotto il campo è dipinto nel dipinto: la stessa formula del gioco su desktop (`mount.wgsl`), il colore `veil` della stagione al 38 % circa, un poco più denso agli angoli e lungo i bordi, sommato in sRGB. Anche l'ombra di kakejiku ed ema sul dipinto è nel dipinto.
- **La disposizione** sta in `crates/hirahira_assets/src/amiga/layout.rs`, lo stesso file che il gioco include: il campo è di 6 × 12 celle larghe 48 pixel e alte 40, 288 × 480, da x = 128 (su una parola) e dalla riga 16 alla 495; ogni fiore, 40 × 40, sta a 4 pixel dall'orlo sinistro della sua cella, così tra due fiori vicini restano almeno 9 pixel vuoti. Attorno il kakejiku, seta a spina di pesce nei tre toni della stagione con un filetto d'oro, il bastone in cima e il rullo in fondo laccati con i pomoli; a destra l'ema di legno venato (140 × 188 a x = 442), con il tetto, le due nicchie incise per le prossime coppie e la carta washi del punteggio, appeso con il cordino della stagione e il fiocco. Filetti e orli sono di 2 pixel, così in interlacciato non sfarfallano. Li disegna `mount.rs` e stanno nel dipinto: al gioco non costano nulla.
- **I colori della montatura** si quantizzano insieme al dipinto: l'inchiostro e la carta restano i colori 0–2, il resto (seta, oro, legno, lacca, cordino) prende il colore più vicino tra quelli del dipinto della sua riga, senza retinatura, e conta nella scelta di quei colori.
- **Il copper**: i colori 32–47 (gruppo A) e 48–63 (gruppo B) si ricaricano a turno ogni 32 righe di quadro, 16 fasce. Ci sono 17 insiemi da 16 colori. L'insieme 0 vive solo nella fascia 0, nel posto B; l'insieme k ≥ 1 si carica all'inizio della fascia k − 1, in A se k − 1 è pari e in B se è dispari, e vive nelle fasce k − 1 e k. In cima si caricano A ← 1 e B ← 0; nella fascia b (1–15) si ricarica il posto di b con l'insieme b + 1, e nelle prime 4 righe della fascia quel posto non si usa.
- **La scelta dei colori** è per tutte le fasce insieme (`copper.rs`): l'insieme 0 è il median cut della fascia 0; poi, fascia per fascia, l'insieme nuovo si sceglie con un k-means a gruppi in Oklab, in cui i pixel della fascia (senza le righe di ricarica) possono prendere l'insieme di prima e il nuovo, e quelli della fascia dopo, a peso ½, solo il nuovo. Ogni colore si arrotonda a 24 bit, come i registri AGA. Poi Floyd–Steinberg a serpentina a metà forza in Oklab: ogni pixel del dipinto sceglie solo tra i colori validi alla sua riga, mai tra 0–31.
- **Fiori e cifre** sono stretti di 15/16 in orizzontale, così sullo schermo tornano tondi: un fiore aperto è alto 36 pixel, 38 con il contorno. I modelli dei fiori sono tondi e la stretta si fa riducendo, lungo l'orizzontale dello schermo anche nei fotogrammi girati.
- **La maschera** dei fiori: un pixel si disegna se il fiore lo copre almeno per 0,35, la soglia che misura meglio con le mezzetinte. **Le mezzetinte dell'orlo** prendono il colore del fiore sopra lo sfondo che avrà sotto, il colore medio del campo velato del dipinto della stagione: `colore · α + sfondo · (1 − α)`.
- **I fiori** hanno un contorno di 2 pixel dentro la cella, solo a destra e sotto, come un'ombra: la copertura del fiore spostata a destra e in basso, decisa come il fiore, nel colore della media del 3 % più scuro dei pixel del posto, con le mezzetinte verso lo sfondo. I fiori con forme fini hanno modelli semplificati: lo dice l'esempio `amiga` di `hirahira_render`.
- **Nella tavola** ogni pixel prende il colore più vicino in Oklab; quelli dell'orlo, con un vicino vuoto o di contorno, solo tra i colori del loro posto, quelli che sono i più vicini per un pixel interno del fiore; il contorno anche tra quelli che sono i più vicini per almeno il 10 % del contorno del posto. Così una mezzatinta che cade vicino al colore di un altro fiore non lo prende, e i dettagli piccoli dentro il fiore, come gli stami, restano.
- **La brina** è la cella della colonna 6, riga 3, di ogni tavola, uguale in tutte le stagioni, e il gioco la usa così com'è. Il modello è il rig `FROST` del desktop disegnato dal renderer: un bocciolo chiuso coperto di brina, con la palla di ghiaccio alla base, i petali chiusi davanti e qualche cristallo. A 40 × 40 si ritocca (`retouch` in `blossoms.rs`): la luminosità si smussa sui vicini, si stira tra il 2 % più scuro e il 2 % più chiaro e prende tre toni di ghiaccio, ombra grigio-azzurra, azzurro pallido e bianco; i solchi tra i petali scendono di un tono, i cristalli sono bianchi; il contorno di 2 pixel è nell'ombra, pieno, senza mezzetinte. **La brina semplice** (`FROST_SIMPLE` dell'esempio `amiga`, pochi toni piatti già di ghiaccio) è pronta ma non scelta: `make assets FROST=simple`, o `hirahira-assets amiga … --frost simple`, la mette al posto della brina ritoccata; ogni pixel prende il tono di ghiaccio più vicino, senza ritocco.
- **I fiori per gli sprite** (`sprites-<stagione>.hhb`, `banks.rs`): gli stessi fiori, letti dalle celle a pieno colore di `cells/` come sono nel file, ognuno con il suo banco di 15 colori a 24 bit, scelti con il k-means in Oklab su tutti i suoi fotogrammi, e i fotogrammi nei quattro piani degli sprite uniti, 3 parole per piano e riga, con il primo e l'ultimo pixel disegnato di ogni riga, compressi con un flusso per fotogramma: il gioco carica i 7 banchi nel copper al cambio di stagione e decomprime solo il fotogramma che la coppia mostra, quando cambia.
- **Il punteggio** è in cifre a sette tratti di pennello, come sul desktop, alte 28 pixel, nei colori 0–2 (`digits.rs`). Ogni pixel prende, tra inchiostro, inchiostro a 2/3 e carta, il più vicino in Oklab all'inchiostro steso sulla carta per la sua copertura in luce lineare; la carta si disegna come alone da 1/5 di copertura. Più toni sull'orlo vorrebbero altri colori fissi per il testo: 3–31 sono di fiori, ghiaccio e sboccio, e cambiarli tocca il gioco.

| Indici | Colori |
|--------|--------|
| 0–2 | inchiostro pieno, inchiostro a 2/3 sulla carta, carta washi: cifre, lettere, montatura |
| 3–20 | i 18 colori dei fiori della stagione: 3 per posto con il median cut, rifiniti con un k-means in cui 0–2 e il ghiaccio restano fermi |
| 21–23 | il ghiaccio della brina, uguale in tutte le stagioni: bianco `#ECF4FA`, azzurro pallido `#B0CCE4`, ombra `#58708C`; anche i fiori lo usano |
| 24–31 | dello sboccio: li scrive il gioco, nel file sono neri |
| 32–47 | il gruppo A del dipinto, dal copper |
| 48–63 | il gruppo B del dipinto, dal copper |
| 224–255 | i due banchi degli sprite, fuori dai 64: li carica il gioco |

I colori dei fiori si scelgono sulle celle a pieno colore dei fotogrammi 0–5 della stagione, contorno e mezzetinte compresi.

## File

Tutti i numeri sono big-endian.

- `<dipinto>.hhp`: il dipinto con la montatura, in chunky compresso.

  | Byte | Contenuto |
  |------|-----------|
  | 0 | `HHPN` |
  | 4 | u16: versione, 1 |
  | 6 | u16: larghezza, 640 |
  | 8 | u16: altezza, 512 |
  | 10 | u16: righe di quadro per fascia, 32 |
  | 12 | u16: righe di ricarica, 4 |
  | 14 | u16: insiemi, 17 |
  | 16 | u16: il primo colore del dipinto, 32 |
  | 18 | u16: colori per gruppo, 16 |
  | 20 | u32: i byte del flusso LZ |
  | 24 | i colori 0–23, RGB a 8 bit: 72 byte |
  | 96 | gli insiemi, 17 × 16 colori RGB: 816 byte |
  | 912 | il flusso LZ dei 640 × 512 indici, un byte per pixel, valori 0–63 |

  I colori 3–23 sono quelli della stagione del dipinto: `garden-autumn` ha l'autunno, `mediterranean-spring` la primavera.
- `blossoms-<stagione>.hhs`, `digits.hhs`: le tavole, in chunky compresso.

  | Byte | Contenuto |
  |------|-----------|
  | 0 | `HHSH` |
  | 4 | u16: versione, 1 |
  | 6 | u16: larghezza della cella |
  | 8 | u16: altezza della cella |
  | 10 | u16: colonne |
  | 12 | u16: righe |
  | 14 | u16: zero |
  | 16 | u32: i byte del flusso LZ |
  | 20 | il flusso LZ degli indici della tavola intera (colonne · larghezza × righe · altezza), riga per riga; `0xFF` è trasparente |

  I fiori: celle di 40, 7 colonne × 6 righe, indici 0–23. Le colonne 0–5 sono i posti; le righe aperto, aperto per 2/3, per 1/3, bocciolo, girato di 30° e di 60° in senso orario. La colonna 6 ha solo la brina, nella riga 3. La sagoma di atterraggio non c'è più.

  Le cifre: una cella per cifra in fila dalla `0`, indici 0–2.
- `cells/blossoms-<stagione>.png`: **le celle a pieno colore**, il passaggio intermedio stabile da cui si scelgono i colori (i 24 fissi qui, i banchi di ogni fiore nel gioco). PNG RGBA a 8 bit di 280 × 240, nella disposizione della tavola `.hhs` (celle di 40, 7 colonne × 6 righe, la brina in colonna 6, riga 3). Il colore è sRGB a 24 bit; l'alfa dice che cosa è il pixel: 255 il fiore, 128 il contorno, 0 vuoto. Il gioco non lo include. Si legge con `Cells::from_image` di `blossoms.rs`, e `Cells::sheet` ne fa la tavola su una tavolozza.
- `digits.metrics`: come quello del font (sotto), con il primo carattere `0`, dieci caratteri, dieci colonne.
- `font-<misura>.planes` e `.metrics`: EB Garamond, ASCII stampabile, em di 12 e 18 pixel, inchiostro in tre toni sui colori 0–2 (il tono a 1/3 cade sulla carta). La lettera del carattere `c` sta nella cella `c − 32` di una griglia di 16 colonne. Il `.planes`, a 16 bit: `HHPL`, versione, larghezza e altezza della tavola, byte per riga di un piano (pari), piani (8), larghezza e altezza di una cella, colonne e righe, zero; poi gli 8 piani dal bit 0 e la maschera. Il `.metrics`: `HHFM`, versione, primo carattere (32), quanti (95), larghezza e altezza della cella, colonne (16), x della penna nella cella, riga della linea di base; poi per carattere l'avanzamento in sedicesimi di pixel e la larghezza dell'inchiostro. Senza crenatura.

### Il flusso LZ

A byte e nibble, come LZ4 e LZSA2. Una sequenza è: il token `OOO LL MMM`; se `LL` = 3, i letterali sono 3 + un nibble, 18 + un byte se il nibble è 15, una parola se il byte è 255; i letterali; se `MMM` = 7, la copia è 9 + un nibble, 24 + un byte se il nibble è 15, una parola se il byte è 255 (la parola 0 è la fine, la parola 1 una sequenza senza copia); altrimenti la copia è `MMM` + 2. Poi la distanza: `00Z` un nibble (1–32), `01Z` un byte (1–512), `10Z` un nibble e un byte (513–8704), `110` una parola (1–65 536), `111` la distanza di prima. I nibble vanno a coppie in un byte, prima quello alto. Le copie possono sovrapporsi a quello che scrivono. Il codificatore sceglie le sequenze con una programmazione dinamica che tiene quattro arrivi per posizione, con distanze ripetute diverse.

I modelli da cui nascono fiori, brina e font sono in `assets/art/amiga`: i font nel repository, i modelli dei fiori fuori, con l'impronta. EB Garamond è distribuito con la SIL Open Font License 1.1: `assets/fonts/OFL.txt`.
