# 13. Impostazioni e salvataggio

## Stato

Accettata.

## Contesto

Il giocatore deve poter scegliere la difficoltà, e le sue scelte devono restare tra una partita e l'altra, su macOS e nel browser (piano `seasonal-blossoms.md`). Le regole della partita sono parametriche (ADR 0004) e il core non deve sapere da dove vengono.

## Decisione

- La difficoltà ha due impostazioni indipendenti:
  - **fiori in gioco**, da 2 a 6: `Varieties { initial: N, max: N, add_one_every_seasons: 0 }`, quindi il numero resta lo stesso per tutta la partita;
  - **velocità**, `Pace`, 5 livelli dalla brezza alla tempesta. Ogni livello è un preset di `Speed` e il terzo è la velocità di prima.

  Le 25 combinazioni producono regole valide, e un test lo verifica.
- Le impostazioni ricordano anche il suono, i suoni d'ambiente (ADR 0014) e l'arena (ADR 0022).
- `Settings` vive in `hirahira_game` e produce le `Rules`. La porta `SettingsStore` (`load`, `save`) ha un adapter per piattaforma nell'app:
  - su macOS un file in `~/Library/Application Support/HiraHira/settings.toml`;
  - nel browser il `localStorage` della pagina.
- Il formato è TOML. Senza dipendenze (ADR 0006) scriviamo e leggiamo solo il sottoinsieme che serve: un commento, `version = 1`, chiavi semplici con numeri, `true`/`false` e, per l'arena, la sua chiave tra virgolette (`arena = "japanese-garden"`). Una chiave sconosciuta o un valore fuori dai limiti lascia il valore predefinito, un'altra versione si ignora: un file rovinato non impedisce mai di giocare.
- Nel browser `web-sys` diventa una dipendenza diretta, con le sole funzioni `Storage` e `Window`. Era già tra le dipendenze di wgpu e winit.
- Le impostazioni si cambiano nel menu (piano `seasonal-blossoms.md`, sezione 6), che compare all'avvio e si apre con Esc durante la partita, mettendola in pausa:
  - le righe sono Blossoms, Pace, Ambience, Sound e Play, e Garden tra Pace e Ambience quando le arene sono più di una (ADR 0022), ognuna con il nome e il valore scritti in inglese e un'immagine sotto (ADR 0021); su e giù scelgono la riga, sinistra e destra cambiano il valore, invio o spazio su Play avviano e sull'ambiente o sul suono li accendono o li spengono, Esc torna alla partita;
  - con il mouse il passaggio sceglie la riga e il clic fa ciò che fa un tocco; su uno schermo touch si toccano i segni ‹ ›, il valore o l'immagine della scelta, e un tocco lungo apre il menu durante la partita (ADR 0020);
  - ogni scelta si salva subito con `SettingsStore`;
  - all'uscita, se le scelte hanno cambiato le regole o l'arena comincia una partita nuova, altrimenti la partita riprende.
- Restano due scorciatoie: M accende e spegne il suono, anche nel menu, dove cambia anche la riga Sound; P mette in pausa. I tasti provvisori di prima (da 2 a 6, V, N) non ci sono più.
- Lo stato del menu (riga scelta, valori, transizioni) è il modulo `menu` di `hirahira_game`: è puro, coperto dai test, e dice cosa disegnare (`MenuView`). L'app lo collega alla tastiera, al mouse, ai tocchi e al salvataggio; il renderer lo appende come un secondo rotolo davanti alla partita (ADR 0016).

## Conseguenze

- Il punteggio per ora non dipende dalla difficoltà. Prima di confrontare punteggi tra giocatori servirà un moltiplicatore.
- Con le impostazioni predefinite i fiori in gioco sono 4 per tutta la partita. Prima erano 4 e diventavano 5 dalla seconda stagione. `Rules::default()` non cambia, quindi la partita di riferimento del core resta identica.
