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
- `scripts/build-web.sh` compila con il profilo `web` e prepara `web/dist` con `index.html`. Il pacchetto si scarica a ogni visita, quindi si ottimizza per il peso:
  - il profilo `web` usa `opt-level = "z"`, con LTO completa, una sola unità di compilazione e `panic = "abort"`, ma senza strip, che toglierebbe le sezioni lette da wasm-bindgen;
  - dopo wasm-bindgen, `wasm-opt -Oz` di binaryen riduce il codice e toglie la sezione dei nomi. In locale è facoltativo, con un avviso se manca; in CI è obbligatorio (`HIRAHIRA_WASM_OPT=required`) e si installa dalla release ufficiale con la somma SHA-256;
  - le funzionalità di wgpu sono già le minime: WebGPU e WebGL 2 servono entrambe, e il fallback ha bisogno di naga per tradurre il WGSL in GLSL.

## Conseguenze

- Una sola base di codice per macOS e browser.
- Il wasm pesa circa 9 MB: 6,9 MB con gzip, 6,3 MB con brotli. Prima di queste ottimizzazioni pesava 11,4 MB, 7,4 MB e 6,5 MB.
- Quasi tutto il peso che resta sono i quattro sfondi QOI inclusi nel binario: 7 MB, 5,6 MB con brotli. Il codice pesa 1,7 MB, per metà naga e wgpu-core.
- Con `opt-level = "z"` la build da zero del profilo `web` è più veloce. La decodifica degli sfondi, il lavoro più pesante per la CPU, non rallenta. La fluidità dei fotogrammi nel browser resta da verificare giocando.
- La CI controlla clippy per wasm e prepara il pacchetto a ogni PR.
