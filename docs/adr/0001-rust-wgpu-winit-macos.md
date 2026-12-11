# 1. Rust, wgpu e winit; MVP solo su macOS

## Stato

Accettata

## Contesto

HiraHira deve arrivare su browser, App Store (iOS, iPadOS, macOS) e Steam, e in futuro su Amiga 1200 e MSX. Si sviluppa su Mac.

## Decisione

- Linguaggio Rust, toolchain fissata in `rust-toolchain.toml`.
- Disegno con `wgpu`, finestra e input con `winit`, uscita audio con `cpal`.
- L'MVP è un'app nativa per macOS; subito dopo il browser (ADR 0009). Le altre piattaforme arrivano dopo aver consolidato il gioco.

## Conseguenze

- La CI compila il binario su macOS; i crate senza dipendenze di sistema si verificano su Linux, più economico.
- Le differenze tra piattaforme restano negli adapter (ADR 0002): aggiungere una piattaforma non tocca le regole.
