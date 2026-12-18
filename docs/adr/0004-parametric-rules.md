# 4. Regole parametriche

## Stato

Accettata

## Contesto

Molte regole non sono ancora decise (punteggio, ritmo delle stagioni, curva della velocità, brina in singolo) e potranno dipendere dal livello di difficoltà scelto dal giocatore.

## Decisione

- Ogni regola numerica sta in `Rules`: grandezza dei gruppi, tipi di fiore (iniziali, massimi, ogni quante stagioni se ne aggiunge uno), velocità, durate delle fasi, ripetizione degli spostamenti, stagioni, brina, tabelle del punteggio.
- `Rules::default()` è la partita rilassata dell'MVP; `Game::new` rifiuta regole incoerenti con un `RulesError`.
- Il punteggio di una raffica è fiori × punti per fiore × moltiplicatore, dove il moltiplicatore somma i bonus di catena, di gruppo e di varietà ed è almeno 1.

## Conseguenze

- Livelli di difficoltà e partite di prova sono solo valori diversi di `Rules`.
- Cambiare i valori di default cambia la partita di riferimento (ADR 0003).
