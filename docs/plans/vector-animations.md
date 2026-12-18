# Piano: fiori vettoriali e animazioni continue

Obiettivo dell'utente: "più frame, sia quando il fiore è già stato posizionato, sia quando è in discesa", con rotazioni, ingrandimenti, cambi di luce e trasparenze.

Decisione (ADR 0010): fiori vettoriali disegnati dal codice, un petalo alla volta, con una texture a pennellate nello shader. La proposta animata, approvata dall'utente l'11 dicembre 2026, è nella pagina [Animazioni dei fiori](https://claude.ai/artifact/5r12JRVCof6bnpXeLHBMUT).

**In sintesi.**

- Le animazioni diventano curve continue calcolate a ogni frame: niente più 3 o 5 frame dipinti.
- Il presenter decide lo stato di ogni fiore; il renderer lo trasforma in petali; il core non cambia.
- Prima arrivano le animazioni a trasformazioni sugli sprite di oggi, poi i fiori vettoriali e le animazioni per petalo.
- Alla fine l'atlante degli sprite sparisce e un fiore nuovo è fatto solo di dati.

## 1. Stato di un fiore nella scena

`Sprite` oggi ha posizione, una sola scala, rotazione e opacità. Diventa:

| Campo | Significato | PR |
| --- | --- | --- |
| `x`, `y`, `rotation`, `opacity` | come oggi | — |
| `scale_x`, `scale_y` | scala separata: schiacciamento e allungamento | 1 |
| `light` | luce additiva, da 0 a 1: si somma dove il fiore è opaco | 1 |
| `tint` | colore moltiplicato: luce di stagione | 1 |
| `bloom` | stato dei petali: apertura (coppa), sfoglia (vento), fase del fremito, riflesso | 4 |

La base del fiore resta ferma quando si schiaccia: il presenter sposta il centro, il renderer non sa niente di atterraggi.

## 2. Catalogo delle animazioni

Tempi in tick a 60 Hz. "Continua" vuol dire un'oscillazione che non finisce.

### In discesa

| Animazione | Proprietà | Durata | Dettaglio |
| --- | --- | --- | --- |
| Nascita dal bocciolo | scala, apertura, luce, opacità | 27 | scala da 0,55 a 1 con rimbalzo, petali da chiusi ad aperti, lampo di luce che si spegne |
| Caduta a foglia | rotazione | continua | ±0,11 rad a 0,8 Hz, pivot e satellite in controfase |
| Rotazione a molla | rotazione, scala | 18 | la coppia supera il bersaglio del 10% e si assesta; ogni fiore ruota anche di un passo della sua simmetria (72° sakura, 90° forsizia, 60° giada) |
| Inclinazione | rotazione, scala | 12 | inclinazione proporzionale alla velocità orizzontale, al massimo 0,35 rad; allungamento fino all'8% |
| Discesa veloce | scala, opacità | continua | stiramento verticale 1,12, scia di 3 copie a opacità 0,35, 0,2 e 0,1 |
| Fiore attivo | luce, alone | continua | luce da 0,12 a 0,22 a 1,1 Hz e alone morbido |
| Sagoma di atterraggio | opacità | continua | opacità tra 0,2 e 0,32 a 0,9 Hz |

### Posati

| Animazione | Proprietà | Durata | Dettaglio |
| --- | --- | --- | --- |
| Atterraggio a molla | scala, apertura | 24 | impulso smorzato: `scale_y = 1 - k`, `scale_x = 1 + 0,7 k`, petali a coppa; il colpo scende ai fiori sotto con 4 tick di ritardo per riga e forza dimezzata |
| Respiro | scala | continua | ±2,5% a 0,35 Hz, fase per cella |
| Brezza | rotazione, petali | continua | l'ondeggio di oggi (±0,06 rad) più un fremito indipendente per petalo |
| Riflesso | luce | 54 | una banda di luce attraversa in diagonale un fiore scelto a caso, ogni 2,5 secondi circa |
| Steli che crescono | scala, luce | 21 | lo stelo cresce dal centro con rimbalzo; le foglie si aprono dopo; lampo sui due fiori |

### Vento, catene, brina e stagioni

| Animazione | Proprietà | Durata | Dettaglio |
| --- | --- | --- | --- |
| Carica | luce, scala | 10 | dentro i 36 tick di `clear_ticks`: luce fino a 0,7, scala fino a 1,12 |
| Vento che sfoglia | per petalo: posizione, rotazione, ribaltamento, opacità | 26 + volo | i petali si staccano da destra verso sinistra, a spirale; il petalo che vola è la particella |
| Catena | luce, anelli, alone | 40 | luce 0,25 × anello; un anello d'onda in più per ogni anello della catena |
| Ricaduta con gravità | posizione, scala | caduta + 24 | accelerazione costante e rimbalzo all'arrivo (sezione 5) |
| Brina | luce, opacità, rotazione | 36 | il bocciolo di ghiaccio si carica di luce come un fiore, poi il vento lo sfoglia: i petali di ghiaccio volano via a spirale, con stelline e gocce |
| Luce di stagione | tinta | 120 | tinta di fiori e particelle che segue la dissolvenza dello sfondo |

## 3. Architettura

| Crate | Cambia |
| --- | --- |
| `hirahira_core` | niente |
| `hirahira_game` | `Sprite` più ricco; `motion.rs` con molla, impulso smorzato e gravità, funzioni pure; il presenter tiene la memoria delle animazioni nuove: nascita, rotazioni, atterraggi, onde, carica, riflessi |
| `hirahira_render` | luce e tinta nell'istanza e nello shader; poi `rig.rs` (petali di ogni fiore e loro pose), `tessellate.rs` (Bézier in triangoli), `brush.rs` (texture generata), una pipeline per i petali con lo shader `petal.wgsl` |
| `hirahira_assets` | alla fine prepara solo gli sfondi |

### Il disegno dei petali

- **All'avvio.** Ogni forma di petalo si tassella una volta sola. I vertici portano la coordinata locale (u lungo la larghezza, v dalla base alla punta) e la distanza dal bordo.
- **A ogni frame.** Il renderer espande ogni fiore della scena nelle istanze dei suoi petali: trasformazione affine, tre colori della sfumatura, luce, opacità, scostamento delle pennellate.
- **Disegno.** I petali si disegnano con istanze, una chiamata per ogni sequenza di petali con la stessa forma, nell'ordine della scena.
- **Shader.** Sfumatura lungo v, luce calcolata in alto a sinistra, pennellate in sovrapposizione, bordo da acquerello con `smoothstep` sulla distanza dal bordo.
- **Volume.** Con 80 fiori e 15 petali sono circa 1200 istanze per frame: poche anche per il Raspberry Pi di riferimento (ADR 0005).

## 4. Roadmap

Ogni passo è una PR che passa il quality gate dell'ADR 0005.

| # | PR | Contenuto | Criteri di accettazione |
| --- | --- | --- | --- |
| 1 | Luce e tinta | `Sprite` con `scale_x`, `scale_y`, `light`, `tint`; istanza da 17 float; una riga nello shader; ADR 0010 | frame dello snapshot identici pixel per pixel a prima |
| 2 | Animazioni a trasformazioni | molla, impulso, gravità in `motion.rs`; nascita, caduta a foglia, rotazione a molla, inclinazione, discesa veloce, fiore attivo, sagoma, atterraggio a molla con onda, respiro, steli che crescono, carica, catena, luce di stagione, tutte sugli sprite di oggi | test delle curve e del presenter; snapshot approvato dall'utente |
| 3 | Fiori vettoriali | tassellatore, rig dei 5 fiori, texture a pennellate, pipeline dei petali; i fiori fermi diventano vettoriali | test di tassellatore, rig e texture; snapshot a confronto con le tavole, approvato dall'utente |
| 4 | Animazioni per petalo | `bloom` nella scena: apertura a coppa, vento che sfoglia con i petali come particelle, fremito, riflesso | test delle pose dei petali; snapshot approvato |
| 5 | Tutto vettoriale | steli, sagome, brina, scintille in vettoriale; atlante e tavole degli sprite rimossi; `hirahira_assets` solo per gli sfondi | binario più leggero di almeno 1,3 MB; snapshot approvato |
| 6 | Ricaduta con gravità | curva di gravità sulla caduta dopo il vento (sezione 5) | test del presenter; partita di riferimento aggiornata se cambiano i tempi |

**Stato.** I passi 1 e 2 sono in #10, il 3 in #11, il 4 in #14, il 5 nella PR "Tutto vettoriale". Nel passo 5:

- la sagoma di atterraggio è il contorno del rig del suo fiore, calcolato all'avvio raggio per raggio, e ha la grandezza del fiore: prima era 1,6 volte più grande;
- lo stelo, il bocciolo con la brina, le stelline e i tre petali in volo sono rig, disegnati dalla pipeline dei petali; i petali in volo prendono i colori del fiore da cui vengono;
- la brina non ha più tre frame: il vento la sfoglia come un fiore, in modo continuo;
- i quadrilateri restano solo per sfondi, pannelli e cifre, e non hanno più luce.

Dopo il passo 5 il piano "fiori dal mondo" si rivede: un giardino diventa dati del rig, non tavole da generare.

Il passo 6 è nella PR "Ricaduta con gravità" (sezione 5):

- la curva sta in `presenter/fall.rs`, con `gravity` e `rebound` in `motion.rs`;
- anche i fiori impilati sopra un fiore sospeso cadono a schermo insieme a lui, e gli steli aspettano l'arrivo: prima restavano fermi finché il core non li spostava.

## 5. Ricaduta con gravità: tempi del core

Il core fa scendere le celle sospese di una riga ogni `settle_ticks_per_row` tick. Con una discesa lineare in ogni riga una caduta lunga sembra una scala a velocità costante, e con 3 tick una caduta di 2 righe dura 6 tick, troppo poco per vedere l'accelerazione.

**Come funziona.**

- Ogni fiore sospeso arriva sopra le celle piene della sua colonna: il presenter conta quante sono e ne ricava le righe che mancano.
- Nella ricaduta tutti i fiori che cadono scendono di una riga a ogni passo del core. Il presenter conta i tick dall'inizio della caduta, e per ogni fiore ricava la riga di partenza e la durata `T` della sua caduta nel core.
- La posizione a schermo è `partenza − rows × (t / T)²`: accelera per tutto il tragitto, non riga per riga.
- Al tick in cui il core lo mette nella riga d'arrivo, la curva è finita: la catena parte sempre dopo.
- All'arrivo il colpo smorzato di `motion.rs` lo schiaccia e poi lo fa saltare di circa un dodicesimo di cella; in 24 tick è di nuovo fermo.
- La caduta comincia di nuovo quando cade la brina. In pausa si ferma con il resto: il presenter si muove solo con i tick e la frazione di tick.
- In colonne diverse i fiori partono insieme e arrivano ognuno quando arriva nel core: chi cade meno righe accelera un poco di più. Un fiore più in alto non raggiunge mai quello sotto, perché cade almeno altrettante righe.

Proposta: il presenter conosce la riga di arrivo di ogni cella e rimappa l'avanzamento con una curva a gravità, `drop = rows × (t / T)²`. La curva finisce insieme alla caduta del core, così una catena non parte mai prima che il fiore sia arrivato. Per renderla visibile `settle_ticks_per_row` passa da 3 a 5: una caduta di 2 righe dura 10 tick, poi segue il rimbalzo. È un parametro delle regole (ADR 0004), non una modifica del core, ma cambia i tempi della partita di riferimento: va confermato nella PR 6.

### Tempi: da 3 a 5 tick per riga

Nella PR 6, in un commit a parte che si toglie da solo, `settle_ticks_per_row` passa da 3 a 5 nelle regole predefinite. Aspetta la conferma dell'utente.

| | 3 tick per riga | 5 tick per riga |
| --- | --- | --- |
| caduta di 1 riga | 3 tick, 50 ms | 5 tick, 83 ms |
| caduta di 2 righe | 6 tick, 100 ms | 10 tick, 167 ms |
| caduta di 4 righe | 12 tick, 200 ms | 20 tick, 333 ms |
| attesa dopo l'arrivo, prima della catena | 3 tick | 5 tick |
| un anello di catena con 2 righe di caduta (raffica di 36 tick, caduta, attesa) | 45 tick, 750 ms | 51 tick, 850 ms |
| partita di riferimento (seme 2026, 20 000 tick): punti, coppie, stagione | 1660, 538, estate | 1840, 455, primavera |
| tick di ricaduta nella partita di riferimento | 5513 (28%) | 7965 (40%) |

I preset di velocità delle impostazioni toccano solo la discesa della coppia: restano validi con tutti e due i valori.

## 6. Rischi

| Rischio | Mitigazione |
| --- | --- |
| Troppo movimento: il campo non è più rilassante | ampiezze piccole e fasi diverse per cella; il riflesso tocca un fiore alla volta; tutto si regola con costanti nominate |
| Le oscillazioni confondono la posizione della coppia | la rotazione resta sotto 0,35 rad e la posizione logica non cambia; la sagoma di atterraggio resta |
| Lo stile vettoriale perde il calore delle tavole | pennellate, bordo da acquerello e luce calcolata; confronto con le tavole nello snapshot del passo 3 |
| La GPU nel browser | istanze, texture e fusione usate sono nei limiti di WebGL 2, e quindi di WebGPU, l'unico usato dal 15 dicembre 2026 (ADR 0023) |
| Prestazioni sul Raspberry Pi | istanze per petalo, tassellazione una sola volta all'avvio; misura con lo snapshot quando arriverà il dispositivo |
