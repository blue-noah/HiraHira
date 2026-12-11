# 3. Core deterministico, senza std e senza allocazioni

## Stato

Accettata

## Contesto

Il multiplayer trasmetterà solo gli input, le partite registrate devono diventare test, e le regole vanno riscritte su Amiga 1200 e MSX e verificate contro l'originale.

## Decisione

- `hirahira_core` è `no_std`, non alloca e non usa numeri in virgola mobile: solo interi e strutture a capacità fissa.
- La partita avanza a tick fissi (60 al secondo) con `Game::step(Buttons) -> &Events`. L'unico input sono i pulsanti tenuti premuti nel tick (`Buttons`, un byte); ripetizione degli spostamenti e pressioni si calcolano nel core.
- Il caso viene da un xorshift a 32 bit con seme, scritto da noi.
- L'esito esce come eventi (`PairLocked`, `Cleared`, `SeasonChanged`…) e come stato leggibile (campo, fase, avanzamento del passo per animare).

## Conseguenze

- Stesse regole, seme e pulsanti danno la stessa partita su ogni macchina: un test rigioca 20 000 tick e confronta il risultato con quello di riferimento.
- Un port si verifica rigiocando le stesse sequenze di pulsanti.
- Se la partita di riferimento cambia, è cambiata una regola: la PR lo deve spiegare.
