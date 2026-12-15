# 11. Il core conosce posti, non fiori

## Stato

Accettata.

## Contesto

I fiori che cadono devono essere di stagione e, più avanti, dipendere dall'arena: ogni stagione di ogni luogo ha il suo set di fiori, da 2 a 6 secondo la difficoltà (piano `fiori-di-stagione.md`). Fino a oggi il core conosceva cinque fiori con il nome (sakura, camelia, glicine, forsizia, giada). Legare le regole a quei nomi avrebbe portato stagioni e arene dentro il core deterministico.

## Decisione

- Il core conosce sei **posti** senza nome, `Variety::First`…`Variety::Sixth`, nell'ordine in cui entrano in gioco. Con N tipi in gioco si usano i primi N posti, come già faceva `Varieties`.
- Quale fiore occupa un posto, di che colore è e com'è fatto lo decide la presentazione, in base alla stagione mostrata e all'arena. Arena e stagione mostrata non entrano mai nelle regole né negli input: una partita resta "regole + seme + pulsanti".
- `Rules::validate` accetta fino a 6 tipi.
- Il linguaggio dei campi nei test usa lettere neutre, da `a` a `f`.
- Ogni posto conserva l'indice del fiore che lo occupava: con le regole di oggi la partita di riferimento è identica, e il disegno associa ai primi cinque posti i fiori di oggi. Il sesto posto, che con le regole predefinite non entra in gioco, fino al catalogo è una camelia bianca.

## Conseguenze

- Il catalogo `hirahira_garden` (ADR 0012) potrà dare a ogni posto il suo fiore in ogni stagione e arena senza toccare il core.
- Le impostazioni potranno scegliere da 2 a 6 fiori (ADR 0013).
- Anche `Season` è uscita dal core (ADR 0022): il core conta le stagioni passate, e la presentazione sceglie quale mostrare, dall'arena e dalla stagione iniziale.
