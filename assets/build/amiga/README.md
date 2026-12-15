# Asset per Amiga 1200 AGA

Generati da `hirahira-assets amiga`: non modificarli a mano. Lo schermo è un Intuition PAL lowres, 320 × 256 a 256 colori; gli ILBM si leggono con `datatypes.library`. Sono circa 490 KB.

Per rigenerarli, dalla radice del repository:

```sh
# Solo se cambiano fiori o font: i modelli si disegnano con il renderer, serve la GPU.
cargo run --release -p hirahira_render --example amiga -- assets/art/amiga
cargo run --release -p hirahira_assets -- amiga assets/art assets/build/amiga
# Anteprime ingrandite, fuori dal repository.
cargo run --release -p hirahira_assets --example amiga_preview -- assets/art assets/build/amiga <cartella> [asset di prima]
```

Gli stessi file in ingresso danno gli stessi byte. Ogni `.jpeg` di `assets/art/backgrounds` diventa uno sfondo.

## Schermo e colori

- **Dipinti**: interi, in 16:9, con due bande sopra e sotto. Un pixel PAL lowres è largo `(4/3) / (320/256) = 16/15` della sua altezza, quindi un 16:9 largo 320 pixel è alto `320 × 9/16 × 16/15 = 192` righe: il dipinto va dalla riga 32 alla 223, le bande sono di 32 righe. Ridotto in luce lineare con Lanczos, 192 colori suoi con median cut e 12 giri di k-means in Oklab, Floyd–Steinberg a metà forza.
- **Il campo** è di 6 × 12 celle da 16 pixel, 96 × 192: alto quanto il dipinto, dalla riga 32 alla 223. I bastoni del kakejiku stanno nelle bande e l'ema pende dalla banda di sopra.
- **Fiori e font** sono stretti di 15/16 in orizzontale, così sullo schermo tornano tondi.
- **I fiori** hanno un contorno di un pixel nel tono più scuro della loro famiglia, dentro la cella, che li stacca dai dipinti dello stesso colore. Il fiore pieno sta in 14 pixel, il contorno nei due che restano. I fiori con forme fini, che a 16 pixel si perdono, hanno modelli semplificati: lo dice l'esempio `amiga` di `hirahira_render`.
- **Tavolozza**: gli indici 0–63 sono fissi e uguali in tutte le stagioni, 64–255 sono del dipinto, in ordine di luminosità dal più scuro. Il gioco carica i 192 del dipinto con `LoadRGB32` da 64, e li spegne in grigio o li fonde senza toccare i fissi.

| Indici | Colori fissi |
|--------|--------------|
| 0 | il nero caldo delle bande e del bordo; trasparente nelle tavole |
| 1–4 | inchiostro scuro, pieno, 2/3 e 1/3 sulla carta: l'orlo delle lettere |
| 5–6 | carta washi e la sua ombra |
| 7–11 | legno dell'ema: scuro, tetto, nicchia, legno, oro |
| 12–15 | seta del kakejiku: primavera, estate, autunno, inverno |
| 16–19 | riservati al puntatore (sprite 0): Intuition li riscrive, l'arte non li usa |
| 20–23 | cordino del kakejiku: primavera, estate, autunno, inverno |
| 24–27 | quattro grigi neutri |
| 28–57 | fiori: cinque toni per famiglia, dal più scuro, nell'ordine dei posti (giallo, blu, cremisi, bianco, rosa, viola) |
| 58–63 | foglie, stami e steli |

I colori dei fiori partono dalle tinte del catalogo `hirahira_garden` e si rifiniscono con il k-means sui pixel dei fiori disegnati.

## File

- `<dipinto>.iff`: 320 × 256, 8 piani, `CMAP` di 256 colori, `CAMG` PAL lowres (`0x00021000`), `BODY` in ByteRun1.
- `blossoms-<stagione>.iff`: i sei fiori della stagione, una colonna per posto, in celle di 16 pixel: 96 × 112. Una riga per fotogramma: aperto, aperto per 2/3, per 1/3, bocciolo, girato di 30° e di 60° in senso orario, sagoma di atterraggio, che è velata a scacchi e senza contorno. 8 piani, `CMAP` dei 64 colori fissi, colore 0 trasparente.
- `blossoms-<stagione>.planes`: la stessa tavola in piani grezzi con la maschera, per `BltMaskBitMapRastPort`. Numeri a 16 bit big-endian:

  | Byte | Contenuto |
  |------|-----------|
  | 0 | `HHPL` |
  | 4 | versione, 1 |
  | 6 | larghezza e altezza della tavola |
  | 10 | byte per riga di un piano, pari |
  | 12 | piani, 8 |
  | 14 | larghezza e altezza di una cella |
  | 18 | colonne e righe di celle |
  | 22 | zero |
  | 24 | gli 8 piani dal bit 0, ognuno di `byte per riga × altezza` byte |
  | dopo | la maschera, un piano: 1 dove il pixel si disegna |

  Si carica in chip RAM e si puntano `Planes[0..8]` di una `BitMap` ai piani e la maschera all'ultimo. I piani 6 e 7 sono vuoti ma ci sono: con meno piani il blitter lascerebbe i bit alti del dipinto sotto il fiore.
- `font-<misura>.iff`, `.planes`, `.metrics`: EB Garamond, ASCII stampabile, em di 12 e 18 pixel, inchiostro in tre toni pensati per la carta washi. La lettera del carattere `c` sta nella cella `c − 32` di una griglia di 16 colonne. Il `.metrics`, a 16 bit big-endian: `HHFM`, versione, primo carattere (32), quanti (95), larghezza e altezza della cella, colonne (16), x della penna nella cella, riga della linea di base; poi per carattere l'avanzamento in sedicesimi di pixel e la larghezza dell'inchiostro. Senza crenatura.

I modelli da cui nascono fiori e font sono in `assets/art/amiga`. EB Garamond è distribuito con la SIL Open Font License 1.1: `assets/fonts/OFL.txt`.
