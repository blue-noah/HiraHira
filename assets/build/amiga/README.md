# Asset per Amiga 1200 AGA

Generati da `hirahira-assets amiga`: non modificarli a mano. Lo schermo è hires interlacciato PAL, 640 × 512 a 6 piani e 64 colori, con il copper che ricarica 32 colori del dipinto a fasce. Dipinti e tavole sono in chunky, compressi con un LZ nostro (`pack.rs` in `crates/hirahira_assets/src/amiga`, decodificatore `amiga/hirahira-amiga/src/unpack.rs`).

Per rigenerarli, dalla radice del repository:

```sh
# Solo se cambiano fiori o font: i modelli si disegnano con il renderer, serve la GPU.
cargo run --release -p hirahira_render --example amiga -- assets/art/amiga
cargo run --release -p hirahira_assets -- amiga assets/art assets/build/amiga
# Anteprime composte, fuori dal repository: la scena viene da un board.json.
cargo run --release -p hirahira_assets --example amiga_preview -- assets/art assets/build/amiga <board.json> <cartella>
```

Gli stessi file in ingresso danno gli stessi byte. Ogni `.jpeg` di `assets/art/backgrounds` diventa un dipinto: `mediterranean-spring.jpeg` non è nel repository, e il suo `.hhp` è stato fatto con una copia locale.

**Un dipinto proprio per l'Amiga.** Se in `assets/art/amiga` c'è `<dipinto>.png` o `<dipinto>.jpeg`, con lo stesso nome del dipinto di `backgrounds`, si usa quello: per esempio una versione già in 4:3, che allora non si taglia. **Spostare il taglio**: `assets/art/amiga/crop.txt`, se c'è, ha una riga per dipinto, `<dipinto> <spostamento>`, da −1 (tutto a sinistra) a 1 (tutto a destra), 0 al centro; `#` comincia un commento:

```text
# il ciliegio in primavera sta a sinistra
garden-spring -0.4
```

## Pesi

| File | Byte | Flusso LZ / grezzo |
|------|-----:|-------------------:|
| `garden-spring.hhp` | 135 269 | 2,44 : 1 |
| `garden-summer.hhp` | 141 784 | 2,33 : 1 |
| `garden-autumn.hhp` | 135 496 | 2,43 : 1 |
| `garden-winter.hhp` | 113 548 | 2,91 : 1 |
| `mediterranean-spring.hhp` | 148 161 | 2,23 : 1 |
| `blossoms-<stagione>.hhs`, quattro | 9 591–10 413, 40 176 in tutto | 6,5–7 : 1 |
| `sprites-<stagione>.hhb`, quattro | 16 047–16 935, 66 032 in tutto | 2,4–2,5 : 1 |
| `digits.hhs` e `.metrics` | 620 e 60 | 12 : 1 |
| `font-12.planes` e `font-18.planes`, con i `.metrics` | 32 856 e 70 008, più 800 | non compressi |

Un dipinto grezzo è 640 × 512 = 327 680 byte. Dipinti, fiori e cifre fanno circa 715 KB: con circa 120 KB di codice stanno in un ADF (circa 860 KB utili). I font, 104 KB in piani, il gioco oggi non li carica.

## Schermo e colori

- **Dipinti**: a tutto schermo, senza bande. Un pixel PAL hires interlacciato è largo `(4/3) / (640/512) = 16/15` della sua altezza, quindi 640 × 512 riempiono un monitor 4:3: del 16:9 si tiene la parte centrale in 4:3, tutta l'altezza, e si tagliano i lati (o si sposta il taglio, sopra). Ridotto in luce lineare con Lanczos.
- **Il velo** sotto il campo è dipinto nel dipinto: la stessa formula del gioco su desktop (`mount.wgsl`), il colore `veil` della stagione al 38 % circa, un poco più denso agli angoli e lungo i bordi, sommato in sRGB. Anche l'ombra di kakejiku ed ema sul dipinto è nel dipinto.
- **La disposizione** sta in `crates/hirahira_assets/src/amiga/layout.rs`, lo stesso file che il gioco include: il campo è di 6 × 12 celle da 40 pixel, 240 × 480, da x = 128 (su una parola) e dalla riga 16 alla 495. Attorno il kakejiku, seta a spina di pesce nei tre toni della stagione con un filetto d'oro, il bastone in cima e il rullo in fondo laccati con i pomoli; a destra l'ema di legno venato (140 × 188 a x = 394), con il tetto, le due nicchie incise per le prossime coppie e la carta washi del punteggio, appeso con il cordino della stagione e il fiocco. Filetti e orli sono di 2 pixel, così in interlacciato non sfarfallano. Li disegna `mount.rs` e stanno nel dipinto: al gioco non costano nulla.
- **I colori della montatura** si quantizzano insieme al dipinto: l'inchiostro e la carta restano i colori 0–2, il resto (seta, oro, legno, lacca, cordino) prende il colore più vicino tra quelli del dipinto della sua riga, senza retinatura, e conta nella scelta di quei colori.
- **Il copper**: i colori 32–47 (gruppo A) e 48–63 (gruppo B) si ricaricano a turno ogni 32 righe di quadro, 16 fasce. Ci sono 17 insiemi da 16 colori. L'insieme 0 vive solo nella fascia 0, nel posto B; l'insieme k ≥ 1 si carica all'inizio della fascia k − 1, in A se k − 1 è pari e in B se è dispari, e vive nelle fasce k − 1 e k. In cima si caricano A ← 1 e B ← 0; nella fascia b (1–15) si ricarica il posto di b con l'insieme b + 1, e nelle prime 4 righe della fascia quel posto non si usa.
- **La scelta dei colori** è per tutte le fasce insieme (`copper.rs`): l'insieme 0 è il median cut della fascia 0; poi, fascia per fascia, l'insieme nuovo si sceglie con un k-means a gruppi in Oklab, in cui i pixel della fascia (senza le righe di ricarica) possono prendere l'insieme di prima e il nuovo, e quelli della fascia dopo, a peso ½, solo il nuovo. Ogni colore si arrotonda a 24 bit, come i registri AGA. Poi Floyd–Steinberg a serpentina a metà forza in Oklab: ogni pixel del dipinto sceglie solo tra i colori validi alla sua riga, mai tra 0–31.
- **Fiori e cifre** sono stretti di 15/16 in orizzontale, così sullo schermo tornano tondi: un fiore aperto è alto 36 pixel, 38 con il contorno.
- **I fiori** hanno un contorno di 2 pixel dentro la cella, solo a destra e sotto, come un'ombra: il colore più scuro tra quelli che coprono almeno il 3 % dei pixel della colonna. I fiori con forme fini hanno modelli semplificati: lo dice l'esempio `amiga` di `hirahira_render`.
- **La brina** è la cella della colonna 6, riga 3, di ogni tavola, uguale in tutte le stagioni, e il gioco la usa così com'è. Il modello è il rig `FROST` del desktop disegnato dal renderer: un bocciolo chiuso coperto di brina, con la palla di ghiaccio alla base, i petali chiusi davanti e qualche cristallo. A 40 × 40 si ritocca (`retouch` in `blossoms.rs`): la luminosità si smussa sui vicini, si stira tra il 2 % più scuro e il 2 % più chiaro e prende tre toni di ghiaccio, ombra grigio-azzurra, azzurro pallido e bianco; i solchi tra i petali scendono di un tono, i cristalli sono bianchi; il contorno di 2 pixel è nell'ombra.
- **I fiori per gli sprite** (`sprites-<stagione>.hhb`, `banks.rs`): gli stessi fiori, ognuno con il suo banco di 15 colori a 24 bit, scelti con il k-means in Oklab su tutti i suoi fotogrammi, e i fotogrammi nei quattro piani degli sprite uniti, 3 parole per piano e riga, compressi con un flusso per fotogramma: il gioco carica i 7 banchi nel copper al cambio di stagione e decomprime solo il fotogramma che la coppia mostra, quando cambia.
- **Il punteggio** è in cifre a sette tratti di pennello, come sul desktop, alte 28 pixel, nei colori 0–2 (`digits.rs`).

| Indici | Colori |
|--------|--------|
| 0–2 | inchiostro pieno, inchiostro a 2/3 sulla carta, carta washi: cifre, lettere, montatura |
| 3–20 | i 18 colori dei fiori della stagione: 3 per posto con il median cut, rifiniti con un k-means in cui 0–2 e il ghiaccio restano fermi |
| 21–23 | il ghiaccio della brina, uguale in tutte le stagioni: bianco `#ECF4FA`, azzurro pallido `#B0CCE4`, ombra `#58708C`; anche i fiori lo usano |
| 24–31 | dello sboccio: li scrive il gioco, nel file sono neri |
| 32–47 | il gruppo A del dipinto, dal copper |
| 48–63 | il gruppo B del dipinto, dal copper |
| 224–255 | i due banchi degli sprite, fuori dai 64: li carica il gioco |

I colori dei fiori si scelgono sui pixel dei fotogrammi 0–5 della stagione disegnati dal renderer.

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
- `digits.metrics`: come quello del font (sotto), con il primo carattere `0`, dieci caratteri, dieci colonne.
- `font-<misura>.planes` e `.metrics`: EB Garamond, ASCII stampabile, em di 12 e 18 pixel, inchiostro in tre toni sui colori 0–2 (il tono a 1/3 cade sulla carta). La lettera del carattere `c` sta nella cella `c − 32` di una griglia di 16 colonne. Il `.planes`, a 16 bit: `HHPL`, versione, larghezza e altezza della tavola, byte per riga di un piano (pari), piani (8), larghezza e altezza di una cella, colonne e righe, zero; poi gli 8 piani dal bit 0 e la maschera. Il `.metrics`: `HHFM`, versione, primo carattere (32), quanti (95), larghezza e altezza della cella, colonne (16), x della penna nella cella, riga della linea di base; poi per carattere l'avanzamento in sedicesimi di pixel e la larghezza dell'inchiostro. Senza crenatura.

### Il flusso LZ

A byte e nibble, come LZ4 e LZSA2. Una sequenza è: il token `OOO LL MMM`; se `LL` = 3, i letterali sono 3 + un nibble, 18 + un byte se il nibble è 15, una parola se il byte è 255; i letterali; se `MMM` = 7, la copia è 9 + un nibble, 24 + un byte se il nibble è 15, una parola se il byte è 255 (la parola 0 è la fine, la parola 1 una sequenza senza copia); altrimenti la copia è `MMM` + 2. Poi la distanza: `00Z` un nibble (1–32), `01Z` un byte (1–512), `10Z` un nibble e un byte (513–8704), `110` una parola (1–65 536), `111` la distanza di prima. I nibble vanno a coppie in un byte, prima quello alto. Le copie possono sovrapporsi a quello che scrivono. Il codificatore sceglie le sequenze con una programmazione dinamica che tiene quattro arrivi per posizione, con distanze ripetute diverse.

I modelli da cui nascono fiori, brina e font sono in `assets/art/amiga`. EB Garamond è distribuito con la SIL Open Font License 1.1: `assets/fonts/OFL.txt`.
