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
| 1 | sagome: quadrato amiga | 1 | 15.35 / 38.8 / 48.5 | +15.35 | sì |
| 2 | cifre: tre toni | 1 | 9.18 / 31.9 / 40.9 | +9.18 |  |
| 3 | brina: ritocco 3 toni | 1 | 5.61 / 16.8 / 37.2 | +2.97 | sì |
| 4 | fiori: contorno | 4 | 3.25 / 33.9 / 45.4 | +2.14 | sì |
| 5 | brina: modello 160 | 1 | 2.97 / 5.8 / 6.9 | +2.48 |  |
| 6 | fiori: modello 160 | 4 | 2.68 / 6.3 / 17.0 | +1.81 |  |
| 7 | fiori: rig amiga | 4 | 1.93 / 26.1 / 53.9 | +1.93 | sì |
| 8 | fiori: 24 colori fissi | 4 | 1.74 / 6.2 / 17.2 | +0.53 |  |
| 9 | dipinto: amiga | 4 | 1.51 / 3.8 / 37.5 | +1.51 |  |
| 10 | dipinto: riduzione a 640×512 | 4 | 1.34 / 5.0 / 48.7 | — |  |
| 11 | brina: contorno | 1 | 1.27 / 10.8 / 10.8 | +0.99 | sì |
| 12 | fiori: alfa a soglia | 4 | 1.05 / 9.3 / 30.9 | +0.59 |  |
| 13 | montatura: amiga | 4 | 0.74 / 3.6 / 11.5 | +0.74 |  |
| 14 | fiori: box da 640 | 4 | 0.69 / 2.3 / 28.9 | +0.54 |  |
| 15 | brina: box da 640 | 1 | 0.55 / 1.5 / 4.5 | +0.55 |  |
| 16 | brina: alfa a soglia | 1 | 0.39 / 3.0 / 14.8 | +0.18 |  |
| 17 | sboccio: sboccio 2 tipi | 4 | 0.36 / 0.0 / 36.0 | +0.13 |  |
| 18 | fiori: schermo | 4 | 0.15 / 1.6 / 11.1 | +0.37 |  |
| 19 | brina: schermo | 1 | 0.08 / 0.8 / 2.3 | +0.39 |  |
| 20 | fiori: banco sprite | 4 | 0.03 / 0.0 / 25.1 | +0.00 |  |
| 21 | sboccio: sboccio 1 tipo | 4 | 0.01 / 0.0 / 16.6 | -0.00 |  |

## La classifica dei passi, famiglia per famiglia

Ogni passo della catena vera, dal più costoso per la differenza media dallo stadio di prima; Δ ideale: di quanto cresce la differenza media dal riferimento ideale. «Voluto» segna i passi che cambiano l'immagine apposta. Le zone dicono quanta parte della differenza dal riferimento sta sui bordi, nei dettagli piccoli, nelle sfumature e nelle campiture piatte (tra parentesi la media nella zona).

| # | famiglia | passo | Δ ideale | ΔE dal precedente (media / p95 / max) | ΔE dall'ideale | colori | bordo | dettaglio | sfumatura | piatto | voluto |
|--:|---|---|--:|--:|--:|--:|--:|--:|--:|--:|---|
| 1 | sagome | quadrato amiga | +15.35 | 15.35 / 38.8 / 48.5 | 15.35 | 21 | 59 % (11.4) | 0 % (26.2) | 7 % (29.4) | 33 % (31.0) | sì |
| 2 | cifre | tre toni | +9.18 | 9.18 / 31.9 / 40.9 | 9.18 | 3 | 100 % (10.1) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |  |
| 3 | brina | ritocco 3 toni | +2.97 | 5.61 / 16.8 / 37.2 | 6.17 | 3 | 50 % (7.1) | 5 % (5.5) | 45 % (5.7) | 0 % (0.3) | sì |
| 4 | fiori-autumn | contorno | +2.50 | 4.23 / 33.9 / 42.5 | 8.09 | 23 | 70 % (11.4) | 2 % (5.1) | 24 % (4.8) | 4 % (5.2) | sì |
| 5 | fiori-spring | rig amiga | +3.70 | 3.70 / 26.1 / 53.8 | 3.70 | 19883 | 74 % (5.3) | 0 % (0.4) | 21 % (2.0) | 5 % (3.4) | sì |
| 6 | brina-semplice | ritocco 3 toni | +0.56 | 3.54 / 7.9 / 24.3 | 3.56 | 3 | 69 % (5.1) | 0 % (0.0) | 18 % (1.8) | 13 % (2.7) | sì |
| 7 | fiori-summer | contorno | +2.36 | 3.43 / 21.4 / 45.4 | 6.93 | 24 | 72 % (9.4) | 2 % (4.8) | 26 % (4.3) | 1 % (1.9) | sì |
| 8 | brina | modello 160 | +2.48 | 2.97 / 5.8 / 6.9 | 3.03 | 741 | 40 % (2.9) | 7 % (3.9) | 52 % (3.2) | 0 % (0.3) |  |
| 9 | fiori-winter | contorno | +2.15 | 2.95 / 22.0 / 24.6 | 6.96 | 24 | 69 % (9.2) | 2 % (5.2) | 26 % (4.7) | 3 % (3.1) | sì |
| 10 | fiori-summer | modello 160 | +2.22 | 2.84 / 6.3 / 14.4 | 3.01 | 15578 | 60 % (3.4) | 3 % (3.5) | 36 % (2.7) | 0 % (0.5) |  |
| 11 | fiori-spring | modello 160 | +1.75 | 2.70 / 5.8 / 17.0 | 5.88 | 16239 | 63 % (7.2) | 3 % (4.0) | 31 % (4.7) | 3 % (3.5) |  |
| 12 | fiori-winter | modello 160 | +1.82 | 2.68 / 5.9 / 16.1 | 3.75 | 15881 | 63 % (4.5) | 4 % (4.3) | 32 % (3.1) | 1 % (0.9) |  |
| 13 | fiori-autumn | rig amiga | +2.64 | 2.64 / 17.5 / 41.1 | 2.64 | 17639 | 80 % (4.3) | 1 % (1.1) | 13 % (0.9) | 5 % (2.1) | sì |
| 14 | fiori-autumn | modello 160 | +1.46 | 2.52 / 6.0 / 12.9 | 4.50 | 13450 | 66 % (6.0) | 3 % (4.2) | 28 % (3.1) | 3 % (1.9) |  |
| 15 | fiori-spring | contorno | +1.55 | 2.39 / 16.8 / 20.5 | 8.22 | 23 | 65 % (10.3) | 2 % (4.8) | 29 % (6.0) | 4 % (6.9) | sì |
| 16 | brina-semplice | modello 160 | +1.90 | 2.28 / 5.8 / 13.4 | 2.69 | 254 | 64 % (3.6) | 0 % (0.0) | 27 % (2.1) | 9 % (1.4) |  |
| 17 | fiori-winter | 24 colori fissi | +0.62 | 1.97 / 6.2 / 14.7 | 4.81 | 24 | 66 % (6.1) | 4 % (5.1) | 29 % (3.6) | 1 % (1.1) |  |
| 18 | fiori-summer | 24 colori fissi | +0.73 | 1.90 / 6.1 / 14.9 | 4.57 | 24 | 68 % (5.8) | 3 % (4.8) | 29 % (3.2) | 0 % (0.5) |  |
| 19 | dipinto-garden-autumn | amiga | +1.78 | 1.78 / 3.8 / 32.3 | 1.78 | 268 | 22 % (2.3) | 3 % (2.2) | 71 % (1.7) | 4 % (1.0) |  |
| 20 | dipinto-garden-summer | amiga | +1.74 | 1.74 / 3.4 / 33.6 | 1.74 | 261 | 21 % (2.1) | 3 % (1.9) | 74 % (1.7) | 1 % (1.2) |  |
| 21 | fiori-spring | 24 colori fissi | +0.39 | 1.69 / 4.4 / 17.2 | 6.67 | 23 | 65 % (8.3) | 3 % (4.8) | 30 % (5.1) | 2 % (3.2) |  |
| 22 | dipinto-garden-summer | riduzione a 640×512 | — | 1.59 / 5.0 / 45.6 | 1.59 | 197671 | 23 % (5.1) | 3 % (5.5) | 74 % (1.3) | 0 % (0.3) |  |
| 23 | dipinto-garden-spring | amiga | +1.56 | 1.56 / 3.3 / 37.5 | 1.56 | 270 | 21 % (2.1) | 3 % (1.9) | 73 % (1.5) | 3 % (0.9) |  |
| 24 | dipinto-garden-autumn | riduzione a 640×512 | — | 1.41 / 4.8 / 40.9 | 1.41 | 206858 | 24 % (5.3) | 3 % (5.6) | 73 % (1.1) | 0 % (0.2) |  |
| 25 | dipinto-garden-spring | riduzione a 640×512 | — | 1.39 / 4.8 / 48.7 | 1.39 | 160857 | 27 % (5.6) | 3 % (5.8) | 70 % (1.1) | 0 % (0.3) |  |
| 26 | fiori-autumn | 24 colori fissi | +0.39 | 1.39 / 4.9 / 12.4 | 5.59 | 23 | 70 % (7.8) | 3 % (5.1) | 26 % (3.5) | 2 % (1.8) |  |
| 27 | fiori-winter | rig amiga | +1.39 | 1.39 / 11.7 / 53.9 | 1.39 | 19576 | 82 % (2.2) | 2 % (0.7) | 13 % (0.5) | 4 % (0.9) | sì |
| 28 | fiori-autumn | alfa a soglia | +0.71 | 1.32 / 8.8 / 30.9 | 5.21 | 9110 | 71 % (7.4) | 2 % (4.1) | 24 % (3.1) | 2 % (1.8) |  |
| 29 | brina-semplice | contorno | +0.97 | 1.27 / 10.8 / 10.8 | 4.53 | 3 | 73 % (6.8) | 0 % (0.0) | 15 % (2.0) | 12 % (3.1) | sì |
| 30 | brina | contorno | +0.99 | 1.27 / 10.8 / 10.8 | 7.16 | 3 | 53 % (8.9) | 4 % (5.5) | 42 % (6.2) | 0 % (1.1) | sì |
| 31 | fiori-summer | alfa a soglia | +0.84 | 1.24 / 9.3 / 29.6 | 3.84 | 12265 | 69 % (5.0) | 2 % (3.5) | 28 % (2.6) | 0 % (0.5) |  |
| 32 | dipinto-garden-winter | riduzione a 640×512 | — | 0.96 / 3.7 / 46.0 | 0.96 | 55242 | 24 % (5.1) | 3 % (5.3) | 72 % (0.8) | 2 % (0.2) |  |
| 33 | dipinto-garden-winter | amiga | +0.95 | 0.95 / 2.4 / 34.6 | 0.95 | 259 | 23 % (1.6) | 2 % (1.5) | 59 % (1.0) | 16 % (0.5) |  |
| 34 | montatura-garden-autumn | amiga | +0.94 | 0.94 / 2.6 / 8.6 | 0.94 | 74 | 37 % (1.3) | 17 % (1.3) | 38 % (0.9) | 8 % (0.4) |  |
| 35 | fiori-spring | alfa a soglia | +0.40 | 0.90 / 6.5 / 23.8 | 6.28 | 12800 | 66 % (7.9) | 3 % (4.0) | 29 % (4.7) | 3 % (3.2) |  |
| 36 | fiori-summer | box da 640 | +0.79 | 0.79 / 2.3 / 14.5 | 0.79 | 16484 | 72 % (1.1) | 3 % (0.8) | 25 % (0.5) | 1 % (0.2) |  |
| 37 | brina-semplice | box da 640 | +0.79 | 0.79 / 3.8 / 15.2 | 0.79 | 212 | 87 % (1.4) | 0 % (0.0) | 12 % (0.3) | 1 % (0.0) |  |
| 38 | fiori-winter | alfa a soglia | +0.44 | 0.76 / 5.7 / 22.2 | 4.19 | 13058 | 67 % (5.3) | 3 % (4.3) | 28 % (3.1) | 1 % (0.9) |  |
| 39 | montatura-garden-summer | amiga | +0.75 | 0.75 / 3.6 / 9.7 | 0.75 | 82 | 54 % (1.5) | 22 % (1.3) | 19 % (0.4) | 6 % (0.2) |  |
| 40 | montatura-garden-spring | amiga | +0.73 | 0.73 / 2.8 / 6.3 | 0.73 | 94 | 59 % (1.1) | 6 % (0.7) | 30 % (0.6) | 6 % (0.2) |  |
| 41 | fiori-winter | box da 640 | +0.55 | 0.68 / 2.0 / 8.3 | 1.93 | 16975 | 76 % (2.8) | 3 % (1.5) | 18 % (0.9) | 3 % (1.0) |  |
| 42 | fiori-spring | box da 640 | +0.42 | 0.66 / 1.9 / 28.9 | 4.13 | 16989 | 72 % (5.7) | 1 % (1.2) | 22 % (2.4) | 4 % (3.5) |  |
| 43 | brina-semplice | alfa a soglia | +0.31 | 0.66 / 4.2 / 23.6 | 3.00 | 136 | 68 % (4.2) | 0 % (0.0) | 24 % (2.1) | 8 % (1.4) |  |
| 44 | fiori-autumn | box da 640 | +0.40 | 0.62 / 1.8 / 5.5 | 3.04 | 14639 | 77 % (4.7) | 2 % (1.8) | 16 % (1.2) | 5 % (2.1) |  |
| 45 | brina | box da 640 | +0.55 | 0.55 / 1.5 / 4.5 | 0.55 | 751 | 54 % (0.7) | 7 % (0.7) | 38 % (0.4) | 1 % (0.2) |  |
| 46 | montatura-garden-winter | amiga | +0.54 | 0.54 / 2.4 / 11.5 | 0.54 | 82 | 62 % (0.8) | 11 % (0.8) | 13 % (0.2) | 14 % (0.4) |  |
| 47 | sboccio-autumn | sboccio 2 tipi | +0.25 | 0.46 / 0.0 / 26.8 | 8.35 | 20 | 69 % (11.8) | 2 % (6.0) | 24 % (4.8) | 5 % (6.3) |  |
| 48 | sboccio-winter | sboccio 2 tipi | +0.13 | 0.44 / 0.0 / 36.0 | 6.95 | 19 | 68 % (9.4) | 2 % (5.1) | 27 % (4.6) | 3 % (3.4) |  |
| 49 | brina | alfa a soglia | +0.18 | 0.39 / 3.0 / 14.8 | 3.21 | 662 | 44 % (3.3) | 7 % (3.9) | 49 % (3.2) | 0 % (0.3) |  |
| 50 | sboccio-spring | sboccio 2 tipi | -0.01 | 0.29 / 0.0 / 26.5 | 8.10 | 20 | 63 % (10.2) | 2 % (4.6) | 30 % (5.8) | 5 % (9.2) |  |
| 51 | sboccio-summer | sboccio 2 tipi | +0.13 | 0.23 / 0.0 / 25.6 | 6.85 | 21 | 69 % (9.6) | 2 % (4.9) | 28 % (4.3) | 1 % (2.0) |  |
| 52 | fiori-autumn | schermo | +0.67 | 0.21 / 1.6 / 9.4 | 8.76 | 23 | 70 % (12.4) | 2 % (5.1) | 23 % (5.0) | 5 % (5.9) |  |
| 53 | fiori-spring | schermo | +0.41 | 0.16 / 1.3 / 5.2 | 8.63 | 23 | 65 % (10.8) | 2 % (4.8) | 28 % (6.2) | 4 % (7.9) |  |
| 54 | fiori-summer | schermo | +0.18 | 0.13 / 1.3 / 11.1 | 7.11 | 24 | 71 % (9.6) | 2 % (4.8) | 26 % (4.4) | 1 % (2.5) |  |
| 55 | fiori-winter | schermo | +0.23 | 0.09 / 0.7 / 7.1 | 7.19 | 24 | 69 % (9.4) | 2 % (5.2) | 25 % (4.8) | 3 % (3.9) |  |
| 56 | brina | schermo | +0.39 | 0.08 / 0.8 / 2.3 | 7.55 | 3 | 54 % (9.5) | 4 % (5.5) | 41 % (6.4) | 1 % (2.0) |  |
| 57 | brina-semplice | schermo | +0.46 | 0.08 / 0.7 / 5.0 | 4.99 | 3 | 74 % (7.6) | 0 % (0.0) | 15 % (2.1) | 12 % (3.3) |  |
| 58 | fiori-winter | banco sprite | -0.00 | 0.07 / 0.0 / 25.1 | 6.95 | 22 | 69 % (9.1) | 2 % (5.2) | 26 % (4.7) | 3 % (3.1) |  |
| 59 | fiori-autumn | banco sprite | +0.01 | 0.02 / 0.0 / 21.8 | 8.10 | 22 | 70 % (11.4) | 2 % (5.1) | 24 % (4.8) | 4 % (5.2) |  |
| 60 | fiori-spring | banco sprite | +0.01 | 0.02 / 0.0 / 21.2 | 8.23 | 23 | 65 % (10.3) | 2 % (4.8) | 29 % (6.0) | 4 % (6.9) |  |
| 61 | sboccio-winter | sboccio 1 tipo | +0.00 | 0.01 / 0.0 / 8.4 | 6.81 | 23 | 67 % (9.1) | 2 % (5.1) | 28 % (4.6) | 3 % (3.4) |  |
| 62 | sboccio-spring | sboccio 1 tipo | -0.00 | 0.01 / 0.0 / 16.6 | 8.11 | 23 | 63 % (10.2) | 2 % (4.5) | 30 % (5.8) | 5 % (9.4) |  |
| 63 | fiori-summer | banco sprite | +0.00 | 0.00 / 0.0 / 16.4 | 6.93 | 24 | 72 % (9.4) | 2 % (4.8) | 26 % (4.3) | 1 % (1.9) |  |
| 64 | sboccio-autumn | sboccio 1 tipo | +0.00 | 0.00 / 0.0 / 9.8 | 8.10 | 23 | 69 % (11.5) | 2 % (5.7) | 24 % (4.6) | 5 % (6.4) |  |
| 65 | fiori-summer | rig amiga | +0.00 | 0.00 / 0.0 / 0.0 | 0.00 | 19080 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | sì |
| 66 | sboccio-summer | sboccio 1 tipo | +0.00 | 0.00 / 0.0 / 0.0 | 6.72 | 24 | 69 % (9.4) | 2 % (4.8) | 28 % (4.2) | 1 % (2.0) |  |

## Le famiglie, stadio per stadio

### fiori-spring

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 19826 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 3.70 / 26.1 / 53.8 | 3.70 | +3.70 | 19883 | 74 % (5.3) | 0 % (0.4) | 21 % (2.0) | 5 % (3.4) |
| `02-box-da-640` | filtro box invece di Lanczos | 4.13 / 25.6 / 51.5 | 0.66 | +0.42 | 16989 | 72 % (5.7) | 1 % (1.2) | 22 % (2.4) | 4 % (3.5) |
| `03-modello-160` | modello a 160 px senza supersampling, box a 40 (`shrink`) | 5.88 / 26.2 / 54.6 | 2.70 | +1.75 | 16239 | 63 % (7.2) | 3 % (4.0) | 31 % (4.7) | 3 % (3.5) |
| `04-alfa-soglia` | alfa a 1 bit: si disegna se copre almeno metà | 6.28 / 28.7 / 54.6 | 0.90 | +0.40 | 12800 | 66 % (7.9) | 3 % (4.0) | 29 % (4.7) | 3 % (3.2) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 6.67 / 28.6 / 54.5 | 1.69 | +0.39 | 23 | 65 % (8.3) | 3 % (4.8) | 30 % (5.1) | 2 % (3.2) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 8.22 / 29.2 / 54.5 | 2.39 | +1.55 | 23 | 65 % (10.3) | 2 % (4.8) | 29 % (6.0) | 4 % (6.9) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 8.23 / 29.2 / 54.5 | 0.02 | +0.01 | 23 | 65 % (10.3) | 2 % (4.8) | 29 % (6.0) | 4 % (6.9) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 8.63 / 30.6 / 56.4 | 0.16 | +0.41 | 23 | 65 % (10.8) | 2 % (4.8) | 28 % (6.2) | 4 % (7.9) |

### sboccio-spring

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4719 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 8.11 / 26.7 / 49.8 | — | — | 23 | 63 % (10.2) | 2 % (4.5) | 30 % (5.8) | 5 % (9.4) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 8.11 / 26.7 / 49.8 | 0.01 | -0.00 | 23 | 63 % (10.2) | 2 % (4.5) | 30 % (5.8) | 5 % (9.4) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 8.10 / 27.6 / 49.8 | 0.29 | -0.01 | 20 | 63 % (10.2) | 2 % (4.6) | 30 % (5.8) | 5 % (9.2) |

### fiori-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 19080 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 0.00 / 0.0 / 0.0 | 0.00 | +0.00 | 19080 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `02-box-da-640` | filtro box invece di Lanczos | 0.79 / 2.3 / 14.5 | 0.79 | +0.79 | 16484 | 72 % (1.1) | 3 % (0.8) | 25 % (0.5) | 1 % (0.2) |
| `03-modello-160` | modello a 160 px senza supersampling, box a 40 (`shrink`) | 3.01 / 7.1 / 16.8 | 2.84 | +2.22 | 15578 | 60 % (3.4) | 3 % (3.5) | 36 % (2.7) | 0 % (0.5) |
| `04-alfa-soglia` | alfa a 1 bit: si disegna se copre almeno metà | 3.84 / 11.5 / 37.3 | 1.24 | +0.84 | 12265 | 69 % (5.0) | 2 % (3.5) | 28 % (2.6) | 0 % (0.5) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 4.57 / 13.3 / 37.3 | 1.90 | +0.73 | 24 | 68 % (5.8) | 3 % (4.8) | 29 % (3.2) | 0 % (0.5) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 6.93 / 21.4 / 45.7 | 3.43 | +2.36 | 24 | 72 % (9.4) | 2 % (4.8) | 26 % (4.3) | 1 % (1.9) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 6.93 / 21.4 / 45.7 | 0.00 | +0.00 | 24 | 72 % (9.4) | 2 % (4.8) | 26 % (4.3) | 1 % (1.9) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 7.11 / 23.4 / 60.7 | 0.13 | +0.18 | 24 | 71 % (9.6) | 2 % (4.8) | 26 % (4.4) | 1 % (2.5) |

### sboccio-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4490 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 6.72 / 21.4 / 45.5 | — | — | 24 | 69 % (9.4) | 2 % (4.8) | 28 % (4.2) | 1 % (2.0) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 6.72 / 21.4 / 45.5 | 0.00 | +0.00 | 24 | 69 % (9.4) | 2 % (4.8) | 28 % (4.2) | 1 % (2.0) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 6.85 / 21.4 / 45.5 | 0.23 | +0.13 | 21 | 69 % (9.6) | 2 % (4.9) | 28 % (4.3) | 1 % (2.0) |

### fiori-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 18084 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 2.64 / 17.5 / 41.1 | 2.64 | +2.64 | 17639 | 80 % (4.3) | 1 % (1.1) | 13 % (0.9) | 5 % (2.1) |
| `02-box-da-640` | filtro box invece di Lanczos | 3.04 / 17.3 / 41.2 | 0.62 | +0.40 | 14639 | 77 % (4.7) | 2 % (1.8) | 16 % (1.2) | 5 % (2.1) |
| `03-modello-160` | modello a 160 px senza supersampling, box a 40 (`shrink`) | 4.50 / 17.6 / 41.2 | 2.52 | +1.46 | 13450 | 66 % (6.0) | 3 % (4.2) | 28 % (3.1) | 3 % (1.9) |
| `04-alfa-soglia` | alfa a 1 bit: si disegna se copre almeno metà | 5.21 / 21.1 / 41.2 | 1.32 | +0.71 | 9110 | 71 % (7.4) | 2 % (4.1) | 24 % (3.1) | 2 % (1.8) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 5.59 / 20.8 / 41.2 | 1.39 | +0.39 | 23 | 70 % (7.8) | 3 % (5.1) | 26 % (3.5) | 2 % (1.8) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 8.09 / 26.7 / 43.0 | 4.23 | +2.50 | 23 | 70 % (11.4) | 2 % (5.1) | 24 % (4.8) | 4 % (5.2) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 8.10 / 26.7 / 43.0 | 0.02 | +0.01 | 22 | 70 % (11.4) | 2 % (5.1) | 24 % (4.8) | 4 % (5.2) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 8.76 / 29.4 / 58.7 | 0.21 | +0.67 | 23 | 70 % (12.4) | 2 % (5.1) | 23 % (5.0) | 5 % (5.9) |

### sboccio-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4302 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 8.09 / 25.9 / 42.9 | — | — | 23 | 69 % (11.5) | 2 % (5.7) | 24 % (4.6) | 5 % (6.4) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 8.10 / 25.9 / 42.9 | 0.00 | +0.00 | 23 | 69 % (11.5) | 2 % (5.7) | 24 % (4.6) | 5 % (6.4) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 8.35 / 26.1 / 42.9 | 0.46 | +0.25 | 20 | 69 % (11.8) | 2 % (6.0) | 24 % (4.8) | 5 % (6.3) |

### fiori-winter

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo a 640 px con le pennellate, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 19627 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-rig-amiga` | rig semplificati per l'Amiga (5 fiori), Lanczos a 40 | 1.39 / 11.7 / 53.9 | 1.39 | +1.39 | 19576 | 82 % (2.2) | 2 % (0.7) | 13 % (0.5) | 4 % (0.9) |
| `02-box-da-640` | filtro box invece di Lanczos | 1.93 / 11.7 / 51.6 | 0.68 | +0.55 | 16975 | 76 % (2.8) | 3 % (1.5) | 18 % (0.9) | 3 % (1.0) |
| `03-modello-160` | modello a 160 px senza supersampling, box a 40 (`shrink`) | 3.75 / 12.2 / 49.5 | 2.68 | +1.82 | 15881 | 63 % (4.5) | 4 % (4.3) | 32 % (3.1) | 1 % (0.9) |
| `04-alfa-soglia` | alfa a 1 bit: si disegna se copre almeno metà | 4.19 / 15.0 / 49.5 | 0.76 | +0.44 | 13058 | 67 % (5.3) | 3 % (4.3) | 28 % (3.1) | 1 % (0.9) |
| `05-colori-fissi` | colore più vicino in Oklab tra i 24 fissi della stagione | 4.81 / 16.0 / 47.0 | 1.97 | +0.62 | 24 | 66 % (6.1) | 4 % (5.1) | 29 % (3.6) | 1 % (1.1) |
| `06-contorno` | contorno di 2 pixel a destra e sotto (il file `.hhs`) | 6.96 / 22.1 / 50.5 | 2.95 | +2.15 | 24 | 69 % (9.2) | 2 % (5.2) | 26 % (4.7) | 3 % (3.1) |
| `07-banco-sprite` | la coppia che cade: 13 colori del banco degli sprite, col compagno peggiore | 6.95 / 22.0 / 50.5 | 0.07 | -0.00 | 22 | 69 % (9.1) | 2 % (5.2) | 26 % (4.7) | 3 % (3.1) |
| `08-schermo` | sul dipinto dello schermo, con i colori del copper | 7.19 / 23.8 / 60.5 | 0.09 | +0.23 | 24 | 69 % (9.4) | 2 % (5.2) | 25 % (4.8) | 3 % (3.9) |

### sboccio-winter

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig del catalogo, aperto | 0.00 / 0.0 / 0.0 | — | — | 4620 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-contorno` | il fiore aperto del file `.hhs` | 6.81 / 22.0 / 47.0 | — | — | 24 | 67 % (9.1) | 2 % (5.1) | 28 % (4.6) | 3 % (3.4) |
| `02-sboccio-un-tipo` | i fiori aperti di un tipo negli 8 colori dello sboccio | 6.81 / 22.0 / 47.0 | 0.01 | +0.00 | 23 | 67 % (9.1) | 2 % (5.1) | 28 % (4.6) | 3 % (3.4) |
| `03-sboccio-due-tipi` | due tipi negli 8 colori, col compagno peggiore | 6.95 / 22.0 / 47.0 | 0.44 | +0.13 | 19 | 68 % (9.4) | 2 % (5.1) | 27 % (4.6) | 3 % (3.4) |

### brina

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig FROST a 640 px, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 812 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-box-da-640` | filtro box invece di Lanczos | 0.55 / 1.5 / 4.5 | 0.55 | +0.55 | 751 | 54 % (0.7) | 7 % (0.7) | 38 % (0.4) | 1 % (0.2) |
| `02-modello-160` | modello a 160 px, box a 40 | 3.03 / 6.0 / 8.4 | 2.97 | +2.48 | 741 | 40 % (2.9) | 7 % (3.9) | 52 % (3.2) | 0 % (0.3) |
| `03-alfa-soglia` | alfa a 1 bit | 3.21 / 6.3 / 20.3 | 0.39 | +0.18 | 662 | 44 % (3.3) | 7 % (3.9) | 49 % (3.2) | 0 % (0.3) |
| `04-ritocco` | ritocco: luminosità smussata, 3 toni di ghiaccio, cristalli bianchi | 6.17 / 17.8 / 41.1 | 5.61 | +2.97 | 3 | 50 % (7.1) | 5 % (5.5) | 45 % (5.7) | 0 % (0.3) |
| `05-contorno` | contorno nell'ombra (il file `.hhs`) | 7.16 / 17.9 / 41.1 | 1.27 | +0.99 | 3 | 53 % (8.9) | 4 % (5.5) | 42 % (6.2) | 0 % (1.1) |
| `06-schermo` | sul dipinto dello schermo | 7.55 / 19.1 / 41.1 | 0.08 | +0.39 | 3 | 54 % (9.5) | 4 % (5.5) | 41 % (6.4) | 1 % (2.0) |

### brina-semplice

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | rig FROST_SIMPLE a 640 px, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 389 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-box-da-640` | filtro box invece di Lanczos | 0.79 / 3.8 / 15.2 | 0.79 | +0.79 | 212 | 87 % (1.4) | 0 % (0.0) | 12 % (0.3) | 1 % (0.0) |
| `02-modello-160` | modello a 160 px, box a 40 | 2.69 / 7.7 / 18.8 | 2.28 | +1.90 | 254 | 64 % (3.6) | 0 % (0.0) | 27 % (2.1) | 9 % (1.4) |
| `03-alfa-soglia` | alfa a 1 bit | 3.00 / 9.1 / 28.6 | 0.66 | +0.31 | 136 | 68 % (4.2) | 0 % (0.0) | 24 % (2.1) | 8 % (1.4) |
| `04-ritocco` | ritocco: luminosità smussata, 3 toni di ghiaccio, cristalli bianchi | 3.56 / 13.0 / 28.6 | 3.54 | +0.56 | 3 | 69 % (5.1) | 0 % (0.0) | 18 % (1.8) | 13 % (2.7) |
| `05-contorno` | contorno nell'ombra (il file `.hhs`) | 4.53 / 14.4 / 34.2 | 1.27 | +0.97 | 3 | 73 % (6.8) | 0 % (0.0) | 15 % (2.0) | 12 % (3.1) |
| `06-schermo` | sul dipinto dello schermo | 4.99 / 17.8 / 36.0 | 0.08 | +0.46 | 3 | 74 % (7.6) | 0 % (0.0) | 15 % (2.1) | 12 % (3.3) |

### sagome

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | sagoma del desktop a 640 px, Lanczos a 40 | 0.00 / 0.0 / 0.0 | — | — | 12813 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-quadrato` | quadrato di 2 pixel nel tono chiaro del fiore, sullo sprite | 15.35 / 38.8 / 48.5 | 15.35 | +15.35 | 21 | 59 % (11.4) | 0 % (26.2) | 7 % (29.4) | 33 % (31.0) |

### cifre

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | tratti campionati a 448 px, ridotti a 28 (copertura piena) | 0.00 / 0.0 / 0.0 | — | — | 238 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-tre-toni` | copertura in 3 livelli sui colori fissi 0–2 (il file `.hhs`) | 9.18 / 31.9 / 40.9 | 9.18 | +9.18 | 3 | 100 % (10.1) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |

### montatura-garden-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | montatura nei suoi 24 colori, a 24 bit | 0.00 / 0.0 / 0.0 | — | — | 16 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-amiga` | inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga | 0.94 / 2.6 / 8.6 | 0.94 | +0.94 | 74 | 37 % (1.3) | 17 % (1.3) | 38 % (0.9) | 8 % (0.4) |

### dipinto-garden-autumn

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 1.41 / 4.8 / 40.9 | 1.41 | — | 206858 | 24 % (5.3) | 3 % (5.6) | 73 % (1.1) | 0 % (0.2) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 166155 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 6.80 / 23.7 / 36.0 | — | — | 184671 | 6 % (2.3) | 1 % (2.9) | 76 % (7.0) | 17 % (18.1) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 1.78 / 3.8 / 32.3 | 1.78 | +1.78 | 268 | 22 % (2.3) | 3 % (2.2) | 71 % (1.7) | 4 % (1.0) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 1.71 / 3.5 / 32.3 | 1.71 | +1.71 | 268 | 22 % (2.2) | 3 % (2.1) | 71 % (1.6) | 3 % (0.9) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 2.91 / 7.6 / 34.3 | 2.91 | +2.91 | 268 | 23 % (4.0) | 3 % (3.4) | 70 % (2.8) | 3 % (1.5) |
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
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 1.39 / 4.8 / 48.7 | 1.39 | — | 160857 | 27 % (5.6) | 3 % (5.8) | 70 % (1.1) | 0 % (0.3) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 144324 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 8.93 / 27.1 / 38.3 | — | — | 149835 | 4 % (2.3) | 1 % (3.7) | 79 % (9.4) | 16 % (22.8) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 1.56 / 3.3 / 37.5 | 1.56 | +1.56 | 270 | 21 % (2.1) | 3 % (1.9) | 73 % (1.5) | 3 % (0.9) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 1.51 / 3.1 / 37.5 | 1.51 | +1.51 | 270 | 21 % (2.0) | 3 % (1.9) | 73 % (1.5) | 3 % (0.8) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 2.75 / 7.5 / 37.5 | 2.75 | +2.75 | 271 | 21 % (3.7) | 3 % (3.4) | 73 % (2.6) | 3 % (1.4) |
| `05-bayer` (variante) | variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini | 1.66 / 3.4 / 37.5 | 1.66 | +1.66 | 270 | 21 % (2.1) | 3 % (2.1) | 73 % (1.6) | 3 % (0.9) |
| `06-32-globali` (variante) | variante: 32 colori per tutto lo schermo, senza copper, FS a metà | 1.94 / 3.6 / 24.8 | 1.94 | +1.94 | 32 | 18 % (2.2) | 3 % (2.2) | 75 % (1.9) | 5 % (1.4) |

### montatura-garden-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `00-ideale` | montatura nei suoi 24 colori, a 24 bit | 0.00 / 0.0 / 0.0 | — | — | 16 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-amiga` | inchiostro e carta sui fissi 0–2, il resto sul colore più vicino della riga | 0.75 / 3.6 / 9.7 | 0.75 | +0.75 | 82 | 54 % (1.5) | 22 % (1.3) | 19 % (0.4) | 6 % (0.2) |

### dipinto-garden-summer

| stadio | che cosa | ΔE dall'ideale (media / p95 / max) | ΔE dal precedente | Δ ideale | colori | bordo | dettaglio | sfumatura | piatto |
|---|---|--:|--:|--:|--:|--:|--:|--:|--:|
| `taglio-e-riduzione` | taglio 4:3 a 2040×1530 e riduzione a 640×512: il ridotto, ingrandito di nuovo, contro il taglio | 1.59 / 5.0 / 45.6 | 1.59 | — | 197671 | 23 % (5.1) | 3 % (5.5) | 74 % (1.3) | 0 % (0.3) |
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 153572 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 6.90 / 22.7 / 38.5 | — | — | 179410 | 8 % (3.0) | 2 % (4.8) | 85 % (7.6) | 5 % (22.0) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 1.74 / 3.4 / 33.6 | 1.74 | +1.74 | 261 | 21 % (2.1) | 3 % (1.9) | 74 % (1.7) | 1 % (1.2) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 1.68 / 3.2 / 33.6 | 1.68 | +1.68 | 257 | 21 % (2.0) | 3 % (1.8) | 74 % (1.6) | 1 % (1.2) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 3.07 / 7.7 / 33.6 | 3.07 | +3.07 | 264 | 22 % (3.8) | 3 % (3.3) | 73 % (2.9) | 1 % (1.7) |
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
| `00-ideale` | ridotto con velo, ombre e montatura, a colori pieni | 0.00 / 0.0 / 0.0 | — | — | 52307 | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) | 0 % (0.0) |
| `01-ridotto` | 640×512 a colori pieni, senza velo (Lanczos in luce lineare) | 9.18 / 26.9 / 37.8 | — | — | 51629 | 4 % (2.6) | 1 % (4.0) | 41 % (6.8) | 54 % (17.4) |
| `02-amiga` | 32 colori per fascia dal copper, Floyd-Steinberg a metà forza (il file `.hhp`) | 0.95 / 2.4 / 34.6 | 0.95 | +0.95 | 259 | 23 % (1.6) | 2 % (1.5) | 59 % (1.0) | 16 % (0.5) |
| `03-senza-retinatura` (variante) | variante: gli stessi colori, il più vicino senza retinatura | 0.91 / 2.2 / 34.6 | 0.91 | +0.91 | 256 | 24 % (1.5) | 2 % (1.4) | 59 % (1.0) | 16 % (0.5) |
| `04-fs-piena` (variante) | variante: Floyd-Steinberg a forza piena | 1.56 / 4.4 / 35.7 | 1.56 | +1.56 | 262 | 23 % (2.5) | 2 % (2.3) | 56 % (1.6) | 19 % (1.1) |
| `05-bayer` (variante) | variante: retinatura ordinata di Bayer 4×4 tra i due colori più vicini | 1.03 / 2.6 / 34.6 | 1.03 | +1.03 | 258 | 23 % (1.7) | 2 % (1.6) | 59 % (1.1) | 16 % (0.6) |
| `06-32-globali` (variante) | variante: 32 colori per tutto lo schermo, senza copper, FS a metà | 1.18 / 2.5 / 32.2 | 1.18 | +1.18 | 32 | 19 % (1.6) | 2 % (1.6) | 58 % (1.2) | 22 % (0.9) |

## I fiori per fotogramma

La differenza media dal riferimento ideale, per riga della tavola.

| stagione | stadio | aperto | aperto 2/3 | aperto 1/3 | bocciolo | girato 30° | girato 60° |
|---|---|--:|--:|--:|--:|--:|--:|
| spring | alfa a soglia | 6.68 | 6.94 | 7.50 | 8.28 | 6.66 | 6.60 |
| spring | 24 colori fissi | 7.15 | 7.34 | 7.87 | 8.63 | 7.13 | 7.04 |
| spring | contorno | 8.11 | 8.47 | 9.02 | 9.80 | 8.10 | 7.99 |
| summer | alfa a soglia | 4.04 | 4.17 | 4.45 | 4.71 | 4.05 | 4.07 |
| summer | 24 colori fissi | 4.85 | 4.96 | 5.23 | 5.46 | 4.87 | 4.84 |
| summer | contorno | 6.72 | 7.07 | 7.34 | 8.09 | 6.75 | 6.63 |
| autumn | alfa a soglia | 5.79 | 5.81 | 5.87 | 5.97 | 5.83 | 5.86 |
| autumn | 24 colori fissi | 6.28 | 6.25 | 6.28 | 6.30 | 6.28 | 6.26 |
| autumn | contorno | 8.09 | 8.26 | 8.71 | 9.27 | 8.11 | 8.16 |
| winter | alfa a soglia | 4.45 | 4.66 | 4.79 | 5.04 | 4.45 | 4.46 |
| winter | 24 colori fissi | 5.18 | 5.35 | 5.35 | 5.55 | 5.16 | 5.16 |
| winter | contorno | 6.81 | 7.18 | 7.40 | 8.02 | 6.83 | 6.84 |

## Il banco degli sprite, per fiore

La coppia che cade ha 13 colori: quelli dei due fiori, tutti i fotogrammi, e i meno usati si fondono nel più vicino. Per ogni fiore, con ognuno dei 6 compagni possibili (anche se stesso): quanti colori usa la coppia, la differenza media dal fiore del campo e quella con il compagno peggiore.

| stagione | posto | fiore | colori della coppia | ΔE medio | ΔE peggiore (compagno) |
|---|--:|---|--:|--:|--:|
| spring | 0 | rengyō | 3–13 | 0.00 | 0.00 (fuji) |
| spring | 1 | nemofila | 10–17 | 0.00 | 0.02 (botan) |
| spring | 2 | botan | 7–17 | 0.01 | 0.07 (nemofila) |
| spring | 3 | asebi | 10–14 | 0.00 | 0.00 (fuji) |
| spring | 4 | sakura | 8–15 | 0.00 | 0.00 (asebi) |
| spring | 5 | fuji | 6–14 | 0.00 | 0.01 (asebi) |
| summer | 0 | himawari | 5–13 | 0.00 | 0.00 (hanashōbu) |
| summer | 1 | ajisai | 7–14 | 0.00 | 0.00 (hanashōbu) |
| summer | 2 | sarusuberi | 6–14 | 0.00 | 0.00 (hanashōbu) |
| summer | 3 | kuchinashi | 4–14 | 0.00 | 0.00 (hanashōbu) |
| summer | 4 | hasu | 6–13 | 0.00 | 0.00 (hanashōbu) |
| summer | 5 | hanashōbu | 10–14 | 0.00 | 0.02 (ajisai) |
| autumn | 0 | kiku | 3–12 | 0.00 | 0.00 (hagi) |
| autumn | 1 | rindō | 8–17 | 0.01 | 0.05 (shūmeigiku) |
| autumn | 2 | higanbana | 4–13 | 0.00 | 0.00 (hagi) |
| autumn | 3 | shūmeigiku | 8–16 | 0.00 | 0.02 (hagi) |
| autumn | 4 | kosumosu | 9–17 | 0.02 | 0.08 (rindō) |
| autumn | 5 | hagi | 10–16 | 0.00 | 0.01 (kosumosu) |
| winter | 0 | fukujusō | 6–16 | 0.00 | 0.00 (habotan) |
| winter | 1 | ryū no tama | 9–16 | 0.07 | 0.30 (habotan) |
| winter | 2 | kantsubaki | 6–16 | 0.02 | 0.06 (habotan) |
| winter | 3 | suisen | 8–18 | 0.03 | 0.09 (habotan) |
| winter | 4 | ume | 7–15 | 0.00 | 0.00 (habotan) |
| winter | 5 | habotan | 11–18 | 0.02 | 0.05 (suisen) |

## Lo sboccio, per fiore

I fiori aperti del gruppo negli 8 colori riservati: da soli, e con il secondo tipo peggiore.

| stagione | posto | fiore | ΔE un tipo | ΔE due tipi (compagno) |
|---|--:|---|--:|--:|
| spring | 0 | rengyō | 0.00 | 0.00 (fuji) |
| spring | 1 | nemofila | 0.00 | 0.48 (sakura) |
| spring | 2 | botan | 0.00 | 0.26 (nemofila) |
| spring | 3 | asebi | 0.09 | 1.08 (sakura) |
| spring | 4 | sakura | 0.00 | 0.04 (asebi) |
| spring | 5 | fuji | 0.00 | 0.13 (botan) |
| summer | 0 | himawari | 0.00 | 0.07 (hanashōbu) |
| summer | 1 | ajisai | 0.00 | 0.38 (himawari) |
| summer | 2 | sarusuberi | 0.00 | 0.54 (ajisai) |
| summer | 3 | kuchinashi | 0.00 | 0.00 (hanashōbu) |
| summer | 4 | hasu | 0.00 | 0.21 (ajisai) |
| summer | 5 | hanashōbu | 0.00 | 0.41 (kuchinashi) |
| autumn | 0 | kiku | 0.00 | 0.00 (hagi) |
| autumn | 1 | rindō | 0.00 | 0.73 (shūmeigiku) |
| autumn | 2 | higanbana | 0.00 | 0.04 (shūmeigiku) |
| autumn | 3 | shūmeigiku | 0.00 | 0.67 (rindō) |
| autumn | 4 | kosumosu | 0.00 | 0.97 (rindō) |
| autumn | 5 | hagi | 0.02 | 0.68 (shūmeigiku) |
| winter | 0 | fukujusō | 0.00 | 0.26 (ume) |
| winter | 1 | ryū no tama | 0.04 | 1.03 (habotan) |
| winter | 2 | kantsubaki | 0.00 | 0.11 (ryū no tama) |
| winter | 3 | suisen | 0.00 | 0.55 (habotan) |
| winter | 4 | ume | 0.00 | 0.39 (habotan) |
| winter | 5 | habotan | 0.05 | 0.74 (kantsubaki) |

## Il taglio e la riduzione dei dipinti

Il dipinto ridotto a 640×512, ingrandito di nuovo con Lanczos, contro il taglio a piena risoluzione: la differenza è il dettaglio che lo schermo non può tenere.

| dipinto | originale | taglio 4:3 | colori dell'originale | colori del ridotto | ΔE media / p95 / max |
|---|---|---|--:|--:|--:|
| garden-autumn | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 253312 | 206858 | 1.41 / 4.8 / 40.9 |
| garden-spring | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 169268 | 160857 | 1.39 / 4.8 / 48.7 |
| garden-summer | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 168437 | 197671 | 1.59 / 5.0 / 45.6 |
| garden-winter | 2720×1530 | 2040×1530 da x = 340, y = 0: resta il 75 % | 73677 | 55242 | 0.96 / 3.7 / 46.0 |

## I passi dei fiori, fiore per fiore

La differenza media di ogni passo dallo stadio di prima, sui sei fotogrammi del fiore; l'ultima colonna è il totale, dal riferimento ideale al file `.hhs`.

| stagione | posto | fiore | rig amiga | modello 160 | alfa a soglia | 24 colori fissi | contorno | ideale → `.hhs` |
|---|--:|---|--:|--:|--:|--:|--:|--:|
| spring | 0 | rengyō | 0.00 | 2.83 | 1.51 | 2.42 | 3.80 | 6.10 |
| spring | 1 | nemofila | 0.00 | 3.57 | 0.59 | 2.47 | 2.38 | 5.95 |
| spring | 2 | botan | 0.00 | 3.64 | 0.49 | 2.26 | 2.21 | 5.71 |
| spring | 3 | asebi | 16.43 | 2.62 | 2.13 | 2.69 | 1.80 | 17.97 |
| spring | 4 | sakura | 0.00 | 3.15 | 1.10 | 1.92 | 2.68 | 5.33 |
| spring | 5 | fuji | 9.59 | 3.46 | 1.45 | 2.72 | 4.17 | 11.52 |
| summer | 0 | himawari | 0.00 | 3.36 | 1.79 | 3.71 | 1.07 | 6.65 |
| summer | 1 | ajisai | 0.00 | 3.75 | 1.52 | 2.20 | 3.64 | 6.67 |
| summer | 2 | sarusuberi | 0.00 | 3.29 | 1.42 | 2.85 | 4.44 | 7.30 |
| summer | 3 | kuchinashi | 0.00 | 1.98 | 1.78 | 0.47 | 6.92 | 7.45 |
| summer | 4 | hasu | 0.00 | 3.22 | 1.05 | 2.37 | 3.30 | 6.14 |
| summer | 5 | hanashōbu | 0.00 | 4.00 | 1.17 | 3.54 | 3.81 | 7.72 |
| autumn | 0 | kiku | 0.00 | 3.06 | 1.78 | 1.49 | 5.37 | 7.23 |
| autumn | 1 | rindō | 0.00 | 3.59 | 1.35 | 3.01 | 3.85 | 7.09 |
| autumn | 2 | higanbana | 5.65 | 3.03 | 1.86 | 1.79 | 4.70 | 8.19 |
| autumn | 3 | shūmeigiku | 0.00 | 2.13 | 1.70 | 0.95 | 6.03 | 7.16 |
| autumn | 4 | kosumosu | 0.00 | 3.33 | 1.50 | 2.22 | 4.21 | 6.86 |
| autumn | 5 | hagi | 13.40 | 3.73 | 1.98 | 3.60 | 5.42 | 14.71 |
| winter | 0 | fukujusō | 0.00 | 2.54 | 1.16 | 2.34 | 4.65 | 6.64 |
| winter | 1 | ryū no tama | 9.60 | 3.59 | 1.58 | 4.66 | 4.25 | 12.56 |
| winter | 2 | kantsubaki | 0.00 | 3.51 | 0.56 | 2.39 | 2.87 | 6.07 |
| winter | 3 | suisen | 0.00 | 1.88 | 1.63 | 0.97 | 4.23 | 5.56 |
| winter | 4 | ume | 0.00 | 3.48 | 0.81 | 2.76 | 3.09 | 6.17 |
| winter | 5 | habotan | 0.00 | 3.63 | 0.29 | 3.06 | 1.72 | 6.01 |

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
| garden-summer | fs piena | 3.07 / 7.7 | 1.25 / 3.1 |
| garden-summer | bayer 4x4 | 1.86 / 3.6 | 1.12 / 2.3 |
| garden-summer | 32 globali | 1.97 / 3.5 | 1.06 / 2.1 |
| garden-winter | amiga | 0.95 / 2.4 | 0.48 / 1.3 |
| garden-winter | senza retinatura | 0.91 / 2.2 | 0.57 / 1.4 |
| garden-winter | fs piena | 1.56 / 4.4 | 0.51 / 1.4 |
| garden-winter | bayer 4x4 | 1.03 / 2.6 | 0.54 / 1.4 |
| garden-winter | 32 globali | 1.18 / 2.5 | 0.57 / 1.3 |
