# 7. Sfondi preparati in anticipo, in QOI

## Stato

Accettata. Superata in parte dall'ADR 0010: dal passo 5 del piano `animazioni-vettoriali.md` fiori, sagome, steli, brina, stelline e petali in volo sono vettoriali, e l'atlante degli sprite non esiste più. Questa decisione resta per gli sfondi su macOS; nel browser gli sfondi sono WebP scaricati a parte (ADR 0017).

## Contesto

Gli sfondi arrivano come dipinti JPEG, generati con il brief in `assets/art/nano-banana-brief.md`. Il gioco non dipende da librerie di immagini (ADR 0006) e deve partire subito.

## Decisione

- Lo strumento `hirahira-assets` (crate `hirahira_assets`) legge gli sfondi da `assets/art/backgrounds` e scrive in `assets/build` uno sfondo per ogni stagione di ogni arena del catalogo, 1280 × 720, in QOI. Il renderer include tutti i QOI di `assets/build` con uno script di build, e li cerca con il nome che dà loro il catalogo (ADR 0022).
- I file generati si versionano; si rigenerano a mano quando cambiano i dipinti:
  `cargo run --release -p hirahira_assets -- assets/art assets/build`.
- Il gioco decodifica il QOI da sé: il formato sta in poche decine di righe.
- Per l'Amiga 1200 AGA `cargo run --release -p hirahira_assets -- amiga assets/art assets/build/amiga` scrive in `assets/build/amiga` dipinti, fiori e font a colori indicizzati, in IFF ILBM per `datatypes.library` e in piani grezzi con la maschera per il blitter. I dipinti restano interi, in 16:9 tra due bande nere (192 righe su 256, con i pixel PAL larghi 16/15), con 192 colori propri e 64 fissi per fiori e interfaccia, uguali in tutte le stagioni. I fiori, in celle di 16 pixel con un contorno di un pixel, e il font partono da modelli disegnati dal renderer, in `assets/art/amiga`, con l'esempio `amiga` di `hirahira_render`; i fiori con forme troppo fini per 16 pixel vi hanno rig semplificati, che il gioco non usa. Formati e indici della tavolozza: `assets/build/amiga/README.md`. Anche questi file si versionano.
- Per il browser `scripts/build-web-backgrounds.sh` scrive in `assets/build/web` gli stessi sfondi, 1280 × 720, in WebP con perdita a qualità 82, con ImageMagick. Anche questi si versionano e si rigenerano a mano. Li decodifica il browser (ADR 0017).

## Conseguenze

- Compilare il gioco non richiede lo strumento né le sue dipendenze.
- Su macOS gli sfondi finiscono nel binario: circa 6,9 MB. Nel wasm non ci sono: i quattro WebP pesano 576 KiB e si scaricano a parte.
- Gli asset dell'Amiga pesano circa 490 KB, i loro modelli circa 630 KB.
- Fino al passo 5 lo strumento preparava anche l'atlante degli sprite (1,3 MB), ritagliato da tavole dipinte su sfondo blu. Tavole, atlante e il codice che toglieva lo sfondo blu sono stati rimossi; restano nella storia del repository.
