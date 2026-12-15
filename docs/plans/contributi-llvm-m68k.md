# Contributi al backend m68k di LLVM

Gli errori del backend m68k di LLVM trovati portando HiraHira sull'Amiga 1200 (ADR 0024, `docs/plans/porting-amiga.md`). Li vogliamo proporre a LLVM in futuro.

**Per ora non si apre nessuna segnalazione e nessuna PR**, né verso LLVM né verso Rust: è una decisione dell'utente, che resta valida finché non dice di procedere.

I dettagli tecnici, i casi minimi e il modo di costruire `llc` sono in `amiga/llvm-patches/README.md`. Questo file tiene l'elenco e lo stato del contributo.

## La base

- **LLVM:** 23.1.7, quello di Rust `nightly-2026-12-14`.
- **Fork:** `rust-lang/llvm-project`, commit `bd7951a39a64ff0079af1bdbe48711edb39b059f`.
- **Target:** `m68k-unknown-none-elf`, `-mcpu=M68030`.
- **Come li abbiamo trovati:** tutti con l'impronta della partita di riferimento. Sul Mac vale `8007f19c`, e sull'Amiga deve dare la stessa.

## Corretti da noi, con patch e prova lit

| # | Patch | Parte del backend | Errore | Prova lit | Trovato da |
| --- | --- | --- | --- | --- | --- |
| 1 | `0001-M68k-Keep-CCR-live-across-register-copies.patch` | `M68kInstrInfo::copyPhysReg` | Una `move` verso un registro dati finisce fra il confronto e il salto e riscrive N e Z. COPY non dichiara di scrivere CCR | `copy-preserves-ccr.mir`, `Control/copy-between-compare-and-branch.ll`; attese di `Atomics/rmw.ll` corrette | `checked_add_signed` nella geometria del campo |
| 2 | `0002-M68k-Load-0x8000-0xFFFF-into-address-registers-in-fu.patch` | selezione delle costanti | `0xFFFF` va in un registro indirizzi con `movea.w`, che estende il segno a `0xFFFFFFFF` | `Data/load-imm.ll` | lo stesso caso |
| 3 | `0003-M68k-Encode-DIVS.L-and-DIVU.L-with-Dr-equal-to-Dq.patch` | encoder MC | `divu.l` e `divs.l` codificati con Dr = 0 invece di Dq: il resto finisce in d0. Il testo assembler è giusto, l'oggetto no. Anche il disassembler ignora Dr, e non è corretto | `MC/M68k/Arith/Classes/MxDiMu.s` | impronta della partita |
| 4 | `0004-M68k-Keep-the-index-beside-a-frame-index-in-addresse.patch` | `matchADD` in `M68kISelDAGToDAG.cpp` | Un oggetto sulla pila più un registro diventa solo l'oggetto: l'indice si perde | `Data/frame-index-plus-register.ll` | `memcpy` di compiler-builtins, generatore casuale |
| 5 | `0005-M68k-Read-the-carry-with-scs-not-subx-for-SETCC_CARR.patch` | `SETCC_CARRY` | La maschera dal riporto è fatta con `subx d,d`, che legge X, ma CMP e TST non scrivono X. Ora `scs` più `ext` | `Control/setcc-carry-after-cmp.ll` | `u32::try_from(u64).unwrap_or(u32::MAX)` |
| 6 | `0006-M68k-Collapse-a-MOVEM-downwards-only-below-every-reg.patch` | passo CollapseMOVEM | Un registro va sotto la catena se è più basso del più alto, invece che di tutti: i valori salvati si scambiano | due casi in `CollapseMOVEM.mir` | base di intuition.library sbagliata, salto a 0-612 |
| 7 | `0007-M68k-Do-not-fold-an-extending-load-into-a-memory-mov.patch` | `isSafeStoreLoad`, pattern MOVE mm | Una `store` i32 di un i16 esteso diventa una `move.l` da memoria a memoria: legge 2 byte di troppo e, big-endian, mette l'i16 nella metà alta | `Data/store-of-extending-load.ll` | coppia fuori colonna: l'angolo 256 diventa 0x01000000 |

Con le sette patch passano tutte le 177 prove del backend (`CodeGen/M68k`, `MC/M68k`, `MC/Disassembler/M68k`).

## Trovati e non corretti

| # | Errore | Dove compare | Idea per la correzione |
| --- | --- | --- | --- |
| 8 | `and.l #imm, %aN`: ANDI non esiste sui registri indirizzi, e l'encoder lo trasforma in silenzio in un AND su `%dN` | funzioni `f16` e numeri complessi di compiler-builtins | escludere i registri indirizzi dai pattern logici con immediato, o passare da un registro dati |
| 9 | `ext.l %a0`: EXT esiste solo sui registri dati, e diventa `ext.l %d0` | un i16 esteso con il segno finito in un registro indirizzi, solo in codice di debug | stessa famiglia della 8: classi di registro troppo larghe nei pattern |
| 10 | `Cannot select: store` per una somma in memoria a un indirizzo relativo al PC (`x[1] += y`, con `x` statico), con il modello di codice piccolo di rustc; basta anche una scrittura semplice, `x[8] = y` (15 dicembre 2026, 68020) | sonde di misura; si aggira con `black_box` | vietare la forma relativa al PC come destinazione nei pattern che leggono e scrivono la memoria |

Gli errori 8 e 9 sono istruzioni che non esistono e che l'encoder accetta comunque. Conviene proporre anche un controllo nell'encoder che rifiuti un registro indirizzi dove l'istruzione vuole un registro dati: avrebbe trovato tutti e due subito.

Per cercarli nel nostro codice: nell'assembly finale, `ext`, `and`, `or`, `eor`, `not` e `neg` con un registro indirizzi come destinazione.

## Prima di contribuire

1. Rifare le patch sull'LLVM principale del momento, non sul fork di Rust, e controllare se qualcuno le ha già corrette.
2. Una PR per errore, ognuna con la sua prova lit, che deve fallire prima e passare dopo.
3. Per 8, 9 e 10 scrivere prima il caso minimo in IR e la correzione.
4. Controllare le regole di contributo di LLVM: revisori del backend M68k, formato dei messaggi, eventuale uso di strumenti di intelligenza artificiale.
5. Quando le correzioni arrivano in un nightly di Rust, togliere le nostre patch una alla volta, controllando sempre l'impronta della partita di riferimento.
