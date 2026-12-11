# 10. Fiori vettoriali animati, con pennellate nello shader

## Stato

Accettata

## Contesto

Un fiore oggi è uno sprite dipinto con pochi frame: un'immagine ferma, 3 frame di atterraggio, 5 di vento. La coppia in discesa non ha animazioni proprie e un fiore posato ondeggia soltanto. Servono molti più frame, sia in discesa sia da posati, con rotazioni, ingrandimenti, cambi di luce e trasparenze.

Le strade valutate:

- **A.** fiori disegnati dal codice come forme vettoriali, un petalo alla volta;
- **B.** petali dipinti come tessere separate e ricomposti dal codice;
- **C.** solo trasformazioni sugli sprite di oggi.

La B tiene lo stile pittorico, ma la luce dipinta ruota con il petalo e ogni fiore, e ogni giardino futuro, chiede nuove tavole smontate. La C non permette l'apertura a coppa né la sfoglia per petalo.

## Decisione

- Strada A, con una texture a pennellate stesa dallo shader per mantenere un aspetto pittorico.
- **Rig.** Ogni fiore è un rig: un centro e da 4 a 17 petali. Ogni petalo è una forma chiusa di curve di Bézier, tassellata in triangoli all'avvio dal nostro codice, senza dipendenze nuove (ADR 0006).
- **Petalo sulla GPU.** Ogni vertice porta le coordinate locali del petalo e la distanza dal bordo. Lo shader calcola:
  - la sfumatura dalla base alla punta;
  - la luce, sempre da in alto a sinistra;
  - il bordo scurito come un acquerello;
  - le pennellate.
- **Texture a pennellate.** È una texture in scala di grigi generata all'avvio da un seme fisso: nessun file. Si fonde in sovrapposizione con il colore del petalo e segue il petalo quando ruota o si piega.
- **Animazioni.** Le animazioni sono curve continue (molle, impulsi smorzati, gravità), calcolate a ogni frame con la frazione di tick che il presenter riceve già.
- **Responsabilità.** Il presenter (`hirahira_game`) decide lo stato di ogni fiore:
  - posizione, scala orizzontale e verticale, rotazione;
  - opacità, luce additiva, tinta;
  - apertura, sfoglia, fremito, riflesso.

  Il renderer trasforma quello stato in petali. Il core non cambia: il determinismo resta intatto.
- **Luce additiva.** Si somma dove il fiore è opaco. Aloni e anelli usano la fusione premoltiplicata che c'è già: un colore con alfa 0 si somma allo sfondo.

## Conseguenze

- **Aspetto.** Fiori nitidi a ogni risoluzione, anche su Retina e nel browser. Lo stile è più grafico delle tavole dipinte; le pennellate lo avvicinano.
- **Atlante.** Steli, brina, scintille e petali in volo sono diventati vettoriali anche loro, e la sagoma di atterraggio è il contorno del rig del suo fiore: l'atlante degli sprite (1,3 MB) è sparito. Questo supera in parte l'ADR 0007, che resta per gli sfondi.
- **Nuovi fiori.** Un fiore nuovo, e un giardino del piano "fiori dal mondo", diventa dati: forme dei petali, numero, disposizione, colori. Non servono più tavole generate.
- **Lavoro e test.** Il renderer guadagna un tassellatore, una seconda pipeline per i petali e la texture delle pennellate. La parte pura (curve, rig, tassellatore, texture) è coperta dai test; la parte GPU si controlla con l'esempio `snapshot` (ADR 0005).
- **Percorso.** Il piano è in `docs/plans/animazioni-vettoriali.md`.
