# Piano: dove l'Amiga perde qualità

Richiesta dell'utente, 16 dicembre 2026: generare e conservare gli asset raster dell'Amiga partendo dal vettoriale in massima qualità, per vedere dove perdiamo qualità. Questo documento ricostruisce la catena di ogni famiglia di asset, misura ogni passo e propone che cosa si potrebbe migliorare. **Nessuna proposta è applicata al gioco: decide l'utente.**

Le immagini, le misure e il comando per rifarle sono in [`assets/build/amiga-quality`](../../assets/build/amiga-quality/README.md). Le tabelle complete sono in [`measures.md`](../../assets/build/amiga-quality/measures.md).

**Stato, 16 dicembre 2026.** L'utente ha chiesto di ripartire dal formato in massima qualità. La proposta 1 è applicata e superata: i modelli della catena sono ora di 1280 pixel, tondi, in luce lineare a 16 bit, e si riducono direttamente a 40 con il filtro che misura meglio per famiglia (`assets/build/amiga/README.md`). Applicate anche la maschera con le mezzetinte verso lo sfondo (4.3), il contorno nel colore scuro del posto e le cifre con il tono più vicino alla copertura (4.4, che resta a tre toni). La brina semplice (4.7) è pronta come scelta ma non scelta. Le misure qui sotto sono quelle di prima; quelle di adesso sono in `measures.md`, e il confronto prima e dopo, stadio per stadio, si rifà con l'esempio `amiga_choice`.

**In sintesi, prima.**

- La catena dei fiori perde in tutto circa **6–8 ΔE** medi rispetto al riferimento ideale, una cella di 40 ridotta con Lanczos dal modello a 640. Circa un terzo di questa perdita è voluto: il contorno e i rig semplificati.
- La perdita più grande che non abbiamo scelto è il **modello a 160**: +1,5–1,8 ΔE. Il resto si divide tra i **24 colori fissi**, che spengono i verdi, l'**alfa a soglia**, che fa l'orlo a scalini, e il **filtro box** (+0,4).
- Per i fiori, i passi dopo il file `.hhs` quasi non costano: il banco della coppia, lo sboccio e lo schermo. Lo schermo a 24 bit non perde nulla.
- Le **cifre** perdono 9 ΔE, tutto sugli orli, perché hanno tre toni.
- I **dipinti** perdono poco: 1–1,8 ΔE da vicino, 0,5–1 da lontano. Floyd-Steinberg a metà forza è già la migliore delle retinature provate.
- **Copperline** conferma che lo schermo è quello simulato. Ha però mostrato un difetto che la catena degli asset non vede: i fiori che si muovono compaiono a righe alterne (sezione 4).

## 1. Come si misura

- **Il riferimento ideale.** Per i fiori, la brina e le sagome è il modello in massima qualità: lo shader a pennellate del desktop, incluso, disegnato a 1280, ridotto a 640 in luce lineare con l'alfa premoltiplicata, poi a 40 con Lanczos. Per le cifre sono i tratti a 448 pixel, ridotti di 16 volte. Per i dipinti è il 640×512 a colori pieni, con velo, ombre e montatura. Per la montatura sono i suoi colori a 24 bit.
- **ΔE** è la distanza in Oklab × 100: circa 2 si vede appena tra due campiture vicine. Ogni stadio si misura contro l'ideale e contro lo stadio da cui viene. I fiori si misurano sopra il colore medio del velo della stagione.
- **Le zone.** Ogni pixel del riferimento cade in una zona: bordo, dettaglio, sfumatura o piatto. Così si vede dove sta la perdita (definizioni nel README).
- **Le prove.** `amiga_quality` rifà la catena con le funzioni dell'esportatore e controlla che ritrovi i file del gioco. Ritrova byte per byte i quattro `.hhs` e `digits.hhs`. Dei quattro `.hhp` ritrova la retinatura con 0 pixel diversi. Il comando non scrive nulla in `assets/build/amiga`: gli SHA-256 sono gli stessi prima e dopo.

## 2. Le catene

| Famiglia | Dal vettoriale allo schermo |
|---|---|
| Fiori (aperto, 2/3, 1/3, bocciolo, girato 30° e 60°) | 1. rig: quelli del catalogo; asebi, fuji, higanbana, hagi e ryū no tama semplificati<br>2. shader a pennellate a 160 pixel, su nero e su bianco, da cui si ricava l'alfa (`assets/art/amiga/blossoms-*.png`)<br>3. `shrink`: box 4×4 in luce lineare fino a 40<br>4. alfa a soglia 0,5<br>5. il più vicino in Oklab tra i 24 colori fissi della stagione<br>6. contorno di 2 pixel → `.hhs`<br>7. a terra: playfield sul dipinto; in caduta: sprite, con la coppia ridotta a 13 colori da `choose_few` |
| Sboccio | i fiori aperti del gruppo, ridotti a 8 colori da `choose_few`, poi animazione della palette |
| Brina | rig FROST, poi gli stessi passi 2–4 dei fiori<br>`retouch`: 3 toni di ghiaccio e cristalli<br>contorno |
| Sagome | sul desktop la sagoma del fiore; sull'Amiga un quadrato di 2 pixel, senza angoli, nel tono chiaro del fiore |
| Cifre | tratti analitici, 8×8 campioni per pixel, tre livelli → inchiostri 0–2 |
| Kakejiku ed ema | pixel art di `mount.rs`<br>inchiostro e carta sui colori fissi 0–2<br>il resto sul colore più vicino della riga del dipinto, senza retinatura |
| Dipinti | JPEG 2720×1530<br>taglio 4:3 a 2040×1530<br>Lanczos3 in luce lineare a 640×512<br>velo e ombre<br>17 serie di 32 colori con il copper, Floyd-Steinberg a metà forza → `.hhp` |

Lo schermo è hires interlacciato con colori a 24 bit (BPLCON3): né i registri né il copper perdono nulla.

## 3. La classifica

Ogni passo della catena, dal più costoso per la differenza dallo stadio di prima. La colonna «Δ ideale» dice di quanto cresce la differenza dall'ideale. Le due misure possono essere lontane: un passo può nascondere la perdita di quello prima. Media / p95 / massimo.

| # | Passo | ΔE dal precedente | Δ ideale | Voluto |
|--:|---|--:|--:|---|
| 1 | Sagome: quadrato al posto della sagoma | 15,35 / 38,8 / 48,5 | +15,35 | sì |
| 2 | **Cifre: tre toni** | 9,18 / 31,9 / 40,9 | +9,18 | |
| 3 | Brina: ritocco a 3 toni | 5,61 / 16,8 / 37,2 | +2,97 | sì |
| 4 | Fiori: contorno | 3,25 / 33,9 / 45,4 | +2,14 | sì |
| 5 | **Brina: modello a 160** | 2,97 / 5,8 / 6,9 | +2,48 | |
| 6 | **Fiori: modello a 160** | 2,68 / 6,3 / 17,0 | +1,81 | |
| 7 | Fiori: rig semplificati | 1,93 / 26,1 / 53,9 | +1,93 | sì |
| 8 | **Fiori: 24 colori fissi** | 1,74 / 6,2 / 17,2 | +0,53 | |
| 9 | **Dipinti: 32 colori per fascia, FS a metà** | 1,51 / 3,8 / 37,5 | +1,51 | |
| 10 | Dipinti: taglio e riduzione a 640×512 | 1,34 / 5,0 / 48,7 | — | |
| 11 | Brina: contorno | 1,27 / 10,8 / 10,8 | +0,99 | sì |
| 12 | **Fiori: alfa a soglia** | 1,05 / 9,3 / 30,9 | +0,59 | |
| 13 | Montatura: colori della riga | 0,74 / 3,6 / 11,5 | +0,74 | |
| 14 | **Fiori: filtro box invece di Lanczos** | 0,69 / 2,3 / 28,9 | +0,54 | |
| 15 | Brina: filtro box | 0,55 / 1,5 / 4,5 | +0,55 | |
| 16 | Brina: alfa a soglia | 0,39 / 3,0 / 14,8 | +0,18 | |
| 17 | Sboccio con due tipi | 0,36 / 0,0 / 36,0 | +0,13 | |
| 18 | Fiori: sullo schermo, sul dipinto | 0,15 / 1,6 / 11,1 | +0,37 | |
| 19 | Brina: sullo schermo | 0,08 / 0,8 / 2,3 | +0,39 | |
| 20 | Fiori: banco della coppia, 13 colori | 0,03 / 0,0 / 25,1 | +0,00 | |
| 21 | Sboccio con un tipo | 0,01 / 0,0 / 16,6 | −0,00 | |

Per i fiori, dall'ideale al file `.hhs`, la differenza media è di 5,3–7,7 ΔE per i fiori del catalogo. Per i semplificati è più alta: asebi 18,0, hagi 14,7, ryū no tama 12,6, fuji 11,5, higanbana 8,2. La tabella «I passi dei fiori, fiore per fiore» di `measures.md` la divide per passo.

![Fiori di primavera, dal rig allo schermo](../../assets/build/amiga-quality/boards/blossoms-spring-open.png)

## 4. Le perdite più grandi

### 4.1 Il modello a 160 (+1,5–1,8 ΔE per i fiori, +2,5 per la brina)

Il modello di `assets/art/amiga` si disegna direttamente a 160 pixel e si riduce con un box. Contro il modello a 640 ridotto allo stesso modo, perde in tutte le zone, non solo sugli orli: nella zona della sfumatura la differenza media sale da 1–2 a 3–5. Le mappe di calore hanno una linea scura in diagonale, e la differenza cambia segno attraversandola. Vuol dire che a 160 lo shader dà al fiore una luce diversa, non solo meno dettaglio. È probabilmente il riflesso o la scala della pennellata, che dipendono dalla misura in pixel; per saperlo con certezza va guardato lo shader. Questo passo pesa più dei colori fissi e dell'alfa messi insieme, ed è il più facile da togliere.

Le immagini: `boards/blossoms-*-open.png`, nelle colonne «box da 640» e «modello 160», e `boards/blossoms-*-frames.png`.

### 4.2 I 24 colori fissi (+0,4–0,5 ΔE in media, molto di più su alcuni fiori)

La media è bassa, ma il danno sta in pochi posti, e si vede:

- Le foglie verdi di asebi e lo stelo di fuji diventano giallo-bruni. La palette della stagione è tagliata per i petali e non ha un verde.
- I passi più cari, misurati dallo stadio di prima, sono ryū no tama (4,7), himawari (3,7), hagi (3,6) e hanashōbu (3,5).
- Le sfumature dei petali diventano macchie: i colori unici scendono da circa 13.000 a 23.

### 4.3 L'alfa a soglia (+0,4–0,7 ΔE, tutto sull'orlo)

Il 65–70 % della perdita sta nella zona del bordo: l'orlo diventa a scalini. Allo schermo il passo costa poco, perché il contorno di 2 pixel copre l'orlo subito dopo. Conta di più per i fiori senza contorno chiaro e per la brina.

### 4.4 Le cifre a tre toni (9,2 ΔE, 100 % sul bordo)

Il riferimento ha l'orlo sfumato; l'Amiga ha solo 3 inchiostri, 0–2. La forma delle cifre resta, perde la morbidezza dei tratti (`boards/digits.png`). Va letto con cautela: il ΔE punisce ogni scalino, anche quelli che un pixel artist metterebbe apposta.

### 4.5 I dipinti (1,0–1,8 ΔE da vicino, 0,5–1,0 da lontano)

- **Il taglio e la riduzione** costano 1,0–1,6. Se ne va il 25 % dell'immagine, e il dettaglio fine si perde a 640×512. È inevitabile alla risoluzione dello schermo.
- **La quantizzazione** costa il 73 % nelle sfumature, cioè cielo, foschia e velo. Nelle mappe di calore si vedono le righe dove il copper cambia serie. I rami sottili e i petali rosa sotto il velo perdono colore (`boards/painting-*-zones.png`).
- **Le varianti** mostrano che la scelta attuale è la migliore tra quelle provate, una volta misurate da lontano, dove la retinatura si fonde:

| Retinatura (spring) | Da vicino | Da lontano |
|---|--:|--:|
| **Gioco: FS a metà forza, 32 colori per fascia** | 1,56 | **0,86** |
| Nessuna retinatura | 1,51 | 0,97 |
| Bayer 4×4 | 1,66 | 0,97 |
| FS a forza piena | 2,75 | 1,06 |
| 32 colori globali, senza copper | 1,94 | 1,04 |

Le altre stagioni danno lo stesso ordine (`boards/painting-*-variants.png`). Il copper rende circa il 20 % in meno di differenza rispetto a una palette sola.

### 4.6 Quello che solo lo schermo vero mostra

Le catture di Copperline sono in `copperline/`. L'eseguibile è del ramo `feat/amiga-hires`, la dimostrazione dopo 40 e 53 secondi, e confermano due cose:

- **Il dipinto è quello simulato.** Fuori da campo ed ema coincide con lo stadio `02-amiga` nel 99,7 % dei pixel. Le differenze stanno nelle prime 4 righe e in 24 pixel in basso a destra, e non ne ho cercato la causa.
- **I fiori in movimento appaiono a righe alterne.** Lo sono la coppia che cade, i fiori che si sciolgono e le pareti dei quadrati di atterraggio: una riga sì e una no lascia vedere il dipinto (`copperline/demo-53s-pair-8x.png`). I fiori fermi nel campo sono interi. Sembra che il gioco disegni gli oggetti mobili in un solo semiquadro: sullo schermo interlacciato vero sfarfallerebbero a 25 Hz e perderebbero metà della risoluzione verticale. Questo passo non è nella catena degli asset, e ci sta lavorando l'altro ramo. Lo segnalo perché, quando c'è, costa più di ogni altro passo dei fiori. Va verificato su quel ramo.

### 4.7 Una brina più semplice

La brina del gioco perde più dei fiori: il ritocco a 3 toni costa 5,6 ΔE dallo stadio di prima, e le pennellate e i cristalli piccoli non reggono a 40 pixel. Per provare un'alternativa c'è `FROST_SIMPLE`, nell'esempio `amiga` del renderer, accanto ai rig semplificati. Il gioco non la usa. È un bocciolo chiuso tra due petali grandi: quello a sinistra è nella luce, bianco di brina; quello a destra è in ombra, con la palla di ghiaccio e un cristallo grande. Ha quattro toni piatti, i tre del ghiaccio dell'Amiga e il bianco, e nessuna parte sotto i 4 pixel, a parte le punte del cristallo.

`amiga_quality` la fa passare per la stessa catena (famiglia `frost-simple`, `boards/frost-simple.png`).

| Passo | Brina del gioco | Brina semplice |
|---|--:|--:|
| Modello a 160 (dal precedente) | 2,97 | 2,28 |
| Ritocco a 3 toni (dal precedente) | 5,61 | 3,54 |
| Ritocco: Δ ideale | +2,97 | +0,56 |
| File `.hhs` contro il proprio ideale | 7,16 | 4,53 |

Le due colonne hanno ciascuna il proprio riferimento ideale, quindi i numeri misurano quanto ogni rig sopravvive alla catena, non quale sia più bello.

Due osservazioni:

- Il ritocco del gioco sceglie i tre toni per luminosità smussata, e porta nel tono chiaro anche il bocciolo, che è nel tono medio. Il bocciolo e il petalo in luce diventano una macchia sola. Con un rig già a toni piatti converrebbe dare a ogni pixel il tono di ghiaccio più vicino.
- Anche con forme piatte e senza pennellate, il modello a 160 costa 1,9 ΔE verso l'ideale. La perdita del modello a 160 non viene quindi solo dalle pennellate (sezione 4.1).

## 5. Le proposte

Il guadagno stimato è in ΔE medi verso l'ideale, sul totale dei fiori di circa 6–8. Le stime vengono dalle misure qui sopra. Nessuna è stata provata nel gioco.

| # | Proposta | Costo | Guadagno stimato |
|--:|---|---|---|
| 1 | **Modelli a 160 dai modelli a 640.** L'esempio `amiga` disegnerebbe a 1280 e ridurrebbe in luce lineare, come fa già `amiga_masters`. Oppure si corregge nello shader la dipendenza dalla misura in pixel. | Basso: mezza giornata. L'esportazione passa da pochi secondi a circa 30, e tutti i `.hhs` cambiano. | **−1,5–1,8** per i fiori, −2,5 per la brina. È la più conveniente. |
| 2 | **Lanczos invece del box** in `shrink`, in luce lineare, con l'alfa premoltiplicata. | Molto basso: poche righe e un test. | −0,4–0,5, con petali più nitidi. |
| 3 | **Una palette per stagione che guardi i fiori interi.** Un verde riservato, o un peso per l'area di ogni fiore, così foglie e steli non spariscono. | Basso–medio: cambia `season_flowers`, gli stessi 18 posti. | Piccolo in media (−0,2), grande dove serve: asebi e fuji riprendono le foglie; −2–3 sui passi di ryū no tama, himawari e hagi. |
| 4 | **Più colori per i fiori.** Oggi i fiori hanno 18 posti, lo sboccio 8 e i dipinti 32. Si potrebbero dare ai fiori 2–4 posti dei dipinti, passando a 28–30 per fascia. Lo sboccio non si tocca: serve all'animazione. | Medio: cambiano la mappa dei colori, il copper e il gioco. | −0,3–0,5 sui fiori. Costa ai dipinti una stima grezza di +0,1–0,2, da misurare. |
| 5 | **Mezzi toni sull'orlo, verso il velo.** I pixel con alfa tra 0,25 e 0,75 prendono il colore fisso più vicino alla miscela tra fiore e colore medio del velo, invece di sparire o restare pieni. | Basso nell'esportatore. Il risultato però dipende dal dipinto sotto, che sotto il campo è velato e abbastanza uniforme. | −0,3–0,5 sull'orlo, dove il contorno non copre. Si vede soprattutto sulla brina e sulle sagome. |
| 6 | **Retinatura ordinata o a diffusione nei dipinti.** | Nessuno da fare: le varianti misurate sono tutte peggiori della scelta attuale. | Nessuno. Si tiene FS a metà forza. |
| 7 | **Ritocco a mano delle celle 40×40**, almeno dei fiori semplificati (asebi ha perso la seconda fila di campanelle) e dei boccioli. | Alto: 30 fiori × 6 fotogrammi × 4 stagioni, da rifare a ogni cambio di rig. | Il più grande in qualità percepita, non misurabile col ΔE. Conviene solo per pochi fiori, dopo le proposte 1–3. |
| 8 | **Contorno.** Per i fiori bianchi, kuchinashi, shūmeigiku e suisen, il contorno costa 4–7 ΔE. Si potrebbe usare un tono di contorno più chiaro, o 1 pixel invece di 2. | Basso. | −1–2 su quei fiori, al prezzo di un po' di leggibilità sul dipinto. È una scelta di design. |
| 9 | **Cifre a 4–5 toni**, prendendo i colori della carta e dell'inchiostro dalla riga dell'ema. Oppure cifre disegnate a mano a 28 pixel. | Medio. | Da −9 a circa −4 sul bordo delle cifre. La pixel art non migliora il ΔE ma può leggersi meglio. |
| 10 | **I fiori in movimento su tutti e due i semiquadri** (sezione 4.6). | Da valutare sul ramo `feat/amiga-hires`: costa tempo di blitter. | Per i fiori che si muovono, ridà la metà delle righe. È il guadagno più visibile, se il difetto è confermato. |
| 11 | **La brina semplice** al posto di `FROST` sull'Amiga, con il ritocco al tono di ghiaccio più vicino (sezione 4.7). | Basso: il rig è pronto; la regola del ritocco al tono più vicino va scritta. | Da 7,2 a circa 4,5 sulla brina; la forma si legge meglio a 40 pixel. La sceglie l'utente guardando le tavole. |

L'ordine consigliato per l'utente: **10** (prima verificare), **1**, **2**, **3**. Poi, se serve ancora, **11**, **5** e **8**. Le proposte 6 e 7 si possono lasciare.

## 6. Che cosa non copre

- La misura vede le differenze di colore, non la forma percepita. Il contorno e i quadrati sono voluti, e il loro ΔE dice quanto costano, non se sono sbagliati.
- I rig semplificati si misurano contro il catalogo: misurano quanto il fiore dell'Amiga è diverso da quello del desktop, non quanto è brutto.
- Lo stadio dello schermo dei fiori è simulato dal codice, con i fiori sul dipinto quantizzato. Copperline conferma il dipinto, ma le catture non sono confrontate pixel per pixel con i fiori: sono in movimento e a righe alterne.
