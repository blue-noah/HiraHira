# Asset per Amiga 1200 AGA

Generati da `hirahira-assets amiga`: non modificarli a mano. Lo schermo è un Intuition PAL lowres, 320 × 256 a 256 colori; gli ILBM si leggono con `datatypes.library`. Sono circa 615 KB.

Per rigenerarli, dalla radice del repository:

```sh
# Solo se cambiano fiori o font: i modelli si disegnano con il renderer, serve la GPU.
cargo run --release -p hirahira_render --example amiga -- assets/art/amiga
cargo run --release -p hirahira_assets -- amiga assets/art assets/build/amiga
# Anteprime ingrandite, fuori dal repository.
cargo run --release -p hirahira_assets --example amiga_preview -- assets/art assets/build/amiga <cartella> [asset di prima]
```

Gli stessi file in ingresso danno gli stessi byte. Ogni `.jpeg` di `assets/art/backgrounds` diventa uno sfondo.

**Un dipinto proprio per l'Amiga.** Se in `assets/art/amiga` c'è `<dipinto>.png` o `<dipinto>.jpeg`, con lo stesso nome del dipinto di `backgrounds`, si usa quello: per esempio una versione già in 4:3, che allora non si taglia. **Spostare il taglio**: `assets/art/amiga/crop.txt`, se c'è, ha una riga per dipinto, `<dipinto> <spostamento>`, da −1 (tutto a sinistra) a 1 (tutto a destra), 0 al centro; `#` comincia un commento:

```text
# il ciliegio in primavera sta a sinistra
garden-spring -0.4
```

## Schermo e colori

- **Dipinti**: a tutto schermo, senza bande. Un pixel PAL lowres è largo `(4/3) / (320/256) = 16/15` della sua altezza, quindi 320 × 256 riempiono un monitor 4:3: del 16:9 si tiene la parte centrale in 4:3, tutta l'altezza, e si tagliano i lati (o si sposta il taglio, sopra). Ridotto in luce lineare con Lanczos, 160 colori suoi con median cut e 12 giri di k-means in Oklab, Floyd–Steinberg a metà forza. Prima di questi sono stati 176 e, all'inizio, 192.
- **Il velo** sotto il campo è dipinto nel dipinto, prima della riduzione a 160 colori: la stessa formula del gioco su desktop (`mount.wgsl`), il colore `veil` della stagione al 38 % circa, un poco più denso agli angoli e lungo i bordi, sommato in sRGB. Anche l'ombra di kakejiku ed ema sul dipinto è nel dipinto.
- **La disposizione** sta in `crates/hirahira_assets/src/amiga/layout.rs`, lo stesso file che il gioco include: il campo è di 6 × 12 celle da 20 pixel, 120 × 240, da x = 64 (su una parola) e dalla riga 8 alla 247, con 8 righe sopra e sotto. Attorno il kakejiku, seta a spina di pesce nei tre toni della stagione con un filetto d'oro, il bastone in cima e il rullo in fondo laccati con i pomoli; a destra l'ema di legno venato, con il tetto, le due nicchie incise per le prossime coppie e la carta washi del punteggio, appeso con il cordino della stagione. Sono disegnati da `mount.rs` nei colori fissi e stanno nel dipinto: al gioco non costano nulla.
- **Fiori e cifre** sono stretti di 15/16 in orizzontale, così sullo schermo tornano tondi: un fiore aperto è largo circa 17 pixel e alto 18, contorno compreso.
- **I fiori** hanno un contorno di un pixel nel tono più scuro della loro famiglia, dentro la cella, che li stacca dai dipinti dello stesso colore. Il contorno è solo a destra e sotto, come un'ombra (`Outline::CHOSEN` in `blossoms.rs`: si può scegliere anche tutto attorno o nessuno). I fiori con forme fini hanno modelli semplificati: lo dice l'esempio `amiga` di `hirahira_render`.
- **Il punteggio** è in cifre a sette tratti di pennello, come sul desktop, alte 14 pixel, in inchiostro (`digits.rs`).
- **Tavolozza**: gli indici 0–63 sono fissi, 64–223 sono del dipinto, in ordine di luminosità dal più scuro, 224–239 sono del gioco, 240–255 sono il banco della coppia sugli sprite. Dei fissi solo 20–23 cambiano con la stagione: ogni dipinto porta i suoi nella `CMAP`. Il gioco carica i 160 del dipinto con `LoadRGB32` da 64, e li spegne in grigio o li fonde; al cambio di stagione fonde anche 20–23 da una stagione all'altra. Nella `CMAP` gli ultimi 32 sono neri: il gioco ci carica i colori dello sboccio e dei petali, da 224, e a ogni coppia nuova i 15 colori della coppia che cade, da 240 (piano `porting-amiga.md`, sezione 4).

| Indici | Colori fissi |
|--------|--------------|
| 0 | il nero caldo del bordo; trasparente nelle tavole |
| 1–4 | inchiostro scuro, pieno, 2/3 e 1/3 sulla carta: l'orlo delle cifre e delle lettere |
| 5–7 | carta washi, fibra in ombra, fibra chiara |
| 8–13 | legno: scuro (orli e venature), tetto, fondo delle nicchie, legno, legno chiaro, oro |
| 14–15 | lacca dei bastoni, chiara e media; la scura è l'inchiostro pieno |
| 16–19 | riservati al puntatore (sprite 0): Intuition li riscrive, l'arte non li usa |
| 20–23 | la stagione: seta chiara, seta, seta in ombra, cordino |
| 24–27 | quattro grigi neutri: la brina |
| 28–57 | fiori: cinque toni per famiglia, dal più scuro, nell'ordine dei posti (giallo, blu, cremisi, bianco, rosa, viola) |
| 58–63 | foglie, stami e steli |
| 224–239 | del gioco, il banco degli sprite pari: i sette colori dello sboccio (224, 228–232, 236), il puntatore (225–227), i petali (233–235 e 237–239); neri nei dipinti |
| 240–255 | il banco della coppia, degli sprite dispari e uniti; i posti 249–251 li legge da solo lo sprite 5, i quadrati di atterraggio; neri nei dipinti |

I colori dei fiori partono dalle tinte del catalogo `hirahira_garden` e si rifiniscono con il k-means sui pixel dei fiori disegnati.

## File

- `<dipinto>.iff`: 320 × 256, 8 piani, `CMAP` di 256 colori, `CAMG` PAL lowres (`0x00021000`), `BODY` in ByteRun1.
- `blossoms-<stagione>.iff`: i sei fiori della stagione, una colonna per posto, in celle di 20 pixel: 120 × 140. Una riga per fotogramma: aperto, aperto per 2/3, per 1/3, bocciolo, girato di 30° e di 60° in senso orario, sagoma di atterraggio, che è velata a scacchi e senza contorno. 8 piani, `CMAP` dei 64 colori fissi, colore 0 trasparente.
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
- `digits.iff`, `.planes`, `.metrics`: le dieci cifre del punteggio, una cella per cifra in fila dalla `0`, con lo stesso `.metrics` del font (sotto): primo carattere `0`, dieci caratteri, dieci colonne.
- `font-<misura>.iff`, `.planes`, `.metrics`: EB Garamond, ASCII stampabile, em di 12 e 18 pixel, inchiostro in tre toni pensati per la carta washi. La lettera del carattere `c` sta nella cella `c − 32` di una griglia di 16 colonne. Il `.metrics`, a 16 bit big-endian: `HHFM`, versione, primo carattere (32), quanti (95), larghezza e altezza della cella, colonne (16), x della penna nella cella, riga della linea di base; poi per carattere l'avanzamento in sedicesimi di pixel e la larghezza dell'inchiostro. Senza crenatura.

I modelli da cui nascono fiori e font sono in `assets/art/amiga`. EB Garamond è distribuito con la SIL Open Font License 1.1: `assets/fonts/OFL.txt`.
