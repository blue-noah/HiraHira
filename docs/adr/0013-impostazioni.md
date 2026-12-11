# 13. Impostazioni e salvataggio

## Stato

Accettata.

## Contesto

Il giocatore deve poter scegliere la difficoltà, e le sue scelte devono restare tra una partita e l'altra, su macOS e nel browser (piano `fiori-di-stagione.md`). Le regole della partita sono parametriche (ADR 0004) e il core non deve sapere da dove vengono.

## Decisione

- La difficoltà ha due impostazioni indipendenti:
  - **fiori in gioco**, da 2 a 6: `Varieties { initial: N, max: N, add_one_every_seasons: 0 }`, quindi il numero resta lo stesso per tutta la partita;
  - **velocità**, `Pace`, 5 livelli dalla brezza alla tempesta. Ogni livello è un preset di `Speed` e il terzo è la velocità di prima.

  Le 25 combinazioni producono regole valide, e un test lo verifica.
- Le impostazioni ricordano anche il suono e i suoni d'ambiente (ADR 0014).
- `Settings` vive in `hirahira_game` e produce le `Rules`. La porta `SettingsStore` (`load`, `save`) ha un adapter per piattaforma nell'app:
  - su macOS un file in `~/Library/Application Support/HiraHira/settings.toml`;
  - nel browser il `localStorage` della pagina.
- Il formato è TOML. Senza dipendenze (ADR 0006) scriviamo e leggiamo solo il sottoinsieme che serve: un commento, `version = 1`, chiavi semplici con numeri e `true`/`false`. Una chiave sconosciuta o un valore fuori dai limiti lascia il valore predefinito, un'altra versione si ignora: un file rovinato non impedisce mai di giocare.
- Nel browser `web-sys` diventa una dipendenza diretta, con le sole funzioni `Storage` e `Window`. Era già tra le dipendenze di wgpu e winit.
- Finché non c'è il menu senza testo, le impostazioni si cambiano con tasti provvisori:
  - da 2 a 6 per i fiori;
  - V per la velocità;
  - M per il suono;
  - N per l'ambiente.

  Se cambiano le regole comincia una partita nuova.

## Conseguenze

- Il punteggio per ora non dipende dalla difficoltà. Prima di confrontare punteggi tra giocatori servirà un moltiplicatore.
- Con le impostazioni predefinite i fiori in gioco sono 4 per tutta la partita. Prima erano 4 e diventavano 5 dalla seconda stagione. `Rules::default()` non cambia, quindi la partita di riferimento del core resta identica.
