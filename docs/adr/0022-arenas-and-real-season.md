# 22. Le arene, e la stagione con cui comincia la partita

## Stato

Accettata. Completa l'ADR 0011 e modifica gli ADR 0007, 0012, 0013, 0014 e 0017.

## Contesto

Un'arena è un luogo del mondo con le sue stagioni, da 2 a 6, e i suoi fiori (piano `seasonal-blossoms.md`, sezione 4). Fino a oggi il core aveva `Season`, con le quattro stagioni temperate, e la partita cominciava sempre in primavera. Il renderer conosceva i quattro dipinti per nome, i colori del rotolo stagione per stagione, e l'audio le quattro stagioni.

Per aggiungere un'arena servono tre cose:

- che un'arena con un numero di stagioni diverso da quattro non tocchi il core né la partita di riferimento;
- che un'arena nuova sia solo dati: catalogo e dipinti, senza cambiare renderer e audio;
- che la partita cominci nella stagione vera del luogo, il giorno in cui si gioca. Un 15 dicembre Kyoto è in inverno e Città del Capo in estate.

## Decisione

### `Season` esce dal core

- Il core conta solo le stagioni passate, `Game::seasons_passed()`. `Event::SeasonChanged` non dice più quale stagione comincia.
- La stagione che si vede la sceglie la presentazione: `hirahira_garden::Season`, un'arena e una delle sue stagioni. Quella mostrata è `inizio.after(passate)`, cioè `arena.seasons[(iniziale + passate) % numero]`.
- La sessione riceve la stagione iniziale da chi la crea. Né l'arena né la stagione iniziale entrano nelle regole o negli input: una partita resta "regole + seme + pulsanti" (ADR 0011), e la partita di riferimento è identica: 1840 punti, 455 coppie e 20 stagioni passate.

### L'arena nel catalogo

- `Arena` ha una chiave che non cambia (`japanese-garden`), il nome che mostra il menu (`Japan`), il punto sull'atlante (longitudine e latitudine, approssimate) e le sue stagioni, da 2 a 6.
- Ogni `SeasonSet` porta, oltre al nome, ai 6 fiori e alla luce:
  - `begins`, il mese in cui comincia nel luogo dell'arena;
  - `backdrop`: il nome del dipinto, senza estensione, e il suo colore medio;
  - `dress`: seta, luce, cordino, velo e motivo del rotolo (ADR 0016), che prima stavano nel renderer;
  - `sound`: il profilo sonoro della stagione (ADR 0014), che prima l'audio sceglieva dalla `Season` del core.
- Le particelle sono i petali dei fiori della stagione, come già oggi: non c'è un campo a parte. Neve, foglie o pioggia monsonica verranno con le arene che ne hanno bisogno.
- `ARENAS` è l'elenco delle arene. `Season::all()` le percorre tutte, arena dopo arena, e `Season::slot()` dà la posizione di una stagione in questo elenco: lì il renderer tiene il suo dipinto e la sua tinta.

### La stagione iniziale

- Ogni stagione dichiara il mese in cui comincia. In una data è in corso la stagione cominciata più di recente, anche l'anno prima. È una funzione pura: `Arena::season_on(date)`, e `Season::on(arena, date)`.
- L'alternativa era una regola fissa per emisfero: quattro stagioni meteorologiche, spostate di sei mesi a sud. Non basta:
  - un'arena tropicale ha due stagioni lunghe diversamente, per esempio secca da novembre e piovosa da maggio;
  - le 6 *ṛtu* indiane durano due mesi ciascuna;
  - un monsone ha tre stagioni.

  Con il mese dichiarato tutte queste sono dati. Un'arena australe dichiara semplicemente altri mesi, quindi l'emisfero non serve come campo a parte.
- La data viene dall'orologio della piattaforma, in un adapter dell'app: `SystemTime` su macOS, `web_time::SystemTime` nel browser. `Date::from_unix_seconds` la converte, senza dipendenze, con l'algoritmo `civil_from_days` di Howard Hinnant.
- La data è in tempo universale: nelle ore a cavallo di un mese la stagione può essere quella del giorno prima o dopo. Per un gioco va bene, e non serve il fuso orario.
- Anche la partita nuova che comincia uscendo dal menu parte dalla stagione vera di oggi.

### I dipinti di ogni arena

- macOS (ADR 0007): uno script di build del renderer, `build.rs`, include nel programma ogni `assets/build/*.qoi`. Un dipinto si cerca con il nome che gli dà il catalogo. Un test controlla che per ogni stagione di ogni arena ci siano il QOI e il WebP.
- Lo strumento `hirahira-assets` prepara i dipinti delle stagioni del catalogo, e `scripts/build-web-backgrounds.sh` tutti quelli in `assets/art/backgrounds`.
- Browser (ADR 0017): `scripts/build-web.sh` pubblica tutti i WebP di `assets/build/web`. Il gioco scarica i dipinti dell'arena in cui comincia, nell'ordine in cui il giocatore li incontra. Quando si sceglie un'arena nuova nel menu, scarica i suoi.

### Il menu

- Il menu ha una riga **Garden** tra Pace e Ambience, con il nome dell'arena come valore. Sotto c'è un atlante a punti: i continenti sono una trama di puntini d'inchiostro tenue, in celle di 5 gradi disegnate a mano, senza bandiere né confini. Ogni arena è un punto d'inchiostro, e quella scelta si fa fiorellino del colore del cordino, come il segno della riga scelta (ADR 0016).
- Le frecce sinistra e destra vanno all'arena più vicina a ovest o a est, senza fare il giro del mondo. Toccare o cliccare un punto sceglie la sua arena. Invio non fa niente. Cambiare arena, come cambiare le regole, fa cominciare una partita nuova all'uscita dal menu.
- La riga e l'atlante ci sono solo con più di un'arena. Con una sola il menu è identico a prima, pixel per pixel. `Sheet` dice quali righe ci sono e dove stanno.
- L'arena si salva nelle impostazioni (ADR 0013) con la sua chiave: `arena = "japanese-garden"`. Una chiave sconosciuta riporta al giardino giapponese.

## Conseguenze

- Un'arena nuova si aggiunge così: le sue stagioni e la voce in `ARENAS` nel catalogo, e un dipinto per stagione in `assets/art/backgrounds`, in QOI e in WebP con gli strumenti di sempre. Renderer, audio e app non cambiano. I test del catalogo controllano le regole di leggibilità, i mesi, i colori del rotolo e i dipinti.
- I profili sonori restano quattro, quelli temperati dell'ADR 0014. Un'arena con stagioni diverse sceglie il più vicino per ciascuna, finché non ne avrà di suoi.
- Con la stagione reale, i sonagli dell'inverno suonano anche nel dicembre vero, se si gioca nel giardino giapponese: l'ADR 0014 li voleva legati alla stagione del gioco, non al calendario. Ora le due coincidono all'inizio della partita.
- Il menu e la riga Garden sono provati con un catalogo di prova di due arene, nei test e nell'esempio `menu`. Il catalogo vero ne ha ancora una.
