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
  - avvio del disegno e del ciclo degli eventi;
  - impostazioni (ADR 0013) e sfondi: inclusi su macOS, scaricati a parte nel browser (ADR 0017).
- Il disegno è asincrono (`Renderer::new` è `async`): nel browser la GPU risponde più tardi e il disegno arriva al ciclo degli eventi come evento utente; su macOS si aspetta con `block_on`.
- wgpu usa WebGPU quando il browser offre davvero una GPU, altrimenti WebGL 2.
- L'audio passa da Web Audio (cpal) e parte al primo tasto premuto, o quando il primo dito si alza (ADR 0019), come richiedono i browser.
- Sul web servono `wasm-bindgen`, `wasm-bindgen-futures` e `web-time`. winit, wgpu e cpal li usano già.
- `scripts/build-web.sh` compila con il profilo `web` e prepara `web/dist` con `index.html`, `_headers` e gli sfondi in `backgrounds/`. Il pacchetto si scarica a ogni visita, quindi si ottimizza per il peso:
  - il profilo `web` usa `opt-level = "z"`, con LTO completa, una sola unità di compilazione e `panic = "abort"`, ma senza strip, che toglierebbe le sezioni lette da wasm-bindgen;
  - dopo wasm-bindgen, `wasm-opt -Oz` di binaryen riduce il codice e toglie la sezione dei nomi. In locale è facoltativo, con un avviso se manca; in CI è obbligatorio (`HIRAHIRA_WASM_OPT=required`) e si installa dalla release ufficiale con la somma SHA-256;
  - le funzionalità di wgpu sono già le minime: WebGPU e WebGL 2 servono entrambe, e il fallback ha bisogno di naga per tradurre il WGSL in GLSL.

## Conseguenze

- Una sola base di codice per macOS e browser.
- Il wasm pesa circa 2,1 MB: 0,85 MB con gzip, 0,67 MB con brotli. Con gli sfondi inclusi pesava 9,1 MB, 6,9 MB e 6,3 MB; prima di queste ottimizzazioni 11,4 MB, 7,4 MB e 6,5 MB.
- Il codice pesa 2,1 MB, per metà naga e wgpu-core. Gli sfondi non sono più nel wasm (ADR 0017): il primo caricamento, con il primo sfondo, pesa 0,85 MB con brotli.
- Con `opt-level = "z"` la build da zero del profilo `web` è più veloce. La fluidità dei fotogrammi nel browser resta da verificare giocando.
- La CI controlla clippy per wasm e prepara il pacchetto a ogni PR.
