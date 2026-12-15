# 16. Campo e pannello come kakejiku ed ema

## Stato

Accettata. Estende l'ADR 0010.

## Contesto

Il campo e il pannello erano due rettangoli neri al 30% con le cifre a sette segmenti in bianco: funzionavano, ma sembravano un prototipo accanto ai fiori dipinti e agli sfondi. Serviva una veste con dettagli tenui ed eleganti, che non sembrasse fatta di righe rette ma non distraesse dai fiori.

Sono state proposte quattro direzioni:

- **Kasumi:** foschia sfocata attorno al campo;
- **Sumi:** cornice a pennello di gesso;
- **Kumiko:** telaio di legno a incastri;
- **Kakejiku ed ema:** rotolo appeso e tavoletta votiva.

La quarta è la più ricca, e quindi la più rischiosa: seta e tavoletta possono tirare l'occhio fuori dal campo. È quella scelta, con un vincolo: i fiori devono leggersi almeno come prima.

## Decisione

- **Il campo è un rotolo appeso (kakejiku).**
  - Una seta velata del colore della stagione gira attorno al campo: più alta sopra, dove fa da cielo e schiarisce verso i fiori, più bassa sotto.
  - Nella seta c'è un motivo a contrasto molto basso, diverso per stagione: asanoha in primavera, seigaiha in estate, shippō in autunno, kikkō in inverno.
  - Sopra e sotto il campo corrono due strisce d'oro opaco, con un filetto sottile attorno.
  - In alto c'è un bastone laccato con il cordino, in basso un rullo con i pomoli.
- **Dentro il campo c'è solo un velo.** È un'ombra appena tinta, un po' più densa verso gli orli, con i fili delle colonne al 5%. Nulla dietro i fiori è più contrastato dei fiori.
- **La riga nascosta si sfuma.** Una foschia del colore del cielo, alta 0,3 celle, scende dalla striscia dorata sopra i fiori. La coppia che entra emerge dalla seta invece di spuntare da una riga dritta. La foschia si ferma prima del centro dei fiori della riga più alta.
- **Il pannello è una tavoletta votiva (ema).**
  - È di legno venato, con il tettuccio e il cordino annodato.
  - È alta 4,6 celle invece di 6.
  - Le prossime due coppie stanno ciascuna nel suo incavo; la seconda è più piccola.
  - Un divisore a pennello porta un fiorellino della stagione.
  - Il punteggio ha cifre calligrafiche a inchiostro.
- **Tutto è procedurale, senza immagini nuove (come l'ADR 0010).**
  - Seta, motivi, strisce, bastone, rullo, velo, tavoletta, incavi e foschia sono quadrilateri riempiti da un nuovo shader a campi di distanza (`mount.wgsl`). La trama della seta e le venature del legno vengono dalla texture a pennellate che c'è già.
  - Cordini, nodo, divisore e cifre sono tratti di pennello: due forme nuove (la goccia del pennello e il pezzo di cordino), tassellate all'avvio. Le disegna la pipeline dei petali, con le stesse pennellate e lo stesso bordo da acquerello.
  - Le cifre restano a sette segmenti, perché si riconoscono subito, ma ogni segmento è un tratto con l'attacco pieno e l'uscita affilata.
- **Responsabilità.** Il modulo `mount` del renderer decide posizioni, colori e parametri; lo shader disegna. Le scelte di stagione vengono da `Background`: la seta, il motivo, il cordino e il velo da `season` e `previous`, che si sfumano con `mix` durante il cambio; il legno prende la `tint` della scena, come i fiori.

## Conseguenze

- **Leggibilità.** Il contrasto medio tra i fiori e ciò che hanno dietro è uguale o un po' più alto di prima nelle quattro stagioni, e il fondo del campo è più calmo: meno variazione di luce e meno trama.
- **Disegno.** Il renderer ha una terza pipeline, una sola chiamata per tutti gli ornamenti. Lo shader è lungo, ma ogni parte è una funzione piccola e indipendente.
- **Stagioni.** Una stagione nuova, o un'arena, porta i suoi colori e il suo motivo; un motivo nuovo è una funzione di distanza in più nello shader.
- **Test.** La parte pura (posizioni, colori, sfumature tra stagioni, tratti, cifre) è coperta dai test. Lo shader si controlla con l'esempio `snapshot`, come le altre pipeline (ADR 0005).
- **Menu.** Il menu (ADR 0013) è un secondo rotolo appeso davanti alla partita, con la stessa seta, lo stesso bastone, lo stesso rullo e lo stesso cordino. Al posto del campo c'è una carta washi (un genere in più di `mount.wgsl`), dove i nomi e i valori sono scritti a inchiostro con le lettere di EB Garamond (ADR 0021), e fiori, foglie, ramo e uccellino sono dipinti con i rig e i tratti di pennello. La riga scelta ha una velatura appena tinta del colore del cordino e il fiorellino del divisore a sinistra. Il rotolo si srotola dall'alto quando il menu si apre e si arrotola quando si chiude. Mentre è aperto la tavoletta svanisce quasi del tutto, perché il rotolo non la tagli a metà (ADR 0020).
- **Spazio.** Il rotolo occupa il margine attorno al campo: i pomoli stanno nella mezza cella che la disposizione lascia ai lati, anche quando la finestra è stretta.
- **In verticale.** Su uno schermo alto e stretto la tavoletta sta sopra il campo, e il rotolo pende dal fondo della tavoletta invece che da un chiodo sopra la finestra (ADR 0019).
