# 2. Clean architecture a strati

## Stato

Accettata

## Contesto

Clean architecture e clean code sono requisiti di base del progetto. Le regole devono restare testabili senza finestra, GPU o audio, e riscrivibili per altre macchine.

## Decisione

Il workspace è diviso in crate, con le dipendenze che puntano solo verso il centro:

| Crate | Ruolo |
| --- | --- |
| `hirahira_core` | dominio: regole, campo, coppie, catene, punteggio, stagioni |
| `hirahira_game` | applicazione: sessione, scena e animazioni, sintesi audio, porte (trait) |
| adapter | implementano le porte: `wgpu`, `winit`, `cpal` |
| `hirahira` | binario, composition root: crea gli adapter e li collega |

Nel codice: tipi dedicati al posto dei numeri nudi (`Column`, `Row`, `Blossom`), funzioni piccole, niente stato globale, nel core nessun `panic` a runtime.

## Conseguenze

- Una regola nuova nasce sempre nel core, con i suoi test.
- Gli adapter restano sottili: una decisione di gioco in un adapter è un difetto.
- I crate vengono creati quando servono; oggi esiste solo `hirahira_core`.
