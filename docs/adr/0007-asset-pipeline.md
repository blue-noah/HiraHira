# 7. Sfondi preparati in anticipo, in QOI

## Stato

Accettata. Superata in parte dall'ADR 0010: dal passo 5 del piano `animazioni-vettoriali.md` fiori, sagome, steli, brina, stelline e petali in volo sono vettoriali, e l'atlante degli sprite non esiste più. Questa decisione resta per gli sfondi.

## Contesto

Gli sfondi arrivano come dipinti JPEG, generati con il brief in `assets/art/nano-banana-brief.md`. Il gioco non dipende da librerie di immagini (ADR 0006) e deve partire subito.

## Decisione

- Lo strumento `hirahira-assets` (crate `hirahira_assets`) legge gli sfondi da `assets/art/backgrounds` e scrive in `assets/build` uno sfondo per stagione, 1280 × 720, in QOI.
- I file generati si versionano; si rigenerano a mano quando cambiano i dipinti:
  `cargo run --release -p hirahira_assets -- assets/art assets/build`.
- Il gioco decodifica il QOI da sé: il formato sta in poche decine di righe.

## Conseguenze

- Compilare il gioco non richiede lo strumento né le sue dipendenze.
- Gli sfondi finiscono nel binario: circa 6,9 MB.
- Fino al passo 5 lo strumento preparava anche l'atlante degli sprite (1,3 MB), ritagliato da tavole dipinte su sfondo blu. Tavole, atlante e il codice che toglieva lo sfondo blu sono stati rimossi; restano nella storia del repository.
