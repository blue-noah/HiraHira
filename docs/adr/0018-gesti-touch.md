# 18. Gesti touch e disposizione in verticale

## Stato

Accettata. Provata in Chromium con l'emulazione di un iPhone (390 × 844 e 844 × 390, eventi touch via CDP). Non ancora provata su un iPhone vero né in WebKit. Estende gli ADR 0009 e 0016.

## Contesto

Nel browser si giocava solo da tastiera, quindi non su un telefono. Su un iPhone servono gesti al posto dei tasti, una pagina che non scorra né si ingrandisca sotto le dita, e una disposizione che usi uno schermo alto e stretto.

Pulsanti disegnati sullo schermo coprirebbero il giardino e costringerebbero a guardare dove si tocca. Per questo i gesti sono relativi e valgono su tutto lo schermo.

## Decisione

- **I gesti.**

  | Azione | Gesto |
  | --- | --- |
  | Spostare | Trascinare in orizzontale: una colonna per ogni cella percorsa dal dito, misurata nella disposizione attuale |
  | Girare in senso orario | Toccare in qualunque punto |
  | Girare in senso antiorario | Toccare con due dita |
  | Scendere più veloce | Trascinare in basso e tenere: la discesa veloce resta finché il dito non si alza |
  | Pausa | Automatica quando la pagina va in background; un tocco la toglie |

  La caduta istantanea non c'è, quindi trascinare verso l'alto non fa niente.
- **Le regole del riconoscimento.**
  - **Tocco o trascinamento.** Un dito che si muove meno di 10 punti CSS ed è alzato entro 200 ms è un tocco. Oltre i 10 punti è un trascinamento, anche se comincia dopo una pressione lunga, e la rotazione non parte. Un dito fermo per più di 200 ms non fa niente.
  - **Un asse alla volta.** Il primo movimento oltre la soglia decide l'asse, quello su cui il dito si è mosso di più; a pari merito vince l'orizzontale. L'altro asse si ignora finché il dito non si alza.
  - **I passi.** Ogni cella percorsa dall'ultimo passo è un passo in quella direzione. Per tornare indietro di un passo il dito deve ripercorrere tutta la cella: un dito che trema sul confine non fa avanti e indietro.
  - **Più dita.** Due dita posate insieme e alzate in fretta, senza muoversi, sono un tocco con due dita. Tre dita, due dita che si muovono o un dito tolto dal sistema non fanno niente finché tutte le dita non si alzano. Un secondo dito durante un trascinamento si ignora.
- **Due pezzi puri in `hirahira_game`, coperti al 100% da test.**
  - `Gestures` è la macchina a stati. Riceve i tocchi (id, fase, posizione in punti, tempo) e il lato di una cella. Restituisce gesti che non sanno niente della partita: `Tap`, `TwoFingerTap`, `Drag(direzione)`, `Step(direzione)` e `Lift`.
  - `TouchPad` traduce i gesti in `Buttons`. Un tocco e un passo sono pressioni brevi in coda; il trascinamento in basso tiene `SOFT_DROP` fino a `Lift`.
  - **Un tick per pressione.** Un frame lento può contenere molti tick: se un frame lungo ripetesse la pressione in ogni tick, partirebbe la ripetizione automatica del core. Per questo la sessione chiede i pulsanti a ogni tick (`Session::advance_with`). Ogni pressione breve resta premuta esattamente un tick e lasciata il successivo, una dopo l'altra: tre passi in un frame spostano di tre colonne, non di più.
- **L'adapter.** `hirahira` usa gli eventi `Touch` di winit, che nel browser vengono dai pointer event. I pixel diventano punti con il fattore di scala della finestra, e la cella viene da `Layout`. Non servono funzioni nuove di `web-sys`. La pausa automatica usa `Occluded` di winit, che nel browser segue `visibilitychange`; su macOS scatta quando la finestra è nascosta.
- **L'audio.** Parte quando il primo dito si alza, non quando si posa: per i browser è `pointerup`, non `pointerdown`, il gesto che sblocca l'audio al tocco.
- **La disposizione in verticale.** Se la finestra è più alta che larga e le celle vengono più grandi, la tavoletta sta sopra il campo, sullo stesso asse, e il rotolo pende dal fondo della tavoletta con il suo cordino. Se no resta accanto, come prima.
  - Su un iPhone in verticale (390 × 844) la cella passa da 35 a 43 punti.
  - Su un tablet in verticale (768 × 1024) le celle sono più grandi con la tavoletta accanto, che quindi resta.
  - In orizzontale niente cambia: la scelta è la stessa di prima, e i frame dell'esempio `snapshot` sono uguali a quelli di prima, a meno del rumore della GPU.
- **La pagina.**
  - La tela ha `touch-action: none`, quindi niente scorrimento, zoom o doppio tocco.
  - Niente menu del tocco lungo, selezione o evidenziazione del tocco.
  - Il viewport usa `viewport-fit=cover`, e il corpo della pagina lascia fuori la tacca e la barra della home con `env(safe-area-inset-*)`.
  - Sugli schermi touch (`hover: none` e `pointer: coarse`) la riga dei tasti è sostituita da un aiuto ai gesti piccolo e tenue: quattro icone con una parola, che si spengono dopo 9 secondi.

## Conseguenze

- **Telefoni e tablet.** Si gioca senza tastiera. Le impostazioni (fiori, velocità, suoni) per ora si cambiano solo con i tasti, finché non c'è il menu.
- **Il menu.** Potrà usare gli stessi gesti tradotti in altro modo: `Step(Up/Down)` per le righe, `Step(Left/Right)` per i valori, `Tap` per Invio e `TwoFingerTap` per Esc. Mentre è aperto, i gesti vanno al menu invece che al `TouchPad`.
- **Le pressioni.** Un trascinamento veloce di molte colonne arriva con un piccolo ritardo, due tick per colonna: 6 colonne in 0,2 s.
- **Da provare su un iPhone vero:**
  - WebGPU o WebGL 2 su Safari iOS;
  - la fluidità con la tela a 3× e lo shader della montatura;
  - lo sblocco dell'audio e l'interruttore del silenzioso, che su iOS spegne Web Audio;
  - la safe area in orizzontale.
- **L'emulazione di Chromium.** Con un fattore di scala diverso da 1, Chromium riporta `devicePixelContentBoxSize` in pixel CSS: la finestra di winit e il suo fattore di scala non tornano, e i passi diventano più corti. Safari non ha `devicePixelContentBoxSize`, e winit usa il rettangolo CSS per il fattore di scala, che torna. Per questo le prove automatiche dei gesti usano il fattore 1.
