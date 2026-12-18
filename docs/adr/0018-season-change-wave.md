# 18. Il cambio di stagione è un'onda di vento

## Stato

Accettata. Estende l'ADR 0012.

## Contesto

Con il catalogo (ADR 0012) il renderer disegna il fiore della stagione mostrata. Al cambio di stagione i fiori del campo, la coppia e le anteprime cambiavano tutti nello stesso frame, mentre sfondo e musica sfumano in 2 secondi (ADR 0014, 0017). Il piano `seasonal-blossoms.md` chiede un passaggio che mostri a quale fiore nuovo corrisponde ogni posto, senza che i gruppi quasi completi si confondano.

## Decisione

- **Il core non cambia.** Un posto resta lo stesso posto; l'onda è solo presentazione.
- **L'onda parte con la sfumatura.** Comincia nel tick dell'evento `SeasonChanged`, lo stesso in cui partono la sfumatura dello sfondo e quella della musica. Un vento attraversa il campo da sinistra a destra in 40 tick; poi raggiunge, alla stessa velocità, le due sedi della tavoletta, a circa 7,8 e 9,1 celle dal bordo sinistro del campo.
- **Ogni fiore cambia quando il vento lo tocca** (`motion::morph`):
  - in 14 tick si chiude a bocciolo: l'apertura dei petali scende da 1 a 0 e la scala da 1 a 0,7;
  - chiuso, cambia forma;
  - in 24 tick si riapre come il fiore dello stesso posto nella stagione nuova, con un piccolo rimbalzo.

  Il bocciolo resta grande il 70% del fiore, e il posto ha la stessa famiglia di colore in tutte le stagioni (ADR 0012): il colore si legge per tutta l'onda.
- **Un fiore non torna mai indietro.** Il vento tocca un fiore una volta sola:
  - un fiore posato, quando il vento arriva alla sua colonna;
  - la coppia, la prima volta che il vento la raggiunge, anche se poi si sposta più veloce del vento;
  - quando la coppia si posa, le sue celle ricordano quel momento, e i fiori che cadono lo portano con sé.
- **La scena dice quale fiore disegnare.** Apertura e scala ci sono già: il presenter moltiplica `Bloom::open` e la scala di ogni sprite. Manca solo quale stagione disegnare, e `Background` ha già la stagione precedente. Per questo:
  - `Sprite::previous` dice al renderer di disegnare il fiore, la sagoma o il petalo di `Background::previous` invece che di `Background::season`;
  - le anteprime non sono sprite, quindi la scena porta per ognuna delle due sedi un `Morph`: stagione precedente o no, apertura e scala (`Scene::preview_morph`).

  Le alternative scartate:
  - una stagione dentro `Image::Blossom` toccava tutte le immagini e ogni `match`;
  - calcolare l'onda nel renderer a partire da `Background::mix` portava logica e curve fuori da `hirahira_game`.
- **Un soffio di petali.** Quando il vento tocca un fiore, circa uno su tre lascia andare un petalo della stagione che finisce, più piccolo e più lento di quelli della raffica (`Particles::shed`).
- **Ciò che vola resta della stagione che finisce.** I fiori e i petali ancora in volo al cambio di stagione restano della stagione vecchia (`Particles::retire`); prima cambiavano forma in volo.
- **In pausa l'onda si ferma.** Conta i tick della partita, che in pausa non avanzano (`Session::set_paused`).
- **Responsabilità.** Le curve sono in `motion.rs`; la memoria dell'onda è nel modulo `presenter::wave`. Il renderer sceglie solo la stagione da disegnare.

## Conseguenze

- Chi costruisce una `Scene` a mano (esempi, test, il menu) aggiunge `preview_morph: [Morph::DONE; 2]`.
- L'onda finisce in 99 tick, prima dei 120 della sfumatura: `Background::previous` è ancora la stagione che finisce.
- Le sedi della tavoletta sono due costanti del presenter: se la disposizione cambia molto, vanno aggiornate. Cambiano solo i tempi dell'onda.
- L'esempio `season` gioca la partita automatica con una stagione per catena e salva otto frame per ogni cambio, per approvare l'onda senza giocare.
