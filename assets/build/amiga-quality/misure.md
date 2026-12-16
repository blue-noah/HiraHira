# Misure della qualità sull'Amiga

Generato da `cargo run --release -p hirahira_assets --example amiga_quality`: non modificarlo a mano. Il README spiega stadi e misure. ΔE è la distanza in Oklab × 100 (circa 2: appena visibile); le medie sono sui pixel che contano (i fiori e il loro orlo, il dipinto senza la montatura, la montatura da sola).

## Verifiche

- `blossoms-spring.hhs` ricostruito dalla catena: uguale byte per byte
- `blossoms-summer.hhs` ricostruito dalla catena: uguale byte per byte
- `blossoms-autumn.hhs` ricostruito dalla catena: uguale byte per byte
- `blossoms-winter.hhs` ricostruito dalla catena: uguale byte per byte
- `digits.hhs` ricostruito dalla catena: uguale byte per byte
- `garden-autumn.hhp`: la retinatura ricostruita dà 0 pixel diversi dal file
- `garden-spring.hhp`: la retinatura ricostruita dà 0 pixel diversi dal file
- `garden-summer.hhp`: la retinatura ricostruita dà 0 pixel diversi dal file
- `garden-winter.hhp`: la retinatura ricostruita dà 0 pixel diversi dal file

## La classifica per passo

Ogni passo della catena vera, con le stagioni e i dipinti insieme, dal più costoso per la differenza media dallo stadio di prima (media delle famiglie; il p95 e il massimo sono i più alti). Δ ideale: di quanto cresce, in media, la differenza dal riferimento ideale. Le perdite non si sommano: un passo può nascondere quella di prima.

| # | passo | famiglie | ΔE dal precedente (media / p95 / max) | Δ ideale | voluto |
|--:|---|--:|--:|--:|---|
| 1 | sagome: quadrato amiga | 1 | 15.67 / 38.1 / 48.2 | +15.67 | sì |
| 2 | brina: ritocco 3 toni | 1 | 5.48 / 17.6 / 37.0 | +5.19 | sì |
| 3 | cifre: tre toni | 1 | 5.46 / 21.5 / 24.8 | +5.46 |  |
| 4 | fiori: contorno | 4 | 2.90 / 22.5 / 35.5 | +2.39 | sì |
| 5 | fiori: 24 colori fissi | 4 | 2.62 / 7.4 / 18.2 | +1.71 |  |
| 6 | fiori: rig amiga | 4 | 1.91 / 26.1 / 51.2 | +1.91 | sì |
| 7 | dipinto: amiga | 4 | 1.51 / 3.8 / 37.5 | +1.51 |  |
| 8 | dipinto: riduzione a 640×512 | 4 | 1.34 / 5.0 / 48.7 | — |  |
| 9 | brina: contorno | 1 | 1.28 / 10.8 / 10.8 | +1.15 | sì |
| 10 | sboccio: sboccio 2 tipi | 4 | 1.22 / 12.5 / 42.4 | +0.49 |  |
| 11 | montatura: amiga | 4 | 0.74 / 3.6 / 11.5 | +0.74 |  |
| 12 | fiori: box da 640 | 4 | 0.68 / 2.3 / 30.1 | +0.53 |  |
| 13 | fiori: modello 1280 | 4 | 0.57 / 2.1 / 30.5 | +0.08 |  |
| 14 | brina: modello 1280 | 1 | 0.55 / 1.6 / 4.8 | -0.48 |  |
| 15 | brina: box da 640 | 1 | 0.54 / 1.5 / 4.4 | +0.54 |  |
| 16 | brina: alfa a soglia | 1 | 0.44 / 2.8 / 12.5 | +0.42 |  |
| 17 | fiori: alfa a 1 bit | 4 | 0.30 / 1.0 / 23.9 | +0.18 |  |
| 18 | fiori: banco sprite | 4 | 0.11 / 0.0 / 33.6 | +0.03 |  |
| 19 | fiori: schermo | 4 | 0.10 / 1.3 / 9.4 | +0.33 |  |
| 20 | brina: schermo | 1 | 0.06 / 0.6 / 2.3 | +0.46 |  |
| 21 | sboccio: sboccio 1 tipo | 4 | 0.05 / 0.0 / 21.3 | +0.01 |  |

## La classifica dei passi, famiglia per famiglia

Ogni passo della catena vera, dal più costoso per la differenza media dallo stadio di prima; Δ ideale: di quanto cresce la differenza media dal riferimento ideale. «Voluto» segna i passi che cambiano l'immagine apposta. Le zone dicono quanta parte della differenza dal riferimento sta sui bordi, nei dettagli piccoli, nelle sfumature e nelle campiture piatte (tra parentesi la media nella zona).

| # | famiglia | passo | Δ ideale | ΔE dal precedente (media / p95 / max) | ΔE dall'ideale | colori | bordo | dettaglio | sfumatura | piatto | voluto |
|--:|---|---|--:|--:|--:|--:|--:|--:|--:|--:|---|
| 1 | sagome | quadrato amiga | +15.67 | 15.67 / 38.1 / 48.2 | 15.67 | 19 | 58 % (11.5) | 0 % (21.3) | 8 % (30.6) | 34 % (32.1) | sì |
| 2 | brina | ritocco 3 toni | +5.19 | 5.48 / 17.6 / 37.0 | 5.67 | 3 | 51 % (6.6) | 5 % (5.8) | 44 % (5.2) | 0 % (0.3) | sì |
| 3 | cifre | tre toni | +5.46 | 5.46 / 21.5 / 24.8 | 5.46 | 3 | 100 % (6.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |  |
| 4 | fiori-spring | rig amiga | +3.67 | 3.67 / 26.1 / 51.2 | 3.67 | 19958 | 74 % (5.2) | 0 % (0.4) | 21 % (2.0) | 5 % (3.4) | sì |
| 5 | fiori-autumn | contorno | +2.59 | 3.37 / 18.8 / 29.0 | 7.22 | 23 | 68 % (10.0) | 2 % (4.2) | 24 % (4.3) | 6 % (6.2) | sì |
| 6 | fiori-summer | contorno | +2.65 | 3.06 / 22.5 / 35.5 | 6.05 | 24 | 68 % (7.7) | 2 % (3.9) | 29 % (4.3) | 2 % (2.8) | sì |
| 7 | fiori-summer | 24 colori fissi | +2.31 | 2.88 / 7.4 / 18.2 | 3.40 | 24 | 64 % (4.1) | 3 % (3.8) | 33 % (2.7) | 0 % (0.3) |  |
| 8 | fiori-winter | contorno | +2.32 | 2.79 / 21.1 / 31.4 | 6.27 | 24 | 68 % (8.0) | 2 % (4.2) | 25 % (4.2) | 5 % (5.2) | sì |
| 9 | fiori-winter | 24 colori fissi | +1.83 | 2.75 / 6.8 / 16.5 | 3.95 | 24 | 67 % (5.0) | 3 % (4.2) | 28 % (2.9) | 2 % (1.1) |  |
| 10 | fiori-autumn | rig amiga | +2.60 | 2.60 / 17.2 / 42.5 | 2.60 | 17375 | 80 % (4.2) | 1 % (0.8) | 14 % (0.9) | 5 % (2.0) | sì |
| 11 | fiori-spring | 24 colori fissi | +1.39 | 2.54 / 6.3 / 17.2 | 5.70 | 24 | 66 % (7.2) | 2 % (3.5) | 28 % (4.1) | 3 % (3.5) |  |
| 12 | fiori-spring | contorno | +2.00 | 2.38 / 16.8 / 20.5 | 7.70 | 24 | 65 % (9.6) | 2 % (3.5) | 27 % (5.3) | 6 % (9.4) | sì |
| 13 | fiori-autumn | 24 colori fissi | +1.33 | 2.33 / 6.7 / 13.3 | 4.63 | 23 | 69 % (6.5) | 3 % (4.2) | 25 % (2.8) | 3 % (2.1) |  |
| 14 | brina-semplice | ritocco 3 toni | +1.71 | 2.18 / 6.0 / 14.6 | 3.01 | 3 | 64 % (3.9) | 0 % (0.0) | 20 % (1.8) | 16 % (2.7) | sì |
| 15 | sboccio-winter | sboccio 2 tipi | +0.67 | 1.91 / 12.5 / 35.0 | 6.81 | 20 | 67 % (9.1) | 2 % (5.1) | 27 % (4.4) | 4 % (4.8) |  |
| 16 | dipinto-garden-autumn | amiga | +1.78 | 1.78 / 3.8 / 32.3 | 1.78 | 268 | 22 % (2.3) | 3 % (2.2) | 71 % (1.7) | 4 % (1.0) |  |
| 17 | dipinto-garden-summer | amiga | +1.74 | 1.74 / 3.4 / 33.6 | 1.74 | 261 | 21 % (2.1) | 3 % (1.9) | 74 % (1.7) | 1 % (1.2) |  |
| 18 | dipinto-garden-summer | riduzione a 640×512 | — | 1.59 / 5.0 / 45.6 | 1.59 | 197670 | 23 % (5.1) | 3 % (5.5) | 74 % (1.3) | 0 % (0.3) |  |
| 19 | dipinto-garden-spring | amiga | +1.56 | 1.56 / 3.3 / 37.5 | 1.56 | 270 | 21 % (2.1) | 3 % (1.9) | 73 % (1.5) | 3 % (0.9) |  |
| 20 | dipinto-garden-autumn | riduzione a 640×512 | — | 1.41 / 4.8 / 40.9 | 1.41 | 206859 | 24 % (5.3) | 3 % (5.6) | 73 % (1.1) | 0 % (0.2) |  |
| 21 | dipinto-garden-spring | riduzione a 640×512 | — | 1.39 / 4.8 / 48.7 | 1.39 | 160856 | 27 % (5.6) | 3 % (5.8) | 70 % (1.1) | 0 % (0.3) |  |
| 22 | fiori-winter | rig amiga | +1.37 | 1.37 / 11.8 / 49.9 | 1.37 | 19569 | 82 % (2.1) | 2 % (0.7) | 13 % (0.5) | 4 % (0.8) | sì |
| 23 | brina | contorno | +1.15 | 1.28 / 10.8 / 10.8 | 6.82 | 3 | 54 % (8.4) | 4 % (5.8) | 40 % (5.7) | 1 % (3.0) | sì |
| 24 | brina-semplice | contorno | +1.10 | 1.24 / 10.8 / 10.8 | 4.12 | 3 | 68 % (5.8) | 0 % (0.0) | 17 % (2.1) | 14 % (3.3) | sì |
| 25 | sboccio-spring | sboccio 2 tipi | +0.42 | 1.20 / 10.6 / 38.0 | 7.85 | 20 | 63 % (10.0) | 2 % (3.6) | 28 % (5.4) | 7 % (11.5) |  |
| 26 | sboccio-autumn | sboccio 2 tipi | +0.43 | 0.98 / 10.2 / 39.5 | 7.53 | 21 | 68 % (10.5) | 2 % (4.8) | 24 % (4.3) | 6 % (7.3) |  |
| 27 | dipinto-garden-winter | riduzione a 640×512 | — | 0.96 / 3.7 / 46.0 | 0.96 | 55242 | 24 % (5.1) | 3 % (5.3) | 72 % (0.8) | 2 % (0.2) |  |
| 28 | dipinto-garden-winter | amiga | +0.95 | 0.95 / 2.4 / 34.6 | 0.95 | 259 | 23 % (1.6) | 2 % (1.5) | 59 % (1.0) | 16 % (0.5) |  |
| 29 | montatura-garden-autumn | amiga | +0.94 | 0.94 / 2.6 / 8.6 | 0.94 | 74 | 37 % (1.3) | 17 % (1.3) | 38 % (0.9) | 8 % (0.4) |  |
| 30 | sboccio-summer | sboccio 2 tipi | +0.44 | 0.80 / 9.4 / 42.4 | 6.33 | 23 | 66 % (8.5) | 2 % (4.2) | 30 % (4.3) | 2 % (3.3) |  |
| 31 | brina-semplice | box da 640 | +0.78 | 0.78 / 3.8 / 15.2 | 0.78 | 241 | 87 % (1.4) | 0 % (0.0) | 12 % (0.3) | 1 % (0.0) |  |
| 32 | fiori-summer | box da 640 | +0.78 | 0.78 / 2.3 / 14.0 | 0.78 | 16360 | 72 % (1.1) | 3 % (0.9) | 24 % (0.5) | 1 % (0.2) |  |
| 33 | montatura-garden-summer | amiga | +0.76 | 0.76 / 3.6 / 9.7 | 0.76 | 82 | 54 % (1.5) | 21 % (1.3) | 19 % (0.4) | 6 % (0.2) |  |
| 34 | montatura-garden-spring | amiga | +0.73 | 0.73 / 2.8 / 6.3 | 0.73 | 94 | 59 % (1.1) | 6 % (0.7) | 30 % (0.6) | 6 % (0.2) |  |
| 35 | fiori-winter | box da 640 | +0.54 | 0.67 / 2.0 / 8.0 | 1.91 | 16975 | 76 % (2.8) | 3 % (1.5) | 18 % (0.9) | 3 % (0.9) |  |
| 36 | fiori-spring | box da 640 | +0.42 | 0.65 / 1.9 / 30.1 | 4.09 | 16945 | 72 % (5.7) | 1 % (1.3) | 22 % (2.3) | 4 % (3.5) |  |
| 37 | fiori-summer | modello 1280 | +0.04 | 0.63 / 2.1 / 10.7 | 0.82 | 15924 | 71 % (1.1) | 2 % (0.8) | 26 % (0.5) | 1 % (0.2) |  |
| 38 | fiori-autumn | box da 640 | +0.39 | 0.61 / 1.9 / 5.2 | 2.99 | 14446 | 77 % (4.7) | 1 % (1.5) | 17 % (1.2) | 5 % (2.0) |  |
| 39 | fiori-winter | modello 1280 | +0.08 | 0.57 / 1.7 / 7.1 | 1.99 | 16494 | 76 % (2.9) | 2 % (1.4) | 19 % (1.0) | 3 % (0.9) |  |
| 40 | fiori-spring | modello 1280 | +0.10 | 0.57 / 1.7 / 30.5 | 4.19 | 16383 | 72 % (5.8) | 1 % (1.2) | 22 % (2.4) | 4 % (3.5) |  |
| 41 | brina | modello 1280 | -0.48 | 0.55 / 1.6 / 4.8 | 0.06 | 827 | 56 % (0.1) | 6 % (0.1) | 38 % (0.0) | 0 % (0.0) |  |
| 42 | brina | box da 640 | +0.54 | 0.54 / 1.5 / 4.4 | 0.54 | 748 | 55 % (0.7) | 7 % (0.7) | 38 % (0.4) | 1 % (0.2) |  |
| 43 | montatura-garden-winter | amiga | +0.54 | 0.54 / 2.4 / 11.5 | 0.54 | 82 | 62 % (0.8) | 11 % (0.8) | 13 % (0.2) | 14 % (0.4) |  |
| 44 | brina-semplice | modello 1280 | -0.00 | 0.54 / 2.6 / 7.2 | 0.78 | 261 | 87 % (1.4) | 0 % (0.0) | 12 % (0.3) | 1 % (0.0) |  |
| 45 | brina-semplice | alfa a soglia | +0.52 | 0.53 / 3.6 / 20.9 | 1.30 | 189 | 92 % (2.5) | 0 % (0.0) | 7 % (0.3) | 1 % (0.0) |  |
| 46 | fiori-autumn | modello 1280 | +0.10 | 0.50 / 1.7 / 6.7 | 3.09 | 13968 | 77 % (4.8) | 1 % (1.4) | 17 % (1.3) | 4 % (2.0) |  |
| 47 | brina | alfa a soglia | +0.42 | 0.44 / 2.8 / 12.5 | 0.48 | 693 | 89 % (1.0) | 1 % (0.1) | 9 % (0.1) | 1 % (0.2) |  |
| 48 | fiori-autumn | alfa a 1 bit | +0.21 | 0.36 / 1.0 / 23.9 | 3.29 | 12371 | 79 % (5.3) | 1 % (1.5) | 16 % (1.3) | 4 % (1.9) |  |
| 49 | fiori-summer | alfa a 1 bit | +0.27 | 0.34 / 0.2 / 22.9 | 1.09 | 14665 | 78 % (1.6) | 2 % (0.8) | 20 % (0.5) | 1 % (0.2) |  |
| 50 | fiori-spring | alfa a 1 bit | +0.12 | 0.26 / 0.3 / 16.5 | 4.31 | 14950 | 73 % (6.1) | 1 % (1.2) | 22 % (2.4) | 4 % (3.3) |  |
| 51 | fiori-winter | alfa a 1 bit | +0.13 | 0.23 / 0.2 / 16.9 | 2.13 | 15219 | 78 % (3.1) | 2 % (1.4) | 18 % (1.0) | 3 % (0.9) |  |
| 52 | fiori-winter | banco sprite | +0.08 | 0.21 / 0.0 / 33.4 | 6.35 | 23 | 68 % (8.2) | 2 % (4.3) | 25 % (4.2) | 5 % (5.1) |  |
| 53 | fiori-autumn | schermo | +0.56 | 0.15 / 1.3 / 9.4 | 7.78 | 23 | 69 % (10.8) | 1 % (4.2) | 24 % (4.5) | 6 % (6.6) |  |
| 54 | fiori-spring | schermo | +0.39 | 0.12 / 1.1 / 5.2 | 8.08 | 24 | 65 % (10.1) | 2 % (3.5) | 27 % (5.5) | 7 % (10.5) |  |
| 55 | fiori-summer | schermo | +0.08 | 0.09 / 0.8 / 4.9 | 6.14 | 24 | 68 % (7.8) | 2 % (3.8) | 29 % (4.3) | 2 % (3.2) |  |
| 56 | fiori-spring | banco sprite | +0.00 | 0.08 / 0.0 / 33.6 | 7.70 | 23 | 65 % (9.6) | 2 % (3.5) | 27 % (5.3) | 6 % (9.4) |  |
| 57 | sboccio-winter | sboccio 1 tipo | +0.05 | 0.08 / 0.0 / 13.7 | 6.19 | 23 | 66 % (8.1) | 2 % (4.4) | 28 % (4.1) | 4 % (5.0) |  |
| 58 | fiori-autumn | banco sprite | +0.00 | 0.08 / 0.0 / 16.9 | 7.22 | 23 | 68 % (10.0) | 2 % (4.2) | 24 % (4.3) | 6 % (6.2) |  |
| 59 | fiori-summer | banco sprite | +0.02 | 0.06 / 0.0 / 22.8 | 6.08 | 23 | 68 % (7.8) | 2 % (3.9) | 29 % (4.3) | 2 % (2.8) |  |
| 60 | brina-semplice | schermo | +0.51 | 0.06 / 0.6 / 5.0 | 4.63 | 3 | 69 % (6.6) | 0 % (0.0) | 17 % (2.4) | 14 % (3.6) |  |
| 61 | brina | schermo | +0.46 | 0.06 / 0.6 / 2.3 | 7.28 | 3 | 55 % (9.1) | 4 % (5.8) | 39 % (6.0) | 2 % (4.2) |  |
| 62 | fiori-winter | schermo | +0.27 | 0.06 / 0.5 / 5.8 | 6.54 | 24 | 67 % (8.4) | 2 % (4.2) | 25 % (4.3) | 6 % (6.0) |  |
| 63 | sboccio-summer | sboccio 1 tipo | +0.02 | 0.05 / 0.0 / 14.2 | 5.90 | 23 | 66 % (7.8) | 2 % (4.1) | 30 % (4.1) | 2 % (3.1) |  |
| 64 | sboccio-autumn | sboccio 1 tipo | -0.01 | 0.04 / 0.0 / 16.2 | 7.09 | 23 | 68 % (9.9) | 2 % (4.5) | 24 % (4.0) | 6 % (6.8) |  |
| 65 | sboccio-spring | sboccio 1 tipo | +0.00 | 0.02 / 0.0 / 21.3 | 7.43 | 23 | 63 % (9.4) | 2 % (3.4) | 29 % (5.1) | 7 % (11.0) |  |
| 66 | fiori-summer | rig amiga | +0.00 | 0.00 / 0.0 / 0.0 | 0.00 | 19082 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | sì |

## Le famiglie, stadio per stadio

### fiori-spring

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 19877 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 3.67 / 26.1 / 51.2 | 3.67 | +3.67 | 19958 | 74 % (5.2) | 0 % (0.4) | 21 % (2.0) | 5 % (3.4) |
| `02-box-da-640` | filtro box invece di Lanczos | 4.09 / 25.6 / 49.6 | 0.65 | +0.42 | 16945 | 72 % (5.7) | 1 % (1.3) | 22 % (2.3) | 4 % (3.5) |
| `03-modello` | modello a 1280 px con 4 campioni per pixel, ridotto a 40 col filtro della catena | 4.19 / 26.2 / 49.8 | 0.57 | +0.10 | 16383 | 72 % (5.8) | 1 % (1.2) | 22 % (2.4) | 4 % (3.5) |
| `04-alfa` | alfa a 1 bit decisa sullo sfondo, con le mezzetinte verso lo sfondo | 4.31 / 26.6 / 49.7 | 0.26 | +0.12 | 14950 | 73 % (6.1) | 1 % (1.2) | 22 % (2.4) | 4 % (3.3) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 5.70 / 26.8 / 49.4 | 2.54 | +1.39 | 24 | 66 % (7.2) | 2 % (3.5) | 28 % (4.1) | 3 % (3.5) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 7.70 / 28.4 / 49.4 | 2.38 | +2.00 | 24 | 65 % (9.6) | 2 % (3.5) | 27 % (5.3) | 6 % (9.4) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 7.70 / 28.2 / 49.4 | 0.08 | +0.00 | 23 | 65 % (9.6) | 2 % (3.5) | 27 % (5.3) | 6 % (9.4) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 8.08 / 29.1 / 53.3 | 0.12 | +0.39 | 24 | 65 % (10.1) | 2 % (3.5) | 27 % (5.5) | 7 % (10.5) |

### sboccio-spring

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4739 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 7.43 / 25.6 / 47.8 | — | — | 23 | 63 % (9.4) | 2 % (3.4) | 29 % (5.1) | 7 % (11.0) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 7.43 / 25.6 / 47.8 | 0.02 | +0.00 | 23 | 63 % (9.4) | 2 % (3.4) | 29 % (5.1) | 7 % (11.0) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 7.85 / 25.5 / 47.8 | 1.20 | +0.42 | 20 | 63 % (10.0) | 2 % (3.6) | 28 % (5.4) | 7 % (11.5) |

### fiori-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 19082 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 0.00 / 0.0 / 0.0 | 0.00 | +0.00 | 19082 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `02-box-da-640` | filtro box invece di Lanczos | 0.78 / 2.3 / 14.0 | 0.78 | +0.78 | 16360 | 72 % (1.1) | 3 % (0.9) | 24 % (0.5) | 1 % (0.2) |
| `03-modello` | modello a 1280 px con 4 campioni per pixel, ridotto a 40 col filtro della catena | 0.82 / 2.5 / 9.8 | 0.63 | +0.04 | 15924 | 71 % (1.1) | 2 % (0.8) | 26 % (0.5) | 1 % (0.2) |
| `04-alfa` | alfa a 1 bit decisa sullo sfondo, con le mezzetinte verso lo sfondo | 1.09 / 3.8 / 23.7 | 0.34 | +0.27 | 14665 | 78 % (1.6) | 2 % (0.8) | 20 % (0.5) | 1 % (0.2) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 3.40 / 8.3 / 23.7 | 2.88 | +2.31 | 24 | 64 % (4.1) | 3 % (3.8) | 33 % (2.7) | 0 % (0.3) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 6.05 / 22.5 / 39.8 | 3.06 | +2.65 | 24 | 68 % (7.7) | 2 % (3.9) | 29 % (4.3) | 2 % (2.8) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 6.08 / 22.5 / 39.8 | 0.06 | +0.02 | 23 | 68 % (7.8) | 2 % (3.9) | 29 % (4.3) | 2 % (2.8) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 6.14 / 21.7 / 50.9 | 0.09 | +0.08 | 24 | 68 % (7.8) | 2 % (3.8) | 29 % (4.3) | 2 % (3.2) |

### sboccio-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4492 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 5.88 / 22.5 / 39.7 | — | — | 23 | 65 % (7.8) | 2 % (4.1) | 31 % (4.1) | 2 % (3.1) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 5.90 / 22.5 / 39.7 | 0.05 | +0.02 | 23 | 66 % (7.8) | 2 % (4.1) | 30 % (4.1) | 2 % (3.1) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 6.33 / 22.5 / 46.5 | 0.80 | +0.44 | 23 | 66 % (8.5) | 2 % (4.2) | 30 % (4.3) | 2 % (3.3) |

### fiori-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 17890 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 2.60 / 17.2 / 42.5 | 2.60 | +2.60 | 17375 | 80 % (4.2) | 1 % (0.8) | 14 % (0.9) | 5 % (2.0) |
| `02-box-da-640` | filtro box invece di Lanczos | 2.99 / 17.1 / 41.5 | 0.61 | +0.39 | 14446 | 77 % (4.7) | 1 % (1.5) | 17 % (1.2) | 5 % (2.0) |
| `03-modello` | modello a 1280 px con 4 campioni per pixel, ridotto a 40 col filtro della catena | 3.09 / 17.5 / 43.6 | 0.50 | +0.10 | 13968 | 77 % (4.8) | 1 % (1.4) | 17 % (1.3) | 4 % (2.0) |
| `04-alfa` | alfa a 1 bit decisa sullo sfondo, con le mezzetinte verso lo sfondo | 3.29 / 18.0 / 43.6 | 0.36 | +0.21 | 12371 | 79 % (5.3) | 1 % (1.5) | 16 % (1.3) | 4 % (1.9) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 4.63 / 18.3 / 43.7 | 2.33 | +1.33 | 23 | 69 % (6.5) | 3 % (4.2) | 25 % (2.8) | 3 % (2.1) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 7.22 / 25.2 / 46.1 | 3.37 | +2.59 | 23 | 68 % (10.0) | 2 % (4.2) | 24 % (4.3) | 6 % (6.2) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 7.22 / 25.2 / 46.1 | 0.08 | +0.00 | 23 | 68 % (10.0) | 2 % (4.2) | 24 % (4.3) | 6 % (6.2) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 7.78 / 26.5 / 52.4 | 0.15 | +0.56 | 23 | 69 % (10.8) | 1 % (4.2) | 24 % (4.5) | 6 % (6.6) |

### sboccio-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4331 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 7.10 / 24.8 / 43.7 | — | — | 23 | 68 % (9.9) | 2 % (4.5) | 24 % (4.0) | 6 % (6.8) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 7.09 / 24.8 / 41.2 | 0.04 | -0.01 | 23 | 68 % (9.9) | 2 % (4.5) | 24 % (4.0) | 6 % (6.8) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 7.53 / 24.8 / 41.2 | 0.98 | +0.43 | 21 | 68 % (10.5) | 2 % (4.8) | 24 % (4.3) | 6 % (7.3) |

### fiori-winter

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 19607 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 1.37 / 11.8 / 49.9 | 1.37 | +1.37 | 19569 | 82 % (2.1) | 2 % (0.7) | 13 % (0.5) | 4 % (0.8) |
| `02-box-da-640` | filtro box invece di Lanczos | 1.91 / 11.7 / 51.0 | 0.67 | +0.54 | 16975 | 76 % (2.8) | 3 % (1.5) | 18 % (0.9) | 3 % (0.9) |
| `03-modello` | modello a 1280 px con 4 campioni per pixel, ridotto a 40 col filtro della catena | 1.99 / 11.9 / 53.2 | 0.57 | +0.08 | 16494 | 76 % (2.9) | 2 % (1.4) | 19 % (1.0) | 3 % (0.9) |
| `04-alfa` | alfa a 1 bit decisa sullo sfondo, con le mezzetinte verso lo sfondo | 2.13 / 12.3 / 53.3 | 0.23 | +0.13 | 15219 | 78 % (3.1) | 2 % (1.4) | 18 % (1.0) | 3 % (0.9) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 3.95 / 12.4 / 46.5 | 2.75 | +1.83 | 24 | 67 % (5.0) | 3 % (4.2) | 28 % (2.9) | 2 % (1.1) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 6.27 / 21.2 / 56.3 | 2.79 | +2.32 | 24 | 68 % (8.0) | 2 % (4.2) | 25 % (4.2) | 5 % (5.2) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 6.35 / 21.3 / 56.3 | 0.21 | +0.08 | 23 | 68 % (8.2) | 2 % (4.3) | 25 % (4.2) | 5 % (5.1) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 6.54 / 22.7 / 59.9 | 0.06 | +0.27 | 24 | 67 % (8.4) | 2 % (4.2) | 25 % (4.3) | 6 % (6.0) |

### sboccio-winter

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4618 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 6.14 / 21.1 / 50.3 | — | — | 24 | 66 % (8.0) | 2 % (4.4) | 28 % (4.1) | 4 % (5.0) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 6.19 / 21.1 / 50.3 | 0.08 | +0.05 | 23 | 66 % (8.1) | 2 % (4.4) | 28 % (4.1) | 4 % (5.0) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 6.81 / 22.9 / 50.3 | 1.91 | +0.67 | 20 | 67 % (9.1) | 2 % (5.1) | 27 % (4.4) | 4 % (4.8) |

### brina

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig FROST a 640 px, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 825 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-box-da-640` | filtro box invece di Lanczos | 0.54 / 1.5 / 4.4 | 0.54 | +0.54 | 748 | 55 % (0.7) | 7 % (0.7) | 38 % (0.4) | 1 % (0.2) |
| `02-modello` | modello a 1280 px, ridotto a 40 col filtro della brina | 0.06 / 0.2 / 0.7 | 0.55 | -0.48 | 827 | 56 % (0.1) | 6 % (0.1) | 38 % (0.0) | 0 % (0.0) |
| `03-alfa-soglia` | alfa a 1 bit | 0.48 / 2.8 / 12.3 | 0.44 | +0.42 | 693 | 89 % (1.0) | 1 % (0.1) | 9 % (0.1) | 1 % (0.2) |
| `04-ritocco` | ritocco: luminosità smussata, 3 toni di ghiaccio, cristalli bianchi | 5.67 / 17.5 / 36.8 | 5.48 | +5.19 | 3 | 51 % (6.6) | 5 % (5.8) | 44 % (5.2) | 0 % (0.3) |
| `05-contorno` | contorno nell'ombra (il file `.hhs`) | 6.82 / 17.5 / 36.8 | 1.28 | +1.15 | 3 | 54 % (8.4) | 4 % (5.8) | 40 % (5.7) | 1 % (3.0) |
| `06-schermo` | sul dipinto dello schermo | 7.28 / 18.8 / 36.8 | 0.06 | +0.46 | 3 | 55 % (9.1) | 4 % (5.8) | 39 % (6.0) | 2 % (4.2) |

### brina-semplice

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig FROST_SIMPLE a 640 px, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 401 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-box-da-640` | filtro box invece di Lanczos | 0.78 / 3.8 / 15.2 | 0.78 | +0.78 | 241 | 87 % (1.4) | 0 % (0.0) | 12 % (0.3) | 1 % (0.0) |
| `02-modello` | modello a 1280 px, ridotto a 40 col filtro della brina | 0.78 / 3.5 / 12.3 | 0.54 | -0.00 | 261 | 87 % (1.4) | 0 % (0.0) | 12 % (0.3) | 1 % (0.0) |
| `03-alfa-soglia` | alfa a 1 bit | 1.30 / 5.9 / 20.4 | 0.53 | +0.52 | 189 | 92 % (2.5) | 0 % (0.0) | 7 % (0.3) | 1 % (0.0) |
| `04-ritocco` | ritocco: luminosità smussata, 3 toni di ghiaccio, cristalli bianchi | 3.01 / 9.0 / 20.4 | 2.18 | +1.71 | 3 | 64 % (3.9) | 0 % (0.0) | 20 % (1.8) | 16 % (2.7) |
| `05-contorno` | contorno nell'ombra (il file `.hhs`) | 4.12 / 10.8 / 27.5 | 1.24 | +1.10 | 3 | 68 % (5.8) | 0 % (0.0) | 17 % (2.1) | 14 % (3.3) |
| `06-schermo` | sul dipinto dello schermo | 4.63 / 15.9 / 30.3 | 0.06 | +0.51 | 3 | 69 % (6.6) | 0 % (0.0) | 17 % (2.4) | 14 % (3.6) |

### sagome

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | sagoma del desktop a 640 px, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 12871 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-quadrato` | quadrato di 2 pixel nel tono chiaro del fiore, sullo sprite | 15.67 / 38.1 / 48.2 | 15.67 | +15.67 | 19 | 58 % (11.5) | 0 % (21.3) | 8 % (30.6) | 34 % (32.1) |

### cifre

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | tratti campionati a 448 px, ridotti a 28 (copertura piena) | 0.00 / 0.0 / 0.0 | — | — | 238 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-tre-toni` | copertura in 3 livelli sui colori fissi 0–2 (il file `.hhs`) | 5.46 / 21.5 / 24.8 | 5.46 | +5.46 | 3 | 100 % (6.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |

### montatura-garden-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | montatura nei suoi 24 colori, a 24 bit | 0.00 / 0.0 / 0.0 | — | — | 16 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-amiga` | inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga | 0.94 / 2.6 / 8.6 | 0.94 | +0.94 | 74 | 37 % (1.3) | 17 % (1.3) | 38 % (0.9) | 8 % (0.4) |

### dipinto-garden-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 1.41 / 4.8 / 40.9 | 1.41 | — | 206859 | 24 % (5.3) | 3 % (5.6) | 73 % (1.1) | 0 % (0.2) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 166155 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 6.80 / 23.7 / 36.0 | — | — | 184672 | 6 % (2.3) | 1 % (2.9) | 76 % (7.0) | 17 % (18.1) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 1.78 / 3.8 / 32.3 | 1.78 | +1.78 | 268 | 22 % (2.3) | 3 % (2.2) | 71 % (1.7) | 4 % (1.0) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 1.71 / 3.5 / 32.3 | 1.71 | +1.71 | 268 | 22 % (2.2) | 3 % (2.1) | 71 % (1.6) | 3 % (0.9) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 2.91 / 7.6 / 34.3 | 2.91 | +2.91 | 268 | 23 % (4.0) | 3 % (3.4) | 70 % (2.8) | 3 % (1.6) |
| `05-bayer` (variante) | variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini | 1.89 / 4.0 / 32.3 | 1.89 | +1.89 | 269 | 22 % (2.4) | 3 % (2.3) | 71 % (1.8) | 4 % (1.1) |
| `06-32-globali` (variante) | variante: 32 colori per tutto lo schermo, senza copper, FS a metà | 2.17 / 3.9 / 26.3 | 2.17 | +2.17 | 32 | 19 % (2.5) | 3 % (2.4) | 73 % (2.1) | 4 % (1.6) |

### montatura-garden-spring

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | montatura nei suoi 24 colori, a 24 bit | 0.00 / 0.0 / 0.0 | — | — | 16 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-amiga` | inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga | 0.73 / 2.8 / 6.3 | 0.73 | +0.73 | 94 | 59 % (1.1) | 6 % (0.7) | 30 % (0.6) | 6 % (0.2) |

### dipinto-garden-spring

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 1.39 / 4.8 / 48.7 | 1.39 | — | 160856 | 27 % (5.6) | 3 % (5.8) | 70 % (1.1) | 0 % (0.3) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 144323 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 8.93 / 27.1 / 38.3 | — | — | 149834 | 4 % (2.3) | 1 % (3.7) | 79 % (9.4) | 16 % (22.8) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 1.56 / 3.3 / 37.5 | 1.56 | +1.56 | 270 | 21 % (2.1) | 3 % (1.9) | 73 % (1.5) | 3 % (0.9) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 1.51 / 3.1 / 37.5 | 1.51 | +1.51 | 270 | 21 % (2.0) | 3 % (1.9) | 73 % (1.5) | 3 % (0.8) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 2.75 / 7.5 / 37.5 | 2.75 | +2.75 | 271 | 21 % (3.7) | 3 % (3.5) | 73 % (2.6) | 3 % (1.4) |
| `05-bayer` (variante) | variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini | 1.66 / 3.4 / 37.5 | 1.66 | +1.66 | 270 | 21 % (2.1) | 3 % (2.1) | 73 % (1.6) | 3 % (0.9) |
| `06-32-globali` (variante) | variante: 32 colori per tutto lo schermo, senza copper, FS a metà | 1.94 / 3.6 / 24.8 | 1.94 | +1.94 | 32 | 18 % (2.2) | 3 % (2.2) | 75 % (1.9) | 5 % (1.4) |

### montatura-garden-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | montatura nei suoi 24 colori, a 24 bit | 0.00 / 0.0 / 0.0 | — | — | 16 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-amiga` | inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga | 0.76 / 3.6 / 9.7 | 0.76 | +0.76 | 82 | 54 % (1.5) | 21 % (1.3) | 19 % (0.4) | 6 % (0.2) |

### dipinto-garden-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 1.59 / 5.0 / 45.6 | 1.59 | — | 197670 | 23 % (5.1) | 3 % (5.5) | 74 % (1.3) | 0 % (0.3) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 153570 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 6.90 / 22.7 / 38.5 | — | — | 179410 | 8 % (3.0) | 2 % (4.8) | 85 % (7.6) | 5 % (22.0) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 1.74 / 3.4 / 33.6 | 1.74 | +1.74 | 261 | 21 % (2.1) | 3 % (1.9) | 74 % (1.7) | 1 % (1.2) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 1.68 / 3.2 / 33.6 | 1.68 | +1.68 | 257 | 21 % (2.0) | 3 % (1.8) | 74 % (1.6) | 1 % (1.2) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 3.08 / 7.8 / 33.6 | 3.08 | +3.08 | 264 | 22 % (3.8) | 3 % (3.3) | 73 % (2.9) | 1 % (1.8) |
| `05-bayer` (variante) | variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini | 1.86 / 3.6 / 33.6 | 1.86 | +1.86 | 260 | 21 % (2.2) | 3 % (2.0) | 74 % (1.8) | 1 % (1.4) |
| `06-32-globali` (variante) | variante: 32 colori per tutto lo schermo, senza copper, FS a metà | 1.97 / 3.5 / 27.2 | 1.97 | +1.97 | 32 | 19 % (2.0) | 3 % (2.0) | 76 % (1.9) | 2 % (2.2) |

### montatura-garden-winter

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | montatura nei suoi 24 colori, a 24 bit | 0.00 / 0.0 / 0.0 | — | — | 16 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-amiga` | inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga | 0.54 / 2.4 / 11.5 | 0.54 | +0.54 | 82 | 62 % (0.8) | 11 % (0.8) | 13 % (0.2) | 14 % (0.4) |

### dipinto-garden-winter

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 0.96 / 3.7 / 46.0 | 0.96 | — | 55242 | 24 % (5.1) | 3 % (5.3) | 72 % (0.8) | 2 % (0.2) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 52308 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 9.18 / 26.9 / 37.8 | — | — | 51629 | 4 % (2.6) | 1 % (4.0) | 41 % (6.8) | 54 % (17.4) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 0.95 / 2.4 / 34.6 | 0.95 | +0.95 | 259 | 23 % (1.6) | 2 % (1.5) | 59 % (1.0) | 16 % (0.5) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 0.91 / 2.2 / 34.6 | 0.91 | +0.91 | 256 | 24 % (1.5) | 2 % (1.4) | 59 % (1.0) | 16 % (0.5) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 1.56 / 4.5 / 35.7 | 1.56 | +1.56 | 262 | 23 % (2.5) | 2 % (2.3) | 56 % (1.6) | 19 % (1.1) |
| `05-bayer` (variante) | variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini | 1.03 / 2.6 / 34.6 | 1.03 | +1.03 | 258 | 23 % (1.7) | 2 % (1.6) | 59 % (1.1) | 16 % (0.6) |
| `06-32-globali` (variante) | variante: 32 colori per tutto lo schermo, senza copper, FS a metà | 1.18 / 2.5 / 32.2 | 1.18 | +1.18 | 32 | 19 % (1.6) | 2 % (1.6) | 58 % (1.2) | 22 % (0.9) |

## I fiori per fotogramma

La differenza media dal riferimento ideale, per riga della tavola.

| stagione | stadio | aperto | aperto 2/3 | aperto 1/3 | bocciolo | girato 30° | girato 60° |
|---|---|--:|--:|--:|--:|--:|--:|
| spring | alfa a soglia | 4.40 | 4.87 | 5.50 | 6.33 | 4.44 | 4.44 |
| spring | 24 colori fissi | 6.00 | 6.31 | 6.81 | 7.61 | 6.06 | 6.09 |
| spring | contorno | 7.43 | 7.88 | 8.48 | 9.57 | 7.48 | 7.41 |
| summer | alfa a soglia | 1.08 | 1.28 | 1.42 | 1.69 | 1.09 | 1.07 |
| summer | 24 colori fissi | 3.68 | 3.79 | 3.87 | 3.98 | 3.67 | 3.65 |
| summer | contorno | 5.88 | 6.23 | 6.42 | 6.99 | 5.88 | 5.76 |
| autumn | alfa a soglia | 3.61 | 3.74 | 3.77 | 3.92 | 3.68 | 3.70 |
| autumn | 24 colori fissi | 5.15 | 5.25 | 5.20 | 5.28 | 5.19 | 5.21 |
| autumn | contorno | 7.10 | 7.29 | 7.70 | 8.42 | 7.17 | 7.21 |
| winter | alfa a soglia | 2.26 | 2.41 | 2.56 | 2.96 | 2.24 | 2.18 |
| winter | 24 colori fissi | 4.36 | 4.41 | 4.41 | 4.68 | 4.29 | 4.23 |
| winter | contorno | 6.14 | 6.40 | 6.80 | 7.56 | 6.11 | 6.03 |

## Il banco degli sprite, per fiore

La coppia che cade ha 13 colori: quelli dei due fiori, tutti i fotogrammi, e i meno usati si fondono nel più vicino. Per ogni fiore, con ognuno dei 6 compagni possibili (anche se stesso): quanti colori usa la coppia, la differenza media dal fiore del campo e quella con il compagno peggiore.

| stagione | posto | fiore | colori della coppia | ΔE medio | ΔE peggiore (compagno) |
|---|--:|---|--:|--:|--:|
| spring | 0 | rengyō | 4–15 | 0.00 | 0.00 (fuji) |
| spring | 1 | nemofila | 12–22 | 0.03 | 0.06 (botan) |
| spring | 2 | botan | 11–22 | 0.06 | 0.26 (nemofila) |
| spring | 3 | asebi | 13–18 | 0.04 | 0.08 (nemofila) |
| spring | 4 | sakura | 8–17 | 0.00 | 0.00 (asebi) |
| spring | 5 | fuji | 7–17 | 0.02 | 0.11 (botan) |
| summer | 0 | himawari | 7–18 | 0.00 | 0.00 (hanashōbu) |
| summer | 1 | ajisai | 8–18 | 0.02 | 0.05 (hanashōbu) |
| summer | 2 | sarusuberi | 8–18 | 0.02 | 0.11 (ajisai) |
| summer | 3 | kuchinashi | 5–17 | 0.00 | 0.00 (hanashōbu) |
| summer | 4 | hasu | 7–17 | 0.00 | 0.02 (hanashōbu) |
| summer | 5 | hanashōbu | 15–18 | 0.10 | 0.25 (ajisai) |
| autumn | 0 | kiku | 4–12 | 0.00 | 0.00 (hagi) |
| autumn | 1 | rindō | 9–17 | 0.02 | 0.09 (kosumosu) |
| autumn | 2 | higanbana | 6–16 | 0.01 | 0.06 (shūmeigiku) |
| autumn | 3 | shūmeigiku | 10–16 | 0.02 | 0.11 (rindō) |
| autumn | 4 | kosumosu | 10–17 | 0.02 | 0.12 (rindō) |
| autumn | 5 | hagi | 10–16 | 0.04 | 0.15 (shūmeigiku) |
| winter | 0 | fukujusō | 6–15 | 0.00 | 0.01 (habotan) |
| winter | 1 | ryū no tama | 10–20 | 0.03 | 0.08 (habotan) |
| winter | 2 | kantsubaki | 10–20 | 0.09 | 0.23 (habotan) |
| winter | 3 | suisen | 7–15 | 0.06 | 0.19 (habotan) |
| winter | 4 | ume | 12–20 | 0.08 | 0.38 (ryū no tama) |
| winter | 5 | habotan | 12–20 | 0.12 | 0.39 (ryū no tama) |

## Lo sboccio, per fiore

I fiori aperti del gruppo negli 8 colori riservati: da soli, e con il secondo tipo peggiore.

| stagione | posto | fiore | ΔE un tipo | ΔE due tipi (compagno) |
|---|--:|---|--:|--:|
| spring | 0 | rengyō | 0.00 | 0.03 (botan) |
| spring | 1 | nemofila | 0.02 | 1.90 (botan) |
| spring | 2 | botan | 0.07 | 1.11 (nemofila) |
| spring | 3 | asebi | 0.04 | 1.96 (sakura) |
| spring | 4 | sakura | 0.00 | 1.13 (nemofila) |
| spring | 5 | fuji | 0.00 | 1.78 (botan) |
| summer | 0 | himawari | 0.00 | 1.42 (ajisai) |
| summer | 1 | ajisai | 0.00 | 0.99 (sarusuberi) |
| summer | 2 | sarusuberi | 0.00 | 0.56 (kuchinashi) |
| summer | 3 | kuchinashi | 0.00 | 0.17 (hanashōbu) |
| summer | 4 | hasu | 0.00 | 0.15 (hanashōbu) |
| summer | 5 | hanashōbu | 0.31 | 1.78 (ajisai) |
| autumn | 0 | kiku | 0.00 | 0.00 (hagi) |
| autumn | 1 | rindō | 0.05 | 1.70 (kosumosu) |
| autumn | 2 | higanbana | 0.00 | 0.73 (shūmeigiku) |
| autumn | 3 | shūmeigiku | 0.10 | 1.28 (hagi) |
| autumn | 4 | kosumosu | 0.00 | 1.11 (rindō) |
| autumn | 5 | hagi | 0.11 | 1.91 (rindō) |
| winter | 0 | fukujusō | 0.00 | 1.31 (habotan) |
| winter | 1 | ryū no tama | 0.07 | 5.16 (habotan) |
| winter | 2 | kantsubaki | 0.08 | 1.30 (ryū no tama) |
| winter | 3 | suisen | 0.00 | 2.03 (ryū no tama) |
| winter | 4 | ume | 0.01 | 1.07 (ryū no tama) |
| winter | 5 | habotan | 0.27 | 2.12 (kantsubaki) |

## Il taglio e la riduzione dei dipinti

Il dipinto ridotto a 640×512, ingrandito di nuovo con Lanczos, contro il taglio a piena risoluzione: la differenza è il dettaglio che lo schermo non può tenere.

| dipinto | originale | taglio 4:3 | colori dell'originale | colori del ridotto | ΔE media / p95 / max |
|---|---|---|--:|--:|--:|
| garden-autumn | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 253312 | 206859 | 1.41 / 4.8 / 40.9 |
| garden-spring | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 169268 | 160856 | 1.39 / 4.8 / 48.7 |
| garden-summer | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 168437 | 197670 | 1.59 / 5.0 / 45.6 |
| garden-winter | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 73677 | 55242 | 0.96 / 3.7 / 46.0 |

## I passi dei fiori, fiore per fiore

La differenza media di ogni passo dallo stadio di prima, sui sei fotogrammi del fiore; l'ultima colonna è il totale, dal riferimento ideale al file `.hhs`.

| stagione | posto | fiore | rig amiga | modello 1280 | alfa a 1 bit | 24 colori fissi | contorno | ideale → `.hhs` |
|---|--:|---|--:|--:|--:|--:|--:|--:|
| spring | 0 | rengyō | 0.00 | 0.52 | 0.39 | 3.30 | 2.99 | 5.26 |
| spring | 1 | nemofila | 0.00 | 0.81 | 0.21 | 3.50 | 1.79 | 4.67 |
| spring | 2 | botan | 0.00 | 0.71 | 0.20 | 2.94 | 2.29 | 4.70 |
| spring | 3 | asebi | 16.46 | 0.67 | 0.57 | 4.61 | 2.67 | 18.31 |
| spring | 4 | sakura | 0.00 | 0.57 | 0.33 | 2.47 | 2.24 | 4.09 |
| spring | 5 | fuji | 9.69 | 0.86 | 0.41 | 4.21 | 4.55 | 12.64 |
| summer | 0 | himawari | 0.00 | 0.79 | 0.53 | 5.06 | 2.50 | 7.10 |
| summer | 1 | ajisai | 0.00 | 0.91 | 0.39 | 3.38 | 2.55 | 5.15 |
| summer | 2 | sarusuberi | 0.00 | 0.69 | 0.34 | 4.13 | 3.70 | 6.63 |
| summer | 3 | kuchinashi | 0.00 | 0.45 | 0.43 | 1.00 | 5.45 | 5.72 |
| summer | 4 | hasu | 0.00 | 0.56 | 0.37 | 3.74 | 2.09 | 4.94 |
| summer | 5 | hanashōbu | 0.00 | 0.99 | 0.35 | 4.63 | 3.59 | 7.12 |
| autumn | 0 | kiku | 0.00 | 0.64 | 0.48 | 2.70 | 4.14 | 5.94 |
| autumn | 1 | rindō | 0.00 | 0.68 | 0.43 | 4.17 | 3.04 | 6.09 |
| autumn | 2 | higanbana | 5.67 | 0.57 | 0.48 | 3.59 | 5.01 | 8.87 |
| autumn | 3 | shūmeigiku | 0.00 | 0.45 | 0.50 | 1.99 | 3.84 | 5.17 |
| autumn | 4 | kosumosu | 0.00 | 0.69 | 0.37 | 2.93 | 2.53 | 4.79 |
| autumn | 5 | hagi | 13.35 | 0.78 | 0.48 | 5.14 | 4.42 | 15.00 |
| winter | 0 | fukujusō | 0.00 | 0.54 | 0.41 | 3.30 | 2.44 | 4.56 |
| winter | 1 | ryū no tama | 9.62 | 0.84 | 0.34 | 5.01 | 6.02 | 13.85 |
| winter | 2 | kantsubaki | 0.00 | 0.61 | 0.19 | 3.43 | 3.11 | 5.50 |
| winter | 3 | suisen | 0.00 | 0.49 | 0.38 | 1.85 | 3.64 | 4.90 |
| winter | 4 | ume | 0.00 | 0.71 | 0.26 | 3.48 | 1.95 | 4.69 |
| winter | 5 | habotan | 0.00 | 0.84 | 0.16 | 4.20 | 1.78 | 5.30 |

## Le varianti dei dipinti, da vicino e da lontano

Da vicino: la differenza pixel per pixel dal riferimento, che punisce ogni punto della retinatura. Da lontano: tutte e due le immagini sfocate con il nucleo 1 4 6 4 1, come le vede l'occhio a distanza di gioco, dove la retinatura si fonde e restano le fasce e i colori sbagliati. Media / p95, sui pixel del dipinto.

| dipinto | stadio | da vicino | da lontano |
|---|---|--:|--:|
| garden-autumn | amiga | 1.78 / 3.8 | 0.92 / 2.1 |
| garden-autumn | senza retinatura | 1.71 / 3.5 | 1.08 / 2.3 |
| garden-autumn | fs piena | 2.91 / 7.6 | 1.11 / 2.9 |
| garden-autumn | bayer 4x4 | 1.89 / 4.0 | 1.07 / 2.3 |
| garden-autumn | 32 globali | 2.17 / 3.9 | 1.10 / 2.3 |
| garden-spring | amiga | 1.56 / 3.3 | 0.86 / 2.0 |
| garden-spring | senza retinatura | 1.51 / 3.1 | 0.97 / 2.2 |
| garden-spring | fs piena | 2.75 / 7.5 | 1.06 / 2.6 |
| garden-spring | bayer 4x4 | 1.66 / 3.4 | 0.97 / 2.2 |
| garden-spring | 32 globali | 1.94 / 3.6 | 1.04 / 2.2 |
| garden-summer | amiga | 1.74 / 3.4 | 0.99 / 2.1 |
| garden-summer | senza retinatura | 1.68 / 3.2 | 1.11 / 2.3 |
| garden-summer | fs piena | 3.08 / 7.8 | 1.25 / 3.1 |
| garden-summer | bayer 4x4 | 1.86 / 3.6 | 1.12 / 2.3 |
| garden-summer | 32 globali | 1.97 / 3.5 | 1.06 / 2.1 |
| garden-winter | amiga | 0.95 / 2.4 | 0.48 / 1.3 |
| garden-winter | senza retinatura | 0.91 / 2.2 | 0.57 / 1.4 |
| garden-winter | fs piena | 1.56 / 4.5 | 0.50 / 1.4 |
| garden-winter | bayer 4x4 | 1.03 / 2.6 | 0.54 / 1.4 |
| garden-winter | 32 globali | 1.18 / 2.5 | 0.57 / 1.3 |
