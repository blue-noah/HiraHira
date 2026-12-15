# Le correzioni del backend m68k di LLVM

Sette correzioni locali al backend m68k di LLVM. Le prime quattro sono state trovate con la prova di Rust del piano `docs/plans/porting-amiga.md`, sezione 8: con queste il core compilato per il 68030 gioca in Copperline la stessa partita del Mac. La quinta, la sesta e la settima sono venute fuori nel gioco, `amiga/hirahira-amiga`. Come deciso dall'utente, non vanno proposte a LLVM né a Rust: restano qui.

## La base

- **Rust:** `nightly-2026-12-14`, cioè rustc 1.102.0-nightly (a27f10be2 2026-12-13), lo stesso di `amiga/rust-probe/rust-toolchain.toml`.
- **LLVM:** 23.1.7, quello del nightly: il commit `bd7951a39a64ff0079af1bdbe48711edb39b059f` di `rust-lang/llvm-project`, ramo `rustc/23.1-2026-07-22`.

Quando si aggiorna il nightly, si cerca il commit nuovo (`rustc +nightly-... -vV` dà la versione di LLVM, il sottomodulo `src/llvm-project` di `rust-lang/rust` dà il commit) e si riapplicano le patch.

## Le patch

| Patch | Errore | Prova nuova |
| --- | --- | --- |
| `0001` | Una copia tra registri finisce tra il confronto e il salto: la `move` verso un registro dati scrive N e Z, e il salto legge i flag sbagliati. COPY non dichiara di scrivere CCR, quindi ogni passo dopo l'allocazione dei registri può metterla lì | `copy-preserves-ccr.mir`, `Control/copy-between-compare-and-branch.ll`; corrette le attese di `Atomics/rmw.ll`, che contenevano lo stesso errore |
| `0002` | `0xFFFF` caricato in un registro indirizzi con `movea.w`, che estende il segno | `Data/load-imm.ll` |
| `0003` | `divu.l` e `divs.l` codificati con Dr = 0: con il quoziente fuori da d0, la CPU scrive il resto in d0. Il testo assembler è giusto, l'oggetto no | `MC/M68k/Arith/Classes/MxDiMu.s` |
| `0004` | L'indirizzo di un oggetto sulla pila più un registro diventa l'indirizzo dell'oggetto: l'indice si perde. Colpiva `memcpy` di compiler-builtins con sorgenti non allineate | `Data/frame-index-plus-register.ll` |
| `0005` | `(select (x == 0), y, -1)` diventa un OR con una maschera presa dal riporto di `cmp x, 1`, e la maschera era fatta con `subx d,d`. SUBX legge X, ma CMP e TST non lo scrivono: la maschera veniva dal riporto lasciato da un'addizione di prima. Colpiva `u32::try_from(u64).unwrap_or(u32::MAX)` nel gioco. Ora è `scs` più `ext`, che leggono C | `Control/setcc-carry-after-cmp.ll` |
| `0006` | Il passo che unisce le MOVEM sulla pila metteva un registro nello slot sotto la catena se era più basso del più alto della catena, non di tutti: con d2 a 4(sp) e d6 a 8(sp), d5 a 0(sp) diventava `movem.l %d2/%d5-%d6,(0,%sp)`, che scrive d2 a 0 e d5 a 4. Nel gioco la base di intuition.library si ricaricava dallo slot di un altro valore | due casi nuovi in `CollapseMOVEM.mir` |
| `0007` | Una `store` i32 di un caricamento i16 esteso con zeri diventava una `move.l` da memoria a memoria: i pattern MOVE mm accettano qualunque caricamento non indicizzato, e `isSafeStoreLoad` guardava solo le catene. La `move.l` legge i due byte dopo l'i16 e, big-endian, mette l'i16 nella metà alta. Nel gioco l'angolo della coppia, 256 in una tavola di i16, tornava 0x01000000: il fiore che gira restava fuori colonna mentre la coppia scendeva. Ora la piega si rifiuta se il caricamento estende | `Data/store-of-extending-load.ll` |

La 0001 salva CCR sulla pila intorno alla copia, con `move.w %ccr,-(%sp)` e `move.w (%sp)+,%ccr`, solo se CCR è vivo dopo la copia e la destinazione è un registro dati. È la correzione più semplice che sia giusta in ogni caso: far dichiarare a COPY la scrittura di CCR toccherebbe tutto il codegen, e spostare la copia non è sempre possibile. Costa 2 istruzioni dove serve, cioè di rado.

Ogni prova nuova fallisce con l'LLVM del nightly e passa con le patch. Con le patch passano tutte le 177 prove del backend (`CodeGen/M68k`, `MC/M68k`, `MC/Disassembler/M68k`), le nuove comprese.

Un errore visto e non corretto: `and.l #65535, %aN`, che non esiste (ANDI non va sui registri indirizzi) e l'encoder trasforma in silenzio in un AND sul registro dati con lo stesso numero. Compare solo in funzioni di compiler-builtins per `f16` e numeri complessi, che non entrano nella prova.

Un altro dello stesso tipo, visto il 15 dicembre 2026 in una sonda di misura: `ext.l %a0`, che non esiste (EXT va solo sui registri dati) e diventa `ext.l %d0`, per un i16 esteso con il segno finito in un registro indirizzi. Nel gioco senza sonde non compare: lo si controlla cercando nell'assembly `ext`, `and`, `or`, `eor`, `not` e `neg` con un registro indirizzi come destinazione.

Un altro, visto il 15 dicembre 2026 nel gioco e non corretto: con il modello di codice piccolo, quello di rustc, la selezione delle istruzioni si ferma con `Cannot select: store` su una somma in memoria a un indirizzo relativo al PC, `x[1] += y` con `x` statico. Il 68000 non scrive mai a un indirizzo relativo al PC, e il backend prova a unire il caricamento, la somma e la scrittura in un `add.l` verso la memoria. Si ferma rustc, non `llc`, che usa il modello grande e passa dal registro indirizzi. Il caso minimo:

```llvm
@total = internal global [4 x i32] zeroinitializer, align 2

define void @bump(i32 %x) {
  %p = getelementptr inbounds i8, ptr @total, i32 4
  %v = load i32, ptr %p, align 2
  %s = add i32 %v, %x
  store i32 %s, ptr %p, align 2
  ret void
}
```

`llc -mtriple=m68k -mcpu=M68030 -relocation-model=static -code-model=small` si ferma; con `-code-model=large` dà `move.l #total,%a0` e `add.l`/`move.l` con `(4,%a0)`. Il gioco non ha statici che si sommano così; nelle sonde di misura si aggira passando l'indirizzo per `core::hint::black_box`. Visto ancora il 15 dicembre 2026, compilando per il 68020: basta una scrittura semplice, `x[8] = y`, cioè `store i32 %y, ptr getelementptr inbounds (i8, ptr @x, i32 32)`. Il caricamento dallo stesso indirizzo diventa `move.l (x+32,%pc)`, la scrittura non trova un pattern; all'indirizzo `x` senza scostamento il backend passa da un registro indirizzi e funziona. Il 68000 e il 68020 si comportano allo stesso modo. Una patch dovrebbe vietare la forma relativa al PC come destinazione nei pattern che leggono e scrivono la memoria; servirebbe anche a rustc, che queste patch non toccano.

## Come si costruisce llc

```sh
amiga/llvm-patches/build-llc.sh          # solo llc
amiga/llvm-patches/build-llc.sh check    # anche gli strumenti delle prove, e le prove del backend
```

Lo script scarica il commit con `git fetch --depth 1`, applica le patch con `git apply`, configura con cmake e compila con ninja in `~/.cache/hirahira/llvm-m68k`, oppure in `LLVM_M68K`. Servono git, cmake, ninja e un compilatore C++; sul Mac `brew install cmake ninja`.

La configurazione: Release con le asserzioni, solo il target sperimentale M68k (`-DLLVM_TARGETS_TO_BUILD= -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=M68k`), senza benchmark, esempi, documentazione, zstd, libxml2 e binding.

Poi, nella cartella `amiga/`:

```sh
make rust-probe-patched                    # opt-level 2, come Cargo.toml
make rust-probe-patched RUST_OPT_LEVEL=z   # oppure s, 1, 3
make rust-probe-patched LLC=/percorso/llc  # un altro llc
```

rustc non va ricompilato. Il target compila con `-C save-temps`, che lascia il bitcode del modulo dopo la LTO e quello di compiler_builtins; il nostro llc lo compila con le opzioni che rustc dà al suo LLVM (`-O2 -mcpu=M68030 -relocation-model=static -function-sections -data-sections -trap-unreachable -no-trap-after-noreturn`). Con l'llc originale questa catena dà lo stesso codice di rustc, funzione per funzione, e la stessa impronta sbagliata `367c0065`.

## Tempi e spazio

Misurati su un Mac con Apple M4, 10 core, 15 dicembre 2026:

| Cosa | Tempo | Spazio |
| --- | --- | --- |
| `git fetch --depth 1` del commit | circa 1 minuto e mezzo | 2,8 GB di sorgenti |
| cmake | 18 secondi | |
| llc e gli strumenti delle prove | 6 minuti e 53 secondi, circa 57 minuti di CPU | 771 MB di build; llc pesa 83 MB |
| `build-llc.sh check` da zero, download compreso | 11 minuti e 50 secondi, circa 78 minuti di CPU | 2,8 GB di sorgenti e 693 MB di build |
| llc dopo una modifica al backend | circa 5 secondi | |
| le 175 prove del backend | meno di 1 secondo | |
| `make rust-probe-patched` | circa 10 secondi | |

Tutto resta fuori dal repository, in `~/.cache`.

## In CI

Oggi no: llc non entra nella CI. Due modi possibili, con costi stimati e non misurati:

- **Un'immagine con llc già compilato.** Un job a parte, lanciato solo quando cambiano le patch, compila llc e pubblica un'immagine nel registro di GitHub; il job `amiga` la usa per `make rust-probe-patched`. Su un runner standard da 2 core la compilazione dura probabilmente da 1 a 2 ore. llc pesa 83 MB, circa 25 MB compresso.
- **La cache di Actions.** Il job compila llc solo se manca nella cache, con la chiave fatta dal commit e dalle patch. Stesso tempo la prima volta, poi pochi secondi per scaricarlo.

Il repository è privato, quindi i minuti di Actions si pagano oltre la quota del piano. Una compilazione di llc a ogni cambio delle patch resta poca cosa; a ogni push no, ed è per questo che serve l'immagine o la cache.
