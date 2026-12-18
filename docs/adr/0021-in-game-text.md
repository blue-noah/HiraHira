# 21. Il testo nel gioco: lettere vettoriali di EB Garamond

## Stato

Accettata. Provata su macOS con l'esempio `menu` e nel browser, con WebGPU e, finché c'era, con WebGL 2 (ADR 0023), anche in emulazione di un iPhone. Estende gli ADR 0006, 0010, 0013, 0016 e 0020.

## Contesto

Il menu parlava solo per immagini (ADR 0013, ADR 0020). Provandolo, il giocatore ha chiesto il testo, in inglese: un'immagine sola non dice che cosa si sta scegliendo, né quale valore è scelto.

Il gioco non disegnava lettere: le cifre del punteggio sono sette segmenti fatti a pennello (`digits.rs`). L'ADR 0006 non ammette dipendenze nuove nel gioco, quindi niente librerie per leggere o disegnare font. Il testo deve:

- stare nello stile del rotolo (ADR 0016): inchiostro su carta washi, elegante, niente aspetto da interfaccia standard;
- essere nitido a ogni misura e su schermi Retina, perché il menu cresce con la finestra e su un telefono in verticale ha celle più grandi di quelle del campo;
- funzionare nel browser, allora con WebGPU e con WebGL 2; dal 15 dicembre 2026 solo con WebGPU (ADR 0023).

## Decisione

- **Il font.** EB Garamond Regular, di Georg Duffner e Octavio Pardo, con la SIL Open Font License 1.1. È un Garamond classico, vicino al Palatino e all'Iowan Old Style del sito. L'altro candidato era Cormorant Garamond: è un carattere da titoli, con filetti sottilissimi e un occhio piccolo. A 15 punti su un telefono i filetti si perderebbero. EB Garamond ha un occhio normale e tratti sottili ma solidi, e si legge anche piccolo.
- **Nel repository.** Ci sono il font, `assets/fonts/EBGaramond-Regular.ttf`, la versione statica del progetto EBGaramond12 al commit `106a4a6`, e la sua licenza, `assets/fonts/OFL.txt`.
- **La generazione.** Il font si legge solo quando si generano i dati. Lo fa `scripts/glyphs.py`, con fontTools 4.60.2 fissato nell'intestazione dello script, e si lancia con `uv run scripts/glyphs.py`. Lo script scrive `crates/hirahira_render/src/font.rs` con:
  - i glifi dell'ASCII stampabile, più ‹ e › per i segni del menu: 97 glifi, con l'avanzamento e i contorni come punti TrueType (sulla curva o di controllo) in unità del font;
  - le 442 coppie di crenatura della funzione `kern` di GPOS tra questi caratteri.

  Il file generato è dato, come il catalogo dei fiori (ADR 0012). Rigenerarlo dallo stesso font dà lo stesso file, e rustfmt non lo tocca.
- **Le lettere nel gioco.** All'avvio il renderer tassella tutti i glifi, in circa 4 ms su un Mac:
  1. ogni curva quadratica si spezza in tratti dritti, entro un millesimo di em;
  2. il riempimento si taglia a orecchie (`fill.rs`). La profondità dei contorni dice quali sono pieni e quali buchi, ogni buco si unisce al suo contorno con un ponte, e poi si staccano i triangoli. Il tassellatore dei petali (ADR 0010) vale solo per forme stellate, e una "o" o una "s" non lo sono;
  3. attorno a ogni contorno c'è una frangia larga un pixel. Lo shader `glyph.wgsl` sposta di mezzo pixel verso il pieno i vertici interni e di mezzo pixel verso fuori quelli esterni, lungo la bisettrice dell'angolo, e la copertura sfuma da 1 a 0. L'orlo è morbido e preciso a ogni misura, senza campionamento multiplo e senza texture di glifi. Un test verifica che i triangoli di ogni glifo coprano esattamente l'area dei suoi contorni.

  Ogni lettera è un'istanza (`Print`): origine, misura dell'em e di un pixel, inchiostro. I vertici di tutte le lettere stanno in un solo buffer con indici a 32 bit.
- **L'aspetto.** L'inchiostro è quello dei segni del rotolo (`INK`) e lascia trasparire un poco la trama della carta: la texture delle pennellate (ADR 0010) lo schiarisce di un quarto al massimo. La riga di testo (`Line`) segue gli avanzamenti e la crenatura del font, con uno spazio in più tra le lettere se serve, come nel titolo; si allinea all'inizio o al centro.
- **Il menu.** Ogni riga ha il nome a sinistra e il valore a destra, in inglese; le immagini restano sotto il testo, come illustrazione del valore (ADR 0013, ADR 0020).

## Alternative scartate

- **Un atlante di campi di distanza (SDF).** È una texture: sopra la misura per cui è stato fatto arrotonda gli angoli e sfuma, e va generata e caricata come un'immagine.
- **Leggere il font nel gioco.** Servirebbe una libreria, e si scaricherebbero 600 KB di font per un centinaio di glifi.
- **Curve di Loop e Blinn.** Sono più complesse: la sfumatura dell'orlo vale per le curve, non per i lati dritti.
- **Il campionamento multiplo.** Cambierebbe tutte le pipeline, e anche il disegno di petali e rotolo, che sfumano già da sé.

## Conseguenze

- **Il peso.** Il wasm ottimizzato passa da 2 134 347 a 2 211 379 byte: 77 KB in più (+3,6%), 37 KB con gzip e 29 KB con brotli. Quasi due terzi sono i punti dei contorni, il resto è il codice del taglio a orecchie e della frangia, e lo shader.
- **La licenza.** La OFL permette di includere il font in un programma, anche proprietario, purché il programma non venda il font da solo e la licenza lo accompagni. Il gioco ne contiene una versione modificata, solo i contorni di 97 glifi. Il file generato riporta in testa il copyright e la licenza, e il pacchetto web pubblica `licenses/EBGaramond-OFL.txt` accanto al gioco. EB Garamond non ha nomi riservati, quindi la versione ridotta può chiamarsi come l'originale. Quando ci sarà un pacchetto per macOS, la licenza dovrà entrarci.
- **Altri caratteri.** Il testo è solo ASCII. Per altre lingue basta aggiungere i caratteri allo script e rigenerare. Le parole del menu sono nel modello del menu e in `Pace::name`: una traduzione le sposterà in una tabella.
- **Il punteggio.** Le cifre del punteggio restano quelle a pennello dell'ADR 0016: sono un segno della tavoletta, non testo.
