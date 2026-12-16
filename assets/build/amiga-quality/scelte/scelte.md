# Le scelte della catena dell'Amiga, misurate

Misure di `amiga_choice`: ΔE (Oklab × 100) visto da vicino / da lontano (sfocatura di 0,5 e 1,5 pixel dello schermo), contro il modello in massima qualità, sopra il campo velato del dipinto della stagione.

- spring: il filtro migliore per lo stadio finale è area+contrasto 0.50
- summer: il filtro migliore per lo stadio finale è lanczos3
- autumn: il filtro migliore per lo stadio finale è area+contrasto 0.25
- winter: il filtro migliore per lo stadio finale è area+contrasto 0.50

## Fiori: i filtri di riduzione

Media delle quattro stagioni. Riduzione: la cella con l'alfa vera; finale: la maschera della catena, le mezzetinte e i 24 colori fissi scelti per quel filtro, senza contorno.

| filtro | riduzione | finale |
|---|---|---|
| area | 0.40 / 0.10 | 1.03 / 0.66 |
| lanczos3 | 0.37 / 0.14 | 1.00 / 0.66 |
| mitchell | 0.49 / 0.13 | 1.08 / 0.70 |
| area+contrasto 0.25 | 0.32 / 0.09 | 0.99 / 0.64 |
| area+contrasto 0.50 | 0.32 / 0.14 | 0.99 / 0.65 |
| area+contrasto 0.75 | 0.38 / 0.21 | 1.01 / 0.69 |
| area+contrasto 1.00 | 0.47 / 0.28 | 1.04 / 0.72 |

## Fiori: la maschera a un bit

Con il filtro della catena, senza i 24 colori.

| stagione | regola | vicino / lontano |
|---|---|---|
| spring | soglia a 0.50, colore senza l'alfa | 0.40 / 0.18 |
| spring | soglia a 0.50, mezzetinte verso lo sfondo | 0.35 / 0.15 |
| spring | soglia a 0.45, mezzetinte verso lo sfondo | 0.34 / 0.13 |
| spring | soglia a 0.40, mezzetinte verso lo sfondo | 0.34 / 0.13 |
| spring | soglia a 0.35, mezzetinte verso lo sfondo | 0.33 / 0.13 |
| spring | soglia a 0.30, mezzetinte verso lo sfondo | 0.34 / 0.13 |
| spring | soglia a 0.25, mezzetinte verso lo sfondo | 0.34 / 0.14 |
| summer | soglia a 0.50, colore senza l'alfa | 0.50 / 0.24 |
| summer | soglia a 0.50, mezzetinte verso lo sfondo | 0.42 / 0.18 |
| summer | soglia a 0.45, mezzetinte verso lo sfondo | 0.40 / 0.16 |
| summer | soglia a 0.40, mezzetinte verso lo sfondo | 0.40 / 0.15 |
| summer | soglia a 0.35, mezzetinte verso lo sfondo | 0.40 / 0.15 |
| summer | soglia a 0.30, mezzetinte verso lo sfondo | 0.40 / 0.15 |
| summer | soglia a 0.25, mezzetinte verso lo sfondo | 0.41 / 0.16 |
| autumn | soglia a 0.50, colore senza l'alfa | 0.47 / 0.23 |
| autumn | soglia a 0.50, mezzetinte verso lo sfondo | 0.39 / 0.19 |
| autumn | soglia a 0.45, mezzetinte verso lo sfondo | 0.37 / 0.16 |
| autumn | soglia a 0.40, mezzetinte verso lo sfondo | 0.36 / 0.15 |
| autumn | soglia a 0.35, mezzetinte verso lo sfondo | 0.36 / 0.14 |
| autumn | soglia a 0.30, mezzetinte verso lo sfondo | 0.36 / 0.14 |
| autumn | soglia a 0.25, mezzetinte verso lo sfondo | 0.36 / 0.15 |
| winter | soglia a 0.50, colore senza l'alfa | 0.35 / 0.14 |
| winter | soglia a 0.50, mezzetinte verso lo sfondo | 0.31 / 0.13 |
| winter | soglia a 0.45, mezzetinte verso lo sfondo | 0.30 / 0.11 |
| winter | soglia a 0.40, mezzetinte verso lo sfondo | 0.30 / 0.10 |
| winter | soglia a 0.35, mezzetinte verso lo sfondo | 0.29 / 0.10 |
| winter | soglia a 0.30, mezzetinte verso lo sfondo | 0.29 / 0.09 |
| winter | soglia a 0.25, mezzetinte verso lo sfondo | 0.29 / 0.09 |

## Fiori: prima e dopo, stadio per stadio

Il contorno è voluto: aggiunge un'ombra che il modello non ha, e lo stadio con il contorno si allontana dal modello di proposito.

| stagione | stadio | vicino / lontano |
|---|---|---|
| spring | prima: modello da 160, box a 40 | 1.44 / 1.30 |
| spring | prima: soglia a 0,5 | 1.51 / 1.33 |
| spring | prima: 24 colori fissi | 1.67 / 1.43 |
| spring | prima: `.hhs` con il contorno | 2.52 / 2.17 |
| spring | ora: modello da 1280, filtro della catena | 0.30 / 0.09 |
| spring | ora: maschera da 0,35, mezzetinte verso lo sfondo | 0.33 / 0.13 |
| spring | ora: 24 colori fissi | 0.97 / 0.65 |
| spring | ora: `.hhs` con il contorno | 1.84 / 1.35 |
| summer | prima: modello da 160, box a 40 | 1.57 / 1.40 |
| summer | prima: soglia a 0,5 | 1.69 / 1.45 |
| summer | prima: 24 colori fissi | 1.89 / 1.59 |
| summer | prima: `.hhs` con il contorno | 3.10 / 2.73 |
| summer | ora: modello da 1280, filtro della catena | 0.37 / 0.11 |
| summer | ora: maschera da 0,35, mezzetinte verso lo sfondo | 0.40 / 0.15 |
| summer | ora: 24 colori fissi | 1.11 / 0.71 |
| summer | ora: `.hhs` con il contorno | 2.23 / 1.67 |
| autumn | prima: modello da 160, box a 40 | 1.41 / 1.28 |
| autumn | prima: soglia a 0,5 | 1.53 / 1.33 |
| autumn | prima: 24 colori fissi | 1.67 / 1.44 |
| autumn | prima: `.hhs` con il contorno | 3.16 / 2.85 |
| autumn | ora: modello da 1280, filtro della catena | 0.33 / 0.11 |
| autumn | ora: maschera da 0,35, mezzetinte verso lo sfondo | 0.36 / 0.14 |
| autumn | ora: 24 colori fissi | 0.93 / 0.60 |
| autumn | ora: `.hhs` con il contorno | 2.28 / 1.75 |
| winter | prima: modello da 160, box a 40 | 1.34 / 1.19 |
| winter | prima: soglia a 0,5 | 1.38 / 1.21 |
| winter | prima: 24 colori fissi | 1.55 / 1.31 |
| winter | prima: `.hhs` con il contorno | 2.50 / 2.15 |
| winter | ora: modello da 1280, filtro della catena | 0.27 / 0.07 |
| winter | ora: maschera da 0,35, mezzetinte verso lo sfondo | 0.29 / 0.10 |
| winter | ora: 24 colori fissi | 0.96 / 0.62 |
| winter | ora: `.hhs` con il contorno | 1.87 / 1.36 |

## Brina

Una cella, sopra il campo della primavera.

| stadio | contro `FROST` | contro `FROST_SIMPLE` |
|---|---|---|
| prima: modello da 160, box a 40 | 1.84 / 1.77 | |
| prima: ritocco | 2.80 / 2.30 | |
| ora, area: riduzione / ritocco | 0.42 / 0.11 / 2.38 / 1.65 | |
| ora, area: brina semplice, riduzione / toni del ghiaccio | 9.29 / 8.35 | 0.43 / 0.14 / 1.20 / 0.89 |
| ora, lanczos3: riduzione / ritocco | 0.36 / 0.11 / 2.38 / 1.63 | |
| ora, lanczos3: brina semplice, riduzione / toni del ghiaccio | 9.35 / 8.35 | 0.39 / 0.15 / 1.23 / 0.94 |
| ora, mitchell: riduzione / ritocco | 0.51 / 0.13 / 2.36 / 1.67 | |
| ora, mitchell: brina semplice, riduzione / toni del ghiaccio | 9.36 / 8.40 | 0.53 / 0.17 / 1.25 / 0.93 |
| ora, area+contrasto 0.25: riduzione / ritocco | 0.32 / 0.09 / 2.46 / 1.75 | |
| ora, area+contrasto 0.25: brina semplice, riduzione / toni del ghiaccio | 9.29 / 8.30 | 0.34 / 0.11 / 1.20 / 0.88 |
| ora, area+contrasto 0.50: riduzione / ritocco | 0.32 / 0.12 / 2.63 / 1.99 | |
| ora, area+contrasto 0.50: brina semplice, riduzione / toni del ghiaccio | 9.30 / 8.30 | 0.36 / 0.15 / 1.22 / 0.91 |
| ora, area+contrasto 0.75: riduzione / ritocco | 0.38 / 0.17 / 2.75 / 2.15 | |
| ora, area+contrasto 0.75: brina semplice, riduzione / toni del ghiaccio | 9.29 / 8.26 | 0.45 / 0.22 / 1.24 / 0.93 |
| ora, area+contrasto 1.00: riduzione / ritocco | 0.48 / 0.23 / 3.09 / 2.59 | |
| ora, area+contrasto 1.00: brina semplice, riduzione / toni del ghiaccio | 9.29 / 8.26 | 0.55 / 0.28 / 1.24 / 0.94 |

## Cifre

La tavola delle dieci cifre sulla carta dell'ema, contro la copertura vera a 8 × 8 campioni, sfocata di 0,5 e 1,5 pixel.

| toni | vicino / lontano |
|---|---|
| prima: soglie fisse a 3/4, 9/20 e 1/5 | 3.22 / 1.51 |
| ora: il tono più vicino all'inchiostro sulla carta | 2.22 / 1.31 |

## Dipinti: i filtri di riduzione

Il taglio della sorgente in luce lineare contro lo schermo ridotto, ingrandito al pixel alla misura della sorgente; tutti e due sfocati di 1 e 3 pixel dello schermo. Prima del velo e dei colori.

| dipinto | filtro | vicino / lontano |
|---|---|---|
| garden-autumn | area | 0.41 / 0.18 |
| garden-autumn | lanczos3 | 0.39 / 0.18 |
| garden-autumn | mitchell | 0.42 / 0.18 |
| garden-autumn | area+contrasto 0.25 | 0.39 / 0.18 |
| garden-autumn | area+contrasto 0.50 | 0.40 / 0.18 |
| garden-spring | area | 0.35 / 0.15 |
| garden-spring | lanczos3 | 0.33 / 0.15 |
| garden-spring | mitchell | 0.36 / 0.15 |
| garden-spring | area+contrasto 0.25 | 0.33 / 0.15 |
| garden-spring | area+contrasto 0.50 | 0.34 / 0.15 |
| garden-summer | area | 0.43 / 0.18 |
| garden-summer | lanczos3 | 0.40 / 0.18 |
| garden-summer | mitchell | 0.44 / 0.18 |
| garden-summer | area+contrasto 0.25 | 0.40 / 0.18 |
| garden-summer | area+contrasto 0.50 | 0.41 / 0.18 |
| garden-winter | area | 0.29 / 0.13 |
| garden-winter | lanczos3 | 0.27 / 0.13 |
| garden-winter | mitchell | 0.29 / 0.13 |
| garden-winter | area+contrasto 0.25 | 0.27 / 0.13 |
| garden-winter | area+contrasto 0.50 | 0.28 / 0.13 |

## Dipinti: il file `.hhp`, prima e dopo

Lo schermo decodificato contro il dipinto ridotto e velato (prima dei colori), fuori dalla montatura, sfocati di 0,5 e 1,5 pixel.

| dipinto | prima | ora |
|---|---|---|
| garden-autumn | 1.33 / 0.98 | 1.33 / 0.98 |
| garden-spring | 1.20 / 0.91 | 1.20 / 0.91 |
| garden-summer | 1.35 / 1.06 | 1.35 / 1.06 |
| garden-winter | 0.72 / 0.55 | 0.72 / 0.55 |
