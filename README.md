# HiraHira

An arcade falling-block puzzle game with matching blossoms and chain combos.

Il design è nel documento di design; le decisioni architetturali in [`docs/adr`](docs/adr/README.md).

## Struttura

| Percorso | Contenuto |
| --- | --- |
| `crates/hirahira_core` | le regole: deterministiche, `no_std`, senza dipendenze né allocazioni |
| `crates/hirahira_game` | l'applicazione: sessione a 60 tick al secondo, scena e animazioni |
| `assets/art` | sprite e sfondi sorgente, con il brief per rigenerarli |
| `docs/adr` | decisioni architetturali |

## Comandi

```sh
cargo test                                   # test
cargo llvm-cov --workspace                   # copertura (soglia: 100%)
cargo mutants --package hirahira_core        # mutation testing del core
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

## License

Proprietary. All rights reserved. See [LICENSE](LICENSE).
