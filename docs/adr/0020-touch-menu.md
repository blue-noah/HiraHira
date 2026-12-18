# 20. Il menu al tocco e con il mouse

## Stato

Accettata. Provata in Chromium con l'emulazione di un iPhone (390 × 844, eventi touch via CDP, fattore di scala 1 come nell'ADR 0019). Non ancora provata su un iPhone vero. Il testo, il mouse e i tocchi sulle parole sono venuti dopo, con l'ADR 0021, e sono provati anche in Chromium con il mouse, con WebGPU e, finché c'era, con WebGL 2 (ADR 0023). Estende gli ADR 0013, 0016 e 0019.

## Contesto

Il menu senza testo (ADR 0013, piano `seasonal-blossoms.md`, sezione 6) si usava solo da tastiera: su un telefono le impostazioni non si potevano cambiare. L'ADR 0019 proponeva di tradurre i gesti relativi in frecce, ma nel menu ogni scelta è già un'immagine: toccarla è più diretto che contare passi.

Per aprire il menu durante la partita serve un gesto che la partita non usa. Il tocco con due dita gira all'indietro, e un trascinamento sposta o fa scendere.

Il rotolo del menu, appeso al centro, copriva a metà la tavoletta: il punteggio sporgeva dal suo bordo.

## Decisione

- **Il tocco diretto.** Con il menu aperto i tocchi vanno al menu, non al `TouchPad`. Un tocco sceglie la riga in cui cade e, se cade su un'immagine, fa subito ciò che vuol dire:

  | Si tocca | Che cosa fa |
  | --- | --- |
  | Un fiore | diventa l'ultimo in gioco: il terzo vuol dire tre fiori; il primo e il secondo ne danno due, il minimo |
  | Una foglia di bambù | dà la sua velocità: la prima è la brezza, la quinta la tempesta |
  | L'uccellino | lo sveglia o lo addormenta, con i suoni d'ambiente |
  | La coppia di "gioca" | avvia la partita, o la riprende |

  Fuori dalla carta, o in una riga lontano dalle immagini, il tocco sceglie solo la riga o non fa niente. Le aree da toccare sono un po' più larghe delle immagini, perché un dito è grosso.
- **Le parole.** Con il testo (ADR 0021) ogni riga ha il nome a sinistra e il valore a destra, e le immagini stanno sotto. Si toccano anche le parole:

  | Si tocca | Che cosa fa |
  | --- | --- |
  | Il segno ‹ o › attorno al valore | come la freccia sinistra o destra |
  | Il valore | come invio: spegne o accende l'ambiente o il suono; sui fiori e sulla velocità sceglie solo la riga |
  | Il nome di Play, o il suo valore | avvia la partita, o la riprende |
  | Il nome di un'altra riga | sceglie la riga |

  I segni ‹ › stanno solo attorno al valore della riga scelta, ma si toccano anche nelle altre: il tocco sceglie la riga e cambia il valore insieme.
- **La riga Sound.** Tra l'ambiente e Play c'è la riga del suono, come M, che resta la scorciatoia. Non ha un'immagine: il valore, On o Off, basta.
- **Il mouse.** Su macOS e nel browser il clic sinistro fa ciò che fa un tocco nello stesso punto, appena il tasto si abbassa, e come ogni tasto sblocca l'audio nel browser. Il passaggio del mouse su una riga la sceglie (`Menu::hover`), come su e giù, senza cambiare niente. In partita il mouse non fa niente. Gli eventi sono quelli del cursore di winit, gli stessi sulle due piattaforme; nel browser winit manda i tocchi solo come `Touch`, quindi un dito non diventa anche un clic.
- **La riga scelta si vede.** Le parole della riga scelta sono piene, quasi nere; quelle delle altre righe sono sbiadite. Il fiorellino resta sul margine e la velatura dietro la riga copre anche la sua immagine. Attorno al valore della riga scelta ci sono ‹ e ›; un segno che non porta più in là, come › alla tempesta, è appena accennato.
- **Il tocco lungo.** Un dito solo che resta fermo almeno 0,6 s, sotto la soglia di movimento di 10 punti, è `Gesture::Hold`. Arriva mentre il dito è ancora giù, e quando si alza non ne viene altro. In partita, o in pausa, apre il menu come Esc. Il riconoscitore non riceve eventi da un dito fermo: l'app lo interroga a ogni frame con `Gestures::wait`.
- **Dove sta la logica.** Da un punto della carta alla riga e al valore decide `Menu::tap`, nel modello puro di `hirahira_game`, con le stesse misure con cui il menu dice dove disegnare (`MenuView`). Il renderer fa il cammino inverso del disegno con `paper_point`: dal pixel della finestra alle celle della carta. L'app fa solo il collegamento: il punto dove il dito si alza, `paper_point`, `Menu::tap`, il salvataggio.
- **La tavoletta sfuma.** Mentre il menu si srotola la tavoletta, con le sedi, le anteprime, il punteggio e il suo cordino, svanisce fino al 6% con la stessa curva; torna mentre il menu si arrotola. Il rotolo del campo resta.
- **La carta.** Prima del testo la carta si stringeva attorno alle immagini (5,2 × 5,4 celle). Con il testo è più alta, 5,6 × 8,2 celle, con il titolo in alto.
- **In verticale.** Su un telefono in verticale le celle del campo sono piccole: il rotolo del menu cresce finché prende al più il 90% della larghezza, sempre al centro. In orizzontale ha le celle del campo, come prima.
- **L'uccellino addormentato.** Si fa una palla di piume più grigia, con la coda bassa e la testa girata sul dorso, sotto l'ala: si vede la punta del becco tra le piume, non l'occhio. Sopra resta la falce di luna. Le due sagome, sveglio e addormentato, sfumano l'una nell'altra.

## Conseguenze

- **Telefoni.** Le impostazioni si cambiano anche al tocco, senza pulsanti disegnati: si toccano le parole o le immagini.
- **Il tocco lungo.** Ha un prezzo piccolo: un dito tenuto fermo più di 0,6 s prima di trascinare non trascina più, apre il menu. Prima un dito fermo a lungo non faceva niente.
- **Un tocco, una scelta.** Toccare un'immagine in una riga non scelta la sceglie e cambia il valore insieme: non serve un tocco per scegliere la riga e uno per il valore. Toccare la coppia avvia subito.
- **Da provare su un iPhone vero:** il tocco lungo con il menu contestuale di Safari spento dalla pagina (ADR 0019), e la precisione dei tocchi con il fattore di scala 3.
