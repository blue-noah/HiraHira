# HiraHira — Brief per i dipinti dell'arena Mediterraneo

Questo brief serve a generare con Nano Banana i quattro sfondi dell'arena Mediterraneo: inverno, primavera, estate, autunno. È il fratello di `assets/art/nano-banana-brief.md`, che ha dato i dipinti del giardino giapponese (immagini 07–10).

- **Cosa resta uguale.** Tecnica ad acquerello, luce morbida, inquadratura, composizione funzionale, proporzioni e risoluzione: sono le regole del brief giapponese, riprese e rese più precise con le misure vere del gioco (sezione 1).
- **Cosa cambia.** Solo il luogo, la flora, l'architettura e la luce.
- **Lingua.** Le spiegazioni sono in italiano. I prompt della sezione 7 sono in inglese e si incollano così come sono.
- **Fonti.** Ogni affermazione botanica e climatica ha un numero tra parentesi quadre, per esempio [3], che rimanda alla sezione "Fonti" in fondo. La ricerca è del 15 dicembre 2026.

## 1. Dove sta il gioco sopra il dipinto

Il dipinto copre tutta la finestra. Il campo, il rotolo e la tavoletta gli stanno sopra. Le misure vengono da `crates/hirahira_render/src/layout.rs` e da uno snapshot a 1280 × 720 (ADR 0016 e 0017).

| Zona | Larghezza | Altezza | Cosa ci va nel dipinto |
| --- | --- | --- | --- |
| Campo, con la seta del rotolo | dal 27% al 57% | tutta | solo cose calme: cielo, foschia, mare lontano, sentiero, muretti bassi |
| Tavoletta (ema) | dal 57% al 72% | dallo 0% al 40% | solo cielo e foschia, niente rami né tronchi scuri |
| Sotto la tavoletta | dal 57% al 72% | dal 40% al 100% | dettagli medi e tenui: sentiero, scalini, un muretto |
| Fascia sinistra | dallo 0% al 25% | tutta | i dettagli interessanti |
| Fascia destra | dal 75% al 100% | tutta | i dettagli interessanti |

Il campo e la tavoletta formano un gruppo centrato, quindi il campo sta un po' a sinistra del centro. La "zona calma" va dal 27% al 72% della larghezza: è più larga del terzo centrale del brief giapponese.

Il dipinto si ritaglia per riempire la finestra:

- in una finestra più stretta del 16:9 si perdono i lati;
- su un telefono in verticale si vede solo la striscia centrale, circa dal 37% al 63%.

Quella striscia deve quindi reggersi da sola come un luogo: sentiero, muretti, mare, cielo.

Il dipinto arriva nel gioco a 1280 × 720, in QOI su macOS e in WebP nel browser (ADR 0007 e 0017). I dettagli più piccoli di qualche pixel a quella misura si perdono: anche per questo i dettagli fini non servono.

## 2. Il luogo: due ambientazioni

### A. Un uliveto-giardino a terrazze sul mare (consigliata)

Una costa collinare a fasce, con:

- terrazze sostenute da muretti a secco;
- ulivi vecchi, un mandorlo, qualche arancio;
- una pergola di vite;
- un orcio di terracotta;
- una vasca di pietra per l'acqua;
- in fondo, il mare lontano.

Esiste così, quasi uguale, in Liguria, nella Costiera amalfitana, in Sicilia, in Grecia, in Croazia, a Maiorca.

### B. Il cortile di una casa rurale con l'agrumeto

Un giardino chiuso da muri, con:

- un pozzo al centro e gli agrumi;
- una pergola;
- le vasche;
- gli archi della casa su un lato.

È intimo e ha stagioni chiare, ma ha tre difetti:

- muri e archi portano architettura proprio nella zona del campo;
- i muri chiari a calce danno un contrasto forte;
- il cortile murato richiama luoghi precisi e riconoscibili: il patio andaluso, i giardini islamici, la masseria da cartolina.

Gli agrumi, poi, sono sempreverdi: senza il mandorlo e la vite le stagioni si leggono poco.

### Perché la A

- **Ha la stessa grammatica del giardino giapponese.**

  | Giardino giapponese | Uliveto a terrazze |
  | --- | --- |
  | alberi che incorniciano dai due angoli alti | ulivo e pergola |
  | lanterna di pietra | orcio |
  | steccato di bambù | muretto a secco |
  | stagno | vasca dell'acqua |
  | sentiero che va verso la foschia | sentiero che scende verso il mare |

- **Ogni stagione ha un segno vero nello stesso posto.**
  - Il mandorlo fiorisce a fine inverno sui rami spogli [1][2].
  - La vite è spoglia d'inverno, mette le foglie a marzo e le colora in autunno [10].
  - Gli aranci sono carichi d'inverno [3].
  - Il melograno matura in autunno [9].
  - Gli ulivi restano argentati tutto l'anno [8].
  - Ulivi, viti e alberi da frutto convivono davvero sulle stesse fasce [8][13][14].
- **È mediterraneo senza essere di un paese solo.** L'arte dei muri a secco è patrimonio immateriale UNESCO di tredici paesi, tra cui Italia, Francia, Spagna, Grecia, Croazia, Slovenia e Cipro [13].
- **Il centro è vuoto per natura.** Il sentiero, le fasce che scendono, il mare e il cielo sono già una zona calma.

Il clima di riferimento è quello delle coste basse del Mediterraneo centrale. Si usano le medie di Palermo, 1991–2020 [5]:

- piogge da settembre ad aprile, con il massimo a novembre;
- estate quasi senza pioggia: 5 mm a luglio;
- neve rarissima.

## 3. La mappa del luogo, uguale nelle quattro stagioni

Questi elementi stanno sempre allo stesso posto. Cambiano solo foglie, fiori, frutti, erba, luce e cielo.

| Dove | Elemento | Ruolo |
| --- | --- | --- |
| fascia sinistra, dal bordo | un grande ulivo vecchio, tronco contorto grigio-argento, chioma che riempie l'angolo in alto a sinistra | cornice, come il ciliegio di sinistra |
| sinistra, a metà profondità (15–25%) | un mandorlo giovane sulla terrazza di sotto | il segno dell'inverno |
| sinistra, in basso | un muretto a secco basso che esce dall'angolo in diagonale; sopra, un orcio di terracotta grezza, senza decorazioni | come lo steccato e la lanterna |
| fascia destra, dal bordo | l'angolo di una pergola: due pilastri di pietra grezza, travi di legno consumate, la vite che entra dall'angolo in alto a destra | cornice, come il ramo di destra |
| destra, ai piedi della pergola | un cespuglio di melograno | il segno dell'autunno |
| destra, a metà profondità | qualche arancio sulla terrazza di sotto, chiome tonde verde scuro | il segno dell'inverno |
| destra, in basso | una vasca quadrata di pietra con l'acqua ferma che riflette il cielo, due o tre scalini di pietra | come lo stagno |
| centro | un sentiero di terra battuta con i bordi d'erba, che parte dal basso al centro e scende tra due muretti bassi | il vuoto calmo |
| centro, lontano | fasce di piccoli ulivi che scendono nella foschia, una striscia sottile di mare calmo, un promontorio basso, tutto molto pallido | la profondità |
| in alto, al centro | cielo aperto | il posto del rotolo e della tavoletta |

## 4. I colori dei fiori del gioco

I posti hanno colori fissi: giallo, blu, cremisi, bianco, rosa, viola (piano `docs/plans/seasonal-blossoms.md`, sezione 2). Dietro il campo e la tavoletta non ci devono essere macchie grandi di questi colori saturi.

| Colore del gioco | Nel dipinto | Come tenerlo |
| --- | --- | --- |
| giallo | ginestra, erba secca, luce calda | ginestra solo lontana e sui lati, velata; erba secca color paglia chiara, non oro acceso |
| blu | mare, cielo | mare in una striscia sottile, grigio-azzurro pallido; cielo chiaro, quasi bianco verso l'orizzonte |
| cremisi | papaveri, melograni | pochi punti piccoli, solo negli angoli bassi o sul bordo destro |
| bianco | fiori del mandorlo | solo a sinistra, soffici, con il velo della foschia |
| rosa | fiori del mandorlo, ciclamini | come sopra; i ciclamini sono piccoli e all'ombra, in basso a sinistra |
| viola | lavanda | cespugli grigio-lilla smorti, solo in basso a sinistra |

Gli aranci sono arancioni, e l'arancio non è un colore del gioco: sono il frutto più sicuro da mostrare. I limoni, gialli, restano fuori.

## 5. Le stagioni

### Inverno: fine inverno, gennaio–febbraio

- **Fiori.**
  - Il mandorlo è in fiore sui rami ancora senza foglie: fiori bianchi o appena rosati [1][2].
  - Ai piedi del muretto ci sono le foglie marmorizzate del ciclamino, che restano fino a primavera [6].
- **Frutti.** Gli aranci sono carichi di frutti maturi; in Sicilia l'arancia rossa matura da dicembre ad aprile [3].
- **Vegetazione.**
  - Gli ulivi sono sempreverdi, con il rovescio delle foglie argentato [8].
  - La vite della pergola è spoglia [10].
  - Il melograno è spoglio: perde le foglie tra la fine dell'autunno e l'inizio dell'inverno [9].
  - L'erba è verde pieno, perché è la stagione delle piogge [5].
- **Luce e cielo.** Mattina tersa e fresca dopo la pioggia, sole basso da sinistra, ombre lunghe e morbide. Cielo azzurro lavato, qualche nuvola alta che si apre.
- **Meteo.** Ha appena piovuto: terra scura e umida, una pozzanghera sul sentiero. Niente neve: sulla costa è rarissima [5][4].
- **Mare.** Calmo, grigio-acciaio pallido.

### Primavera: aprile–maggio

- **Fiori.**
  - Papaveri rossi, da aprile a metà luglio, nei campi e ai bordi delle strade [11]: pochi, piccoli, negli angoli in basso.
  - Ginestra in fiore, gialla, tipica della macchia, a maggio–giugno [12]: sul pendio a destra e in lontananza, velata.
- **Vegetazione.**
  - La vite mette le foglie nuove, verde chiaro; in Italia il germogliamento comincia da marzo [10].
  - Il mandorlo ha le foglie [1].
  - Gli ulivi sono argentati [8].
  - L'erba è alta e verde [5].
  - Sugli aranci restano gli ultimi frutti [3].
- **Luce e cielo.** Luce morbida del mattino, una leggera foschia, cielo azzurro pallido con nuvole bianche morbide.
- **Meteo.** Mite; le piogge calano (44 mm ad aprile, 26 a maggio) [5].
- **Mare.** Azzurro-grigio tenue.

### Estate: luglio–agosto

- **Fiori.** Lavanda in fiore, d'estate [15][16]: qualche cespuglio tondo, grigio-lilla, accanto all'orcio.
- **Vegetazione.**
  - L'erba è secca, color paglia. È una scelta del dipinto, dedotta dal clima: a luglio quasi non piove [5] e la vegetazione mediterranea deve superare lunghe estati secche [4].
  - Il sentiero è polveroso e chiaro.
  - La pergola è folta, con l'ombra fresca sotto e grappoli d'uva ancora verdi: la vendemmia va da luglio a ottobre [10][17].
  - Gli ulivi hanno finito di fiorire a giugno [8].
- **Luce e cielo.** Tardo pomeriggio caldo, foschia di calore che ammorbidisce le distanze. Cielo pallido, quasi bianco all'orizzonte, senza nuvole.
- **Meteo.** Secco e fermo, nessuna pioggia [5].
- **Suono, non pittura.** Le cicale cantano da metà giugno a fine agosto [18]. Sono già nell'ambiente sonoro dell'estate (ADR 0014); nel dipinto non ci sono animali.
- **Mare.** Una striscia argentata nella foschia.

### Autunno: ottobre–novembre

- **Le prime piogge.** Dopo l'estate secca la pioggia torna a settembre e cresce in ottobre e novembre [5]. Il dipinto mostra un acquazzone appena passato:
  - nuvole grigie e oro che si aprono;
  - pietre bagnate più scure;
  - una pozzanghera sul sentiero;
  - un accenno di verde nuovo nell'erba color paglia.
- **Frutti.**
  - I melograni sono maturi, a ottobre–novembre [9]; qualcuno è spaccato. Sono pochi e smorzati, sul bordo destro.
  - Le olive cambiano colore e si raccolgono da ottobre a dicembre [8]: le reti arrotolate ai piedi dell'ulivo.
  - La vendemmia è finita o agli ultimi grappoli [17]: un cesto di vimini vuoto accanto al pilastro.
- **Vegetazione.** Le foglie della vite si fanno gialle e rosso-arancio, e qualcuna cade [10].
- **Fiori.** Ciclamini selvatici rosa pallido all'ombra del muretto di sinistra: il *Cyclamen hederifolium* fiorisce da fine estate all'autunno, prima delle foglie [6][7].
- **Luce e cielo.** Luce calda e bassa del pomeriggio che passa tra le nuvole.
- **Mare.** Grigio-azzurro, con chiazze di luce.

## 6. Come generare le quattro immagini

**Modello e formato.**

- Il modello Nano Banana più recente che hai, in modalità ragionata se c'è.
- Formato 16:9, la risoluzione più alta disponibile: almeno 2K, 4K se c'è. I dipinti giapponesi sono 2720 × 1530.
- Le guide di Google consigliano:
  - di chiedere il formato nel prompt o con il selettore [19][20];
  - di scrivere la scena come un racconto e non come una lista di parole [20];
  - di descrivere ciò che si vuole invece di ciò che non si vuole, lasciando i "no" per le esclusioni nette, come "no text, no logos" [20].

  Per questo ogni prompt descrive la scena in positivo e chiude con una riga breve "Keep out".

**Le immagini di riferimento.** I modelli Nano Banana accettano più immagini di riferimento [19]. La guida di Google chiede di dare a ognuna un ruolo e di dire cosa non copiare [20].

- **Immagine 1, lo stile.** Un dipinto del giardino giapponese: `assets/art/backgrounds/garden-spring.jpeg`. Si copia solo la tecnica, non il contenuto.
- **Immagine 2, il luogo.** Dalla seconda generazione in poi, il dipinto della primavera già scelto.

Il brief giapponese non usava immagini di riferimento: ogni sfondo era una generazione a sé, dopo la tavola dei fiori. Per questo lanterna e stagno cambiano posto da una stagione all'altra. Qui si vuole lo stesso luogo, quindi si usa la primavera come immagine madre.

**L'ordine.**

1. **Primavera.** Allega l'immagine 1 e incolla il prompt della primavera. Genera 4–6 tentativi e scegli con la lista della sezione 8. In primavera si vede tutto: alberi in foglia, pergola leggera, muretti, mare.
2. **Estate, autunno, inverno.** In una conversazione nuova per ciascuna, allega l'immagine 1 e la primavera scelta come immagine 2. Poi incolla il prompt della stagione: chiede di tenere identici inquadratura, muretti, tronchi, pergola, orcio e vasca.
3. **Correzioni.** Si fanno con modifiche brevi sul tentativo migliore, una per volta, con la frase che dice cosa resta uguale. È il metodo consigliato da Google [20]. Per esempio: "Make the poppies in the bottom-left corner smaller and fewer. Keep everything else unchanged."

**I file.** Salva i dipinti scelti come `assets/art/backgrounds/mediterranean-<stagione>.jpeg`, con la stagione in inglese (`winter`, `spring`, `summer`, `autumn`), come quelli del giardino. Collegarli al gioco è un passo a parte della roadmap delle arene (piano `seasonal-blossoms.md`, sezione 7).

## 7. I prompt

Ogni prompt è completo: si incolla da solo. Il primo paragrafo, la tecnica, è uguale in tutti e quattro.

### Primavera — da generare per prima

Allegati: immagine 1, lo stile.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no cherry trees.

Paint a 16:9 landscape background for a calm puzzle game: a terraced olive garden on a
Mediterranean hillside above the sea, in spring. Soft watercolour and gouache illustration with
delicate thin brownish outlines, gentle gradients and a light paper grain, in the spirit of a
high-quality casual game. Dreamy, slightly soft focus, low contrast, muted natural colours,
misty atmospheric perspective. Eye-level view, as if standing at the top of the garden. Soft
light from the upper left.

Composition, which matters most: the band from about a quarter to three quarters of the width
is calm, simple and light, because a game board and a small wooden tablet will cover it. In that
band there are only open sky, soft haze, a thin pale band of distant sea and a low headland,
terraces of small olive trees stepping down into the haze, and a quiet beaten-earth path with
grassy edges that starts at the bottom centre and descends gently between two low dry-stone
walls. The upper part of that band, especially just right of centre, is open pale sky only.
All the interesting details stay in the outer left quarter and the outer right quarter.

Left quarter: a large old olive tree rooted at the far left edge, with a twisted silver-grey
trunk, its silvery-green canopy filling the top-left corner. Below it, on top of a low
dry-stone wall that leaves the bottom-left corner diagonally, a plain unglazed terracotta
storage jar. Further back on a lower terrace, a young almond tree.
Right quarter: the corner of a rustic vine pergola at the far right edge, two rough stone pillars
with weathered wooden beams, the vine entering the top-right corner. A pomegranate shrub at the
foot of the pillar. A few round dark-green orange trees on a lower terrace. In the bottom-right
corner, a small square stone water basin with still water reflecting the sky, and three stone
steps.

Spring: the grass is tall and fresh green. The vine has light-green young leaves just
unfurling. The almond tree is in fresh green leaf. A few small red wild poppies only in the two
bottom corners. Yellow Spanish broom shrubs on the far right slope and far away on the hills,
soft and veiled by haze. A few last oranges on the orange trees. Soft morning light with a gentle
haze, pale blue sky with soft white clouds, the sea a soft pale grey-blue.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**Da evitare** (controlla a occhio, perché il modello può aggiungerli lo stesso):

- campi interi di papaveri;
- ginestra gialla accesa dietro il campo;
- mare blu saturo;
- case bianche a calce con le cupole azzurre;
- buganvillea;
- tovaglie a quadri, Vespe;
- fotorealismo, resa 3D, luce dura di mezzogiorno, controluce drammatico, bagliori, vignettatura.

### Estate

Allegati: immagine 1, lo stile; immagine 2, la primavera scelta.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no cherry trees.
Image 2 is the SAME PLACE in spring: keep its exact framing, camera, horizon line, path, dry-stone
walls, olive tree trunk, almond tree, pergola pillars and beams, terracotta jar, stone basin,
steps and orange trees exactly where they are. Change only the season, the light and the sky.

Paint the same 16:9 terraced olive garden above the Mediterranean sea in high summer. Soft
watercolour and gouache illustration with delicate thin brownish outlines, gentle gradients and
a light paper grain. Dreamy, slightly soft focus, low contrast, muted natural colours, misty
atmospheric perspective. Soft light from the upper left.

The band from about a quarter to three quarters of the width stays calm, simple and light: open
pale sky, heat haze, the thin silvery band of the distant sea, olive terraces fading into the
haze, and the quiet path between the low walls. The upper part of that band is open pale sky
only. Details stay in the outer left and right quarters.

Summer: the grass has dried to a pale straw colour, the path is pale and dusty. The pergola is
covered in dense green vine leaves, with deep cool shade beneath and a few bunches of small green
grapes. The olive trees are silvery and full, the almond and pomegranate in full green leaf.
Two or three rounded lavender bushes beside the terracotta jar, in soft greyish lilac. Warm late
afternoon light, a heat haze softening the distance, a cloudless sky that turns almost white
towards the horizon. Still, quiet and warm.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**Da evitare:**

- campi di lavanda viola saturi;
- erba e luce color oro acceso;
- sole o tramonto nel cielo dietro il campo;
- miraggi o tremolii forti;
- ombrelloni, sdraio, spiagge;
- fotorealismo, luce dura di mezzogiorno, bagliori.

### Autunno

Allegati: immagine 1, lo stile; immagine 2, la primavera scelta.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no maple trees.
Image 2 is the SAME PLACE in spring: keep its exact framing, camera, horizon line, path, dry-stone
walls, olive tree trunk, almond tree, pergola pillars and beams, terracotta jar, stone basin,
steps and orange trees exactly where they are. Change only the season, the light and the sky.

Paint the same 16:9 terraced olive garden above the Mediterranean sea in mid autumn, just after
the first rain shower of the season. Soft watercolour and gouache illustration with delicate thin
brownish outlines, gentle gradients and a light paper grain. Dreamy, slightly soft focus, low
contrast, muted natural colours, misty atmospheric perspective. Soft light from the upper left.

The band from about a quarter to three quarters of the width stays calm, simple and light: soft
clearing clouds, haze, the thin pale grey-blue band of the distant sea with a few patches of
light, olive terraces fading into the haze, and the quiet path between the low walls with one
small puddle reflecting the sky. The upper part of that band is soft pale cloud and sky only.
Details stay in the outer left and right quarters.

Autumn: the vine leaves on the pergola are turning yellow and soft orange-red, a few falling. Two
or three ripe pomegranates on the shrub at the right edge, one split open, in muted red. An
empty wicker basket at the foot of the pergola pillar. Olives darkening from green to purple on
the old olive tree, a rolled harvest net at its foot. A few small pale-pink wild cyclamens in the
shade at the foot of the left wall. Damp, darker stones; straw-coloured grass with a faint hint
of new green. Warm low afternoon light breaking through soft grey and golden clouds that are
clearing after the rain.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**Da evitare:**

- tramonto rosso e arancio acceso;
- tempesta o fulmini;
- mucchi di melograni o di uva;
- foglie rosse sparse dietro il campo;
- zucche, decorazioni di Halloween;
- fotorealismo, bagliori.

### Inverno

Allegati: immagine 1, lo stile; immagine 2, la primavera scelta.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no snow.
Image 2 is the SAME PLACE in spring: keep its exact framing, camera, horizon line, path, dry-stone
walls, olive tree trunk, almond tree, pergola pillars and beams, terracotta jar, stone basin,
steps and orange trees exactly where they are. Change only the season, the light and the sky.

Paint the same 16:9 terraced olive garden above the Mediterranean sea in late winter, on a clear
morning after rain. Soft watercolour and gouache illustration with delicate thin brownish
outlines, gentle gradients and a light paper grain. Dreamy, slightly soft focus, low contrast,
muted natural colours, misty atmospheric perspective. Soft light from the upper left.

The band from about a quarter to three quarters of the width stays calm, simple and light: a
washed pale blue sky with a few high clouds clearing, the thin pale steel-grey band of the calm
distant sea, olive terraces fading into a light haze, and the quiet path between the low walls,
damp and darker, with one small puddle reflecting the sky. The upper part of that band is open
pale sky only. Details stay in the outer left and right quarters.

Late winter: the almond tree is in full bloom on bare branches, soft white blossoms with a faint
pink blush, airy and delicate, with a few petals drifting on the left side only. The orange trees
on the right are heavy with ripe orange fruit among dark-green leaves. The vine on the pergola is
bare, with twisted brown canes and no leaves. The pomegranate is bare. The olive trees stay
silvery green. The grass is lush and fresh green, the dry-stone walls have soft green moss, and
marbled cyclamen leaves grow at the foot of the left wall. Clear, cool, low morning sunlight
from the left with long soft shadows.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**Da evitare:**

- neve o brina;
- addobbi natalizi o presepi;
- limoni gialli;
- mandorli in fiore che riempiono il centro;
- nuvole grigie pesanti;
- luce blu notturna;
- fotorealismo, bagliori.

## 8. Come scegliere tra i tentativi

Controlla ogni tentativo a 1280 × 720, cioè grande come nel gioco, e anche rimpicciolito.

- [ ] **Zona del campo.** Dal 27% al 57% della larghezza, a tutta altezza, non c'è niente di più contrastato di un muretto basso: niente tronchi, rami, fiori saturi o macchie scure.
- [ ] **Zona della tavoletta.** Dal 57% al 72% della larghezza, nel 40% in alto, c'è solo cielo o foschia.
- [ ] **Colori del gioco.** Nessuna macchia grande di giallo, blu, cremisi, bianco, rosa o viola saturi dietro il campo. Prova: socchiudi gli occhi; se una macchia colorata salta fuori nella zona calma, scarta.
- [ ] **Striscia del telefono.** Dal 37% al 63% si legge da sola come un luogo, e non come un buco vuoto.
- [ ] **Stesso luogo.** Sovrapponi il tentativo alla primavera al 50% di trasparenza: orizzonte, muretti, tronco dell'ulivo, pilastri, orcio e vasca coincidono.
- [ ] **Stessa mano.** Messo accanto a un dipinto del giardino giapponese, sembra della stessa serie: stessi contorni sottili, stessa morbidezza, stessa luce da sinistra.
- [ ] **Stagione giusta.** Si riconosce senza didascalia. Non ci sono segni di un'altra stagione, come neve, uva matura in primavera o mandorlo in fiore in estate.
- [ ] **Niente di vietato.** Nessuna persona, animale, barca, casa, simbolo religioso, bandiera, monumento riconoscibile, testo, firma o cornice.
- [ ] **Niente cartolina.** Se sembra la pubblicità di un villaggio turistico, scarta.

Per vedere il dipinto in partita:

1. Copialo, in locale e senza commit, al posto di `assets/art/backgrounds/garden-<stagione>.jpeg`.
2. Rigenera con `cargo run --release -p hirahira_assets -- assets/art assets/build`.
3. Salva qualche frame con `cargo run --release -p hirahira_render --example snapshot -- <cartella> 1280 720`.
4. Rimetti i file originali con `git checkout -- assets`.

## 9. Punti aperti

| Tema | Nota |
| --- | --- |
| Ciclamino | Gli esempi di partenza lo mettevano d'inverno. Il ciclamino selvatico più diffuso, *C. hederifolium*, fiorisce invece da fine estate all'autunno [6][7]; il *C. repandum* in primavera [22]. Nel dipinto è d'autunno; d'inverno restano solo le foglie. Va tenuto presente anche per il catalogo dei fiori dell'arena |
| Ginestra | Fiorisce a maggio–giugno [12], cioè a fine primavera. Le fonti americane dicono aprile–giugno, la RHS estate e inizio autunno [21] |
| Lavanda | La *L. angustifolia* fiorisce d'estate [15][16]; la *L. stoechas*, selvatica sulle coste, in primavera [16]. Il dipinto d'estate usa la prima, coltivata accanto all'orcio |
| Erba secca d'estate | È dedotta dal clima [4][5], non da una fonte botanica sul colore |
| Il clima di riferimento | Le medie sono di Palermo [5]; le date dell'arancia rossa sono siciliane [3]. Sulle coste più a nord, come la Liguria, le stagioni si spostano un po' più tardi |
| Revisione culturale | Il piano chiede una revisione da parte di qualcuno della regione prima dell'uscita (`seasonal-blossoms.md`, sezione 4) |

## Fonti

Ricerca del 15 dicembre 2026, nello stesso formato di `docs/flower-sources.md`: per ogni fonte, la frase che sostiene l'affermazione.

**[1] Mandorlo, *Prunus dulcis*: fioritura e foglie**

- https://it.wikipedia.org/wiki/Prunus_dulcis
  - fiori "bianchi o leggermente rosati";
  - nei climi miti fiorisce "anche tra gennaio e febbraio", le varietà precoci a "gennaio-marzo";
  - albero "caducifoglie";
  - diffuso in "quasi tutti i paesi del Mediterraneo".

**[2] Mandorlo: fiori prima delle foglie**

- https://herbarivirtual.uib.cat/en/general/754/especie/ametler (Herbari virtual del Mediterrani Occidental, Universitat de les Illes Balears)
  - "The almond tree always flowers before leaf growth";
  - "Flowering in January and February";
  - "the flowers can be white or pink".

**[3] Arance: maturazione d'inverno**

- https://www.italia.it/it/sicilia/cosa-fare/arance-rosse-di-sicilia (portale turistico ufficiale italiano)
  - Moro "si trova da dicembre a febbraio";
  - Sanguinello "fino a marzo";
  - Tarocco "fino ad aprile e anche oltre".

**[4] Clima mediterraneo**

- https://en.wikipedia.org/wiki/Mediterranean_climate
  - "dry summers and wet winters";
  - le piante "must be adapted to survive long, hot summer droughts";
  - "snow is generally seldom seen";
  - tra le piante da frutto "olive, figs, walnuts and grapes".

**[5] Palermo: medie 1991–2020 e neve**

- https://en.wikipedia.org/wiki/Palermo, sezione Climate, tabella di Palermo-Boccadifalco, fonte Servizio Meteorologico.

  | Mese | Pioggia | Giorni di pioggia |
  | --- | --- | --- |
  | gennaio | 71,4 mm | 9,3 |
  | aprile | 44,2 mm | 6,4 |
  | maggio | 25,6 mm | 3,7 |
  | luglio | 5,1 mm | 0,7 |
  | agosto | 13,4 mm | 1,8 |
  | settembre | 41,6 mm | 4,7 |
  | ottobre | 77,2 mm | 7,8 |
  | novembre | 94,3 mm | 9,4 |
  | dicembre | 81,3 mm | 10,1 |

  Sulla neve: "Snow is rare, having occurred about a dozen times since 1945".

**[6] Ciclamino napoletano, *Cyclamen hederifolium***

- https://it.wikipedia.org/wiki/Cyclamen_hederifolium
  - fiori "rosa pallido" che aprono "a fine agosto o settembre";
  - le foglie vengono dopo e "persistono fino a primavera";
  - areale "dall'Europa meridionale all'Anatolia".

**[7] *Cyclamen hederifolium*, seconda fonte**

- https://rhs.org.uk/plants/cyclamen/growing-guide (Royal Horticultural Society): "Large flowers in shades of pink appear before the leaves in early autumn".
- https://www.botanic.cam.ac.uk/the-garden/plant-list/cyclamen-hederifolium/ (Cambridge University Botanic Garden): lo elenca tra i ciclamini "autumn-flowering".

**[8] Olivo, *Olea europaea***

- https://it.wikipedia.org/wiki/Olea_europaea
  - "albero sempreverde";
  - la pagina inferiore della foglia "di colore bianco-argenteo";
  - fioritura "da maggio alla prima metà di giugno";
  - "Ottobre-dicembre è il periodo della raccolta";
  - "il fusto è cilindrico e contorto".

**[9] Melograno, *Punica granatum***

- https://it.wikipedia.org/wiki/Punica_granatum
  - "La fioritura avviene a maggio", fiori "di un vivo colore rosso";
  - "Il frutto matura a ottobre-novembre, a seconda delle varietà";
  - "è caducifoglie", la caduta delle foglie "avviene al finire dell'autunno o inizio dell'inverno";
  - presente "da epoca preistorica nell'area costiera del Mediterraneo".

**[10] Vite, *Vitis vinifera***

- https://it.wikipedia.org/wiki/Vitis_vinifera
  - "pianta caducifoglie che entra in riposo vegetativo durante la stagione fredda";
  - in Italia il germogliamento parte "dagli inizi di marzo";
  - in autunno le foglie prendono "una colorazione gialla o rossa";
  - allevamento "a pergola".

**[11] Papavero, *Papaver rhoeas***

- https://it.wikipedia.org/wiki/Papaver_rhoeas
  - "Fiorisce in primavera da aprile fino a metà luglio";
  - "cresce normalmente in campi e sui bordi di strade e ferrovie".
- Cautela del piano (`seasonal-blossoms.md`, sezione 4): si disegna come fiore di campo, mai come la spilla dei caduti.

**[12] Ginestra, *Spartium junceum***

- https://it.wikipedia.org/wiki/Spartium_junceum
  - "Fiorisce nel periodo fra maggio e giugno", fiori "di colore giallo intenso";
  - "tipica degli ambienti di gariga e di macchia mediterranea";
  - "Specie nativa dell'area del Mediterraneo".

**[13] Muri a secco, patrimonio UNESCO**

- https://ich.unesco.org/en/RL/art-of-dry-stone-walling-knowledge-and-techniques-01393
  - "Art of dry stone walling, knowledge and techniques", nella lista del patrimonio culturale immateriale;
  - l'iscrizione attuale (2024) comprende Andorra, Austria, Belgio, Cipro, Croazia, Francia, Grecia, Irlanda, Italia, Lussemburgo, Slovenia, Spagna e Svizzera.

**[14] Terrazzamenti**

- https://it.wikipedia.org/wiki/Terrazzamento
  - muri "costruiti a secco e poggiati sulla roccia viva";
  - colture "specialmente dell'olivo e della vite", con gli esempi della Costiera amalfitana e delle Cinque Terre;
  - "uliveti delimitati da muro a secco in Liguria".

**[15] Lavanda vera, *Lavandula angustifolia***

- https://www.rhs.org.uk/plants/91398/lavandula-angustifolia/details (Royal Horticultural Society): "mid to late summer it produces long, unbranched stalks carrying short, dense spikes of fragrant, pale to deep purple flowers".

**[16] Lavande, fioriture a confronto**

- https://www.botanic.cam.ac.uk/lavandula/ (Cambridge University Botanic Garden)
  - *L. angustifolia* "native to the mountains of southern Europe", "flowering in June";
  - le lavande del gruppo di *L. stoechas* "flower in spring".

**[17] Vendemmia**

- https://it.wikipedia.org/wiki/Vendemmia: "Il periodo di vendemmia varia tra luglio e ottobre (nell'emisfero boreale)".

**[18] Cicale**

- https://comptes-rendus.academie-sciences.fr/biologies/articles/10.1016/j.crvi.2014.10.008/
  - Mehdipour, Jalali Sendi e Zamanian, "External morphology and calling song characteristics in *Tibicen plebejus*", *Comptes Rendus Biologies* 338 (2015);
  - gli adulti compaiono "starting in warm places in mid-June and extending about 40 days".

**[19] Nano Banana: modelli e immagini di riferimento**

- https://aistudio.google.com/docs/image-generation (documentazione Gemini API)
  - i modelli Nano Banana arrivano a 4K e oltre;
  - "Mix up to 14 reference images to produce the final image".

**[20] Nano Banana: come scrivere i prompt**

- https://cloud.google.com/blog/products/ai-machine-learning/ultimate-prompting-guide-for-nano-banana (Google Cloud, 9 dicembre 2026)
  - "Write a narrative scene, not keywords";
  - "Favor positive framing — with targeted exceptions: Describe 'empty cobblestone street' rather than 'no cars,' saving negatives for clean exclusions ('no logos, no watermarks')";
  - "Label reference images by role, and what not to copy";
  - "End every edit with a keep clause";
  - "Make one change per turn";
  - formati tra cui 16:9.
- https://deepmind.google/models/nano-banana/prompt-guide/ (Google DeepMind)
  - chiedere il formato nel prompt, per esempio un "widescreen backdrop";
  - nominare presto la tecnica: "a watercolor painting".

**[21] Ginestra: fonti fuori dal Mediterraneo**

- https://calflora.net/bloomingplants/spanishbroom.html (California): aprile–giugno.
- https://www.rhs.org.uk/plants/68455/spartium-junceum/details: fiori "in summer and early autumn", nei giardini britannici.

**[22] *Cyclamen repandum***

- https://www.rhs.org.uk/plants/5155/cyclamen-repandum/details: fiori rosa-rossi profumati "from mid-spring".
