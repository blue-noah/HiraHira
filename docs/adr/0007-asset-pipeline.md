# 7. Asset preparati in anticipo, in QOI

## Stato

Accettata

## Contesto

Gli sprite arrivano come tavole JPEG su sfondo blu, generate con il brief in `assets/art/nano-banana-brief.md`. Il gioco non dipende da librerie di immagini (ADR 0006) e deve partire subito.

## Decisione

- Lo strumento `hirahira-assets` (crate `hirahira_assets`) legge le tavole e gli sfondi da `assets/art` e scrive i file pronti in `assets/build`:
  - `atlas.qoi`: tessere quadrate di 192 pixel, 5 colonne, due righe per tavola nell'ordine di `SHEETS`, alfa premoltiplicato;
  - uno sfondo per stagione, 1280 × 720.
- Lo sfondo blu si toglie dall'eccesso di blu di ogni pixel; nei pixel di bordo si sottrae il blu dello sfondo, così non restano aloni.
- Ogni tessera è il quadrato centrato nella cella della tavola, largo 1,6 volte lo sprite di base: il gioco la disegna larga 1,6 celle, così tutti i fotogrammi restano allineati.
- I file generati si versionano; si rigenerano a mano quando cambiano le tavole:
  `cargo run --release -p hirahira_assets -- assets/art assets/build`.
- Il gioco decodifica il QOI da sé: il formato sta in poche decine di righe.

## Conseguenze

- Compilare il gioco non richiede lo strumento né le sue dipendenze.
- Atlante e sfondi finiscono nel binario: circa 8 MB. Con gli SVG della fase 2 il peso scenderà.
