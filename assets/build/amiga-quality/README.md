# Dove l'Amiga perde qualità

Gli asset raster di HiraHira per l'Amiga 1200 nella migliore qualità che il nostro renderer sa dare, e tutti gli stadi della catena che li porta allo schermo hires, con le misure di quanto si perde a ogni passo. L'analisi e le proposte sono in [`docs/plans/qualita-amiga.md`](../../../docs/plans/qualita-amiga.md). Sono file generati: non modificarli a mano.

Per rigenerarli, dalla radice del repository:

```sh
# I modelli della catena, se mancano (assets/build/amiga/README.md): serve la GPU, circa 70 s.
make masters
# I riferimenti in massima qualità: serve la GPU, circa 50 s.
cargo run --release -p hirahira_render --example amiga_masters -- assets/build/amiga-quality/masters
# La catena, le misure e le tavole: circa 3 minuti.
cargo run --release -p hirahira_assets --example amiga_quality -- assets/art assets/build/amiga assets/build/amiga-quality
# Le scelte della catena, filtro per filtro, contro una copia degli asset di prima.
cargo run --release -p hirahira_assets --example amiga_choice -- assets/art <prima> assets/build/amiga <uscita>
```

Gli stessi file in ingresso danno gli stessi byte. `amiga_quality` ricostruisce la catena con le funzioni di `hirahira-assets amiga` e verifica che dia gli stessi file di `assets/build/amiga` (`misure.md`, sezione «Verifiche»); non li riscrive.

## Le cartelle

| Cartella | Che cosa |
|---|---|
| `masters/` | I riferimenti in massima qualità, disegnati da `amiga_masters` con lo shader a pennellate del desktop. Non sono nel repository. |
| `ideali/` | I riferimenti ideali alla misura finale: i modelli ridotti a celle di 40 con Lanczos, in colore pieno e con l'alfa. |
| `stadi/<famiglia>/` | Ogni stadio come immagine, `NN-<stadio>.png`, e la mappa di calore della sua differenza dal riferimento, `NN-<stadio>-calore.png`. |
| `tavole/` | Le tavole di confronto, ingrandite al pixel: gli stadi da sinistra a destra, e le mappe di calore. |
| `copperline/` | Catture dello schermo dell'Amiga in Copperline: non generate dal comando (sotto). |
| `scelte/` | Le scelte della catena misurate da `amiga_choice`: `scelte.md` (filtri per famiglia, maschera, brina, cifre, dipinti e la catena di prima contro quella di ora, stadio per stadio) e `prima-dopo-<stagione>.png` (riferimento, prima, ora, ingranditi al pixel). La catena di prima è quella del commit `734b6da`: `<prima>/art-amiga` ne ha `assets/art/amiga`, `<prima>/build-amiga` ne ha `assets/build/amiga`. |
| `misure.md`, `misure.csv` | Le misure di ogni stadio, la classifica dei passi e le tabelle per fiore, fotogramma e variante. |

**Che cosa non è nel repository.** Le cartelle `stadi/` (circa 29 MB) e `masters/` (39 MB) sono in `.gitignore`: i loro comandi le rifanno uguali byte per byte sulla stessa macchina. Nel repository restano le tavole (10 MB), gli ideali, le catture e le misure. Le tavole mostrano ogni stadio ingrandito accanto agli altri; quelle dei dipinti ne ingrandiscono le zone critiche, e `tavole/dipinto-garden-spring-intero.png` mostra uno schermo intero.

## I modelli in massima qualità

Tessere di 640 pixel, sedici volte la cella da 40 dello schermo, con la stessa geometria dei modelli della catena (l'esempio `amiga` di `hirahira_render`): tonde, con il posto per il contorno; la stretta di 15/16 dei pixel PAL si fa riducendo alla cella, come nella catena. Ogni fiore si disegna da solo a 1280 pixel, su un dipinto nero e su uno bianco, se ne ricava l'alfa e si riduce a 640 facendo la media in luce lineare con l'alfa premoltiplicata: 4 campioni per pixel, oltre all'orlo sfumato dello shader. sRGB a 8 bit, alfa non premoltiplicata. I modelli della catena sono a 1280, in luce lineare a 16 bit; questi a 640 bastano come riferimento, perché si riducono a 40.

- `blossoms-<stagione>-catalogue.png`: i fiori del catalogo, quelli del desktop, in una tavola di 6 colonne (i posti) per 7 righe (aperto, aperto per 2/3, per 1/3, bocciolo, girato di 30° e di 60°, brina). La brina, uguale in tutte le stagioni, è solo nella prima.
- `blossoms-<stagione>-amiga.png`: solo i fiori che l'Amiga semplifica (asebi, fuji, higanbana, hagi, ryū no tama), nei loro posti; le altre tessere sono vuote. L'estate non ne ha.
- `ghosts-<stagione>.png`: le sagome di atterraggio del desktop, una per posto.
- `frost-simple-catalogue.png`: la brina semplice (`FROST_SIMPLE` nell'esempio `amiga`), pronta come scelta (`make assets FROST=simple`) ma non nel gioco.

## Le famiglie e gli stadi

Il primo stadio, `00-ideale`, è il riferimento. Ogni stadio dopo si misura contro il riferimento e contro lo stadio da cui viene.

| Famiglia | Stadi |
|---|---|
| `fiori-<stagione>` | `00-ideale` rig del catalogo, Lanczos a 40 · `01-rig-amiga` rig semplificati, Lanczos a 40 · `02-box-da-640` filtro box invece di Lanczos · `03-modello` il modello da 1280 della catena, ridotto con il filtro della catena · `04-alfa` la maschera a 1 bit con le mezzetinte verso lo sfondo · `05-colori-fissi` la tavola sui 24 colori fissi · `06-contorno` il file `.hhs` · `07-banco-sprite` la coppia che cade nei 13 colori del banco, col compagno peggiore · `08-schermo` sul dipinto dello schermo |
| `sboccio-<stagione>` | i fiori aperti: `00-ideale` · `01-contorno` quelli del campo · `02-sboccio-un-tipo` e `03-sboccio-due-tipi` negli 8 colori riservati |
| `brina` | `00-ideale` · `01-box-da-640` · `02-modello` il modello da 1280 ridotto con il filtro della brina · `03-alfa-soglia` · `04-ritocco` i 3 toni di ghiaccio · `05-contorno` · `06-schermo` |
| `brina-semplice` | gli stessi stadi per la brina semplice proposta, con le funzioni dell'esportatore; non è nel gioco |
| `sagome` | `00-ideale` la sagoma del desktop · `01-quadrato` il quadrato di atterraggio dell'Amiga, una riga per stagione |
| `cifre` | `00-ideale` i tratti a 448 pixel ridotti a 28 · `01-tre-toni` il file `digits.hhs` |
| `montatura-<dipinto>` | kakejiku ed ema: `00-ideale` nei loro colori a 24 bit · `01-amiga` dopo il copper |
| `dipinto-<dipinto>` | `00-ideale` ridotto a 640×512 con velo, ombre e montatura · `01-ridotto` senza velo · `02-amiga` il file `.hhp` · varianti, non nel gioco: `03-senza-retinatura`, `04-fs-piena`, `05-bayer`, `06-32-globali` |

I fiori si misurano sopra il colore medio del velo della loro stagione, tranne lo stadio dello schermo, che sta sul dipinto vero, dalla riga 3 del campo.

## Le misure

- **ΔE** è la distanza in Oklab × 100: circa 2 è appena visibile tra due campiture accostate. Media, 95° percentile e massimo, sui pixel che contano: i fiori con il loro orlo (alfa oltre l'1 % in qualche stadio), il dipinto senza la montatura, la montatura da sola.
- **Colori**: i colori diversi dello stadio, a 8 bit, sui pixel che contano.
- **Zone**: ogni pixel del riferimento è **bordo** (alfa a metà, o un salto di colore di 12 verso un vicino), **dettaglio** (si stacca di 4 dalla media degli otto vicini), **sfumatura** (cambia di almeno 0,6 verso un vicino) o **piatto**. Per zona: la parte della differenza che vi sta e la media.
- **Da lontano**: per i dipinti, anche la differenza dopo una sfocatura 1 4 6 4 1, dove la retinatura si fonde.
- **Mappe di calore**: nero uguale, poi blu (1–3), viola (6), arancio (12) e bianco caldo da 24 in su.

## Le catture di Copperline

`copperline/demo-40s.png` e `demo-53s.png` sono lo schermo del gioco dopo 40 e 53 secondi della dimostrazione, sull'A1200 di `amiga/a1200.toml`, con `--native-screenshots`: l'eseguibile era quello del ramo `feat/amiga-hires` del 16 dicembre 2026, con gli asset di `assets/build/amiga`. Fuori da campo ed ema il dipinto coincide con lo stadio `02-amiga` di `dipinto-garden-summer` nel 99,7 % dei pixel. `*-coppia-8x.png` ingrandiscono la coppia che cade. Per rifarle:

```sh
copperline --config amiga/a1200.toml --noaudio --native-screenshots --run-stack 16384 \
    --run amiga/build/game/HiraHira --run-args DEMO --screenshot-after 40 demo-40s.png
```

## Le versioni vettoriali

L'esempio `amiga_vector` di `hirahira_render` esporta i rig in SVG, nella geometria dei vecchi modelli da 160 (stretti di 15/16), e li fa disegnare dal renderer in tessere di 1024 pixel:

```sh
cargo run --release -p hirahira_render --example amiga_vector -- <uscita>
```

Non sono nel repository: sono 186 SVG (6 MB) e 186 PNG da 1024 (77 MB). Gli SVG hanno la sfumatura base, corpo e punta, il bordo da acquerello e la luce da in alto a sinistra. Non hanno le pennellate dello shader, che sono una texture. La documentazione è nell'esempio.
