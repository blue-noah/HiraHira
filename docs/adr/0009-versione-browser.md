# 9. Versione per browser in WebAssembly

## Stato

Accettata

## Contesto

Dopo macOS il gioco deve girare nel browser, senza installare niente.

## Decisione

- La stessa app (crate `hirahira`) compila per `wasm32-unknown-unknown`. Le differenze tra piattaforme stanno solo in `platform.rs`:
  - orologio;
  - seme;
  - attributi della finestra: nel browser un canvas aggiunto alla pagina, che riceve i tasti senza far scorrere la pagina;
  - avvio del disegno e del ciclo degli eventi.
- Il disegno è asincrono (`Renderer::new` è `async`): nel browser la GPU risponde più tardi e il disegno arriva al ciclo degli eventi come evento utente; su macOS si aspetta con `block_on`.
- wgpu usa WebGPU quando il browser offre davvero una GPU, altrimenti WebGL 2.
- L'audio passa da Web Audio (cpal) e parte al primo tasto premuto, come richiedono i browser.
- Sul web servono `wasm-bindgen`, `wasm-bindgen-futures` e `web-time`. winit, wgpu e cpal li usano già.
- `scripts/build-web.sh` compila con il profilo `web` (release senza strip, che toglierebbe le sezioni lette da wasm-bindgen) e prepara `web/dist` con `index.html`.

## Conseguenze

- Una sola base di codice per macOS e browser.
- Il pacchetto pesa circa 12 MB, 8,4 MB compresso, quasi tutto immagini. Gli atlanti caricati a richiesta e gli SVG della fase 2 lo ridurranno.
- La CI controlla clippy per wasm e prepara il pacchetto a ogni PR.
