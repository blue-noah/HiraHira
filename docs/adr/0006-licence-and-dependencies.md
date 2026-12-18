# 6. Licenza proprietaria e dipendenze

## Stato

Accettata

## Contesto

Il gioco ha una licenza proprietaria, almeno per ora, e punta a un binario piccolo e a un codice che controlliamo interamente.

## Decisione

- Licenza proprietaria, "all rights reserved" (`LICENSE`); i crate del workspace non si pubblicano.
- Il gioco dipende solo da `wgpu`, `winit` e `cpal`. Il core non ha dipendenze.
- Nel browser servono anche i ponti verso JavaScript, già dipendenze di wgpu e winit: `wasm-bindgen`, `wasm-bindgen-futures`, `web-time` e `web-sys`. `web-sys` serve per ricordare le impostazioni (ADR 0013) e per scaricare gli sfondi e farli decodificare al browser (ADR 0017), con le sole funzioni `Blob`, `ImageBitmap`, `Response`, `Storage` e `Window`.
- Strumenti di build e test possono usare altre librerie, anche fuori da Rust: `scripts/glyphs.py` usa fontTools per leggere il font (ADR 0021).
- Un font con la SIL Open Font License 1.1 può entrare nel gioco come dati generati nel codice, non come file letto a runtime: oggi EB Garamond, per il testo del menu (ADR 0021). La licenza sta accanto al font in `assets/fonts/` e accompagna il pacchetto web.
- Sono ammesse solo dipendenze con licenze permissive, controllate da `cargo deny` (`deny.toml`).

## Conseguenze

- Nessuna licenza copyleft può entrare nel binario. La OFL non lo è per il programma: chiede solo che il font resti con la sua licenza e non si venda da solo.
- Quel poco che le librerie di utilità darebbero al gioco lo scriviamo noi.
