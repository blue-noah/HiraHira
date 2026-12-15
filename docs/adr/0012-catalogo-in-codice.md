# 12. Il catalogo dei fiori è codice

## Stato

Accettata.

## Contesto

Il core conosce sei posti senza nome (ADR 0011). Quale fiore occupa un posto dipende dalla stagione mostrata e, più avanti, dall'arena (piano `fiori-di-stagione.md`): 4 stagioni × 6 fiori per ogni arena, ciascuno con la sua specie, la sua sagoma, i suoi colori e la sua fonte.

Questi dati devono rispettare regole di leggibilità precise: in ogni stagione sei sagome diverse, colori distinti anche in scala di grigi e per chi vede i colori in modo diverso, in ogni prefisso dei posti. Se le regole restano un documento, il primo fiore nuovo le può rompere senza che nessuno se ne accorga.

Fino a oggi i rig dei fiori vivevano nel renderer (ADR 0010), insieme al codice che li disegna.

## Decisione

- Un crate nuovo, `hirahira_garden`, è l'unica fonte di verità per arene, stagioni e fiori. Come il core è `no_std` e senza allocazioni: solo dati `const`. Dipende solo da `hirahira_core`, per `Variety`. Con le arene anche `Season` sta nel catalogo (ADR 0022).
- I tipi:
  - `Arena`: un luogo con le sue stagioni, da 2 a 6, e il suo punto sull'atlante. Per ora c'è solo `JAPANESE_GARDEN`, con 4 (ADR 0022);
  - `SeasonSet`: i 6 fiori nell'ordine dei posti, la luce, il mese in cui comincia, il dipinto, i colori del rotolo e i suoni della stagione;
  - `Flower`: nome giapponese e italiano, specie, sagoma, rig e fonte;
  - `Silhouette`: la tassonomia fissa delle sagome;
  - `Family`: la famiglia di colore di ogni posto, uguale in tutte le stagioni (giallo, blu, cremisi, bianco, rosa, viola);
  - `Season`: una stagione di un'arena, quella che la presentazione mostra;
  - `Blossom`: un fiore del catalogo per nome, cioè stagione + posto.
- I dati del rig (`Rig`, `Whorl`, `Fill`, `Palette`, `Shape` e i contorni di Bézier) si spostano dal renderer al catalogo. Il renderer dipende dal catalogo, non il contrario: tiene il tassellatore, le pose dei petali, la sagoma calcolata, lo shader e i rig che non sono fiori (steli, brina, stelline, petali in volo).
- Una corona può avere colori suoi e comportarsi da petalo (`Fill::Painted`): foglie, sepali, la corona del narciso. Il vento le porta via con i petali.
- Le regole di leggibilità sono test del catalogo, su ogni stagione di ogni arena e su ogni prefisso dei posti da 2 a 6:
  - sagome tutte diverse, e al massimo una forma unica per stagione;
  - colori del posto (il corpo dei petali, `rig.palette.middle`) distanti almeno 14 in Oklab × 100 a colori normali, almeno 7 nelle simulazioni di protanopia, deuteranopia e tritanopia di Machado, Oliveira e Fernandes (2009), a severità piena, e almeno 6 di luminosità (la scala di grigi);
  - colore di ogni posto nella sua famiglia, misurata in Oklch;
  - ogni sfumatura scurisce dalla punta alla base; ogni rig sta nel limite di elementi del renderer e ha almeno un petalo per il vento.
- Il renderer disegna il fiore della stagione mostrata (`Background.season`): la scena continua a parlare di posti, e il presenter resta com'è. La luce della stagione viene dal catalogo.

## Conseguenze

- Un fiore nuovo, una stagione nuova o un'arena nuova sono dati: se rompono una regola di leggibilità, la CI lo dice.
- Il core e la partita di riferimento non cambiano: il catalogo è solo presentazione.
- Al cambio di stagione i fiori cambiavano di colpo; il passaggio animato è l'onda di vento dell'ADR 0018.
- Il catalogo è codice compilato, non un file da caricare: cambiare un fiore richiede una build, ma non servono formati, parser né controlli a runtime.
- L'arena la sceglie il giocatore nel menu, e la stagione mostrata la porta con sé: il renderer la riceve in `Background.season` (ADR 0022).
