# 23. Nel browser solo WebGPU

## Stato

Accettata il 15 dicembre 2026. Provata in Chromium con WebGPU, senza `navigator.gpu` e con un adattatore che manca solo dentro il wasm, anche in emulazione di un iPhone. Supera in parte gli ADR 0009 e 0017.

## Contesto

Nel browser wgpu sceglieva WebGPU quando c'era una GPU, e altrimenti ripiegava su WebGL 2 (ADR 0009). Il ripiego aveva un prezzo:

- per WebGL 2 il wasm conteneva wgpu-core, wgpu-hal e naga, che traduce il WGSL in GLSL: tre quarti del codice. Il wasm pesava 2,17 MB, 0,72 MB con brotli;
- i limiti del dispositivo erano quelli di WebGL 2;
- la copia di un `ImageBitmap` seguiva le regole di `texSubImage2D` (ADR 0017);
- ogni modifica al disegno andava provata due volte.

Nel 2026 WebGPU c'è in Chrome ed Edge, in Safari 26 su Mac, iPhone e iPad, e in Firefox dove è attivo. L'utente ha deciso di togliere WebGL 2.

## Decisione

- **wgpu nel wasm ha solo la funzionalità `webgpu`**, con `wgsl` e `std`. Senza `webgl` non ci sono wgpu-core, wgpu-hal e naga: il WGSL va com'è al browser.
- **L'istanza è `wgpu::Instance::new`.** Non serve più `new_instance_with_webgpu_detection`, che sceglieva tra WebGPU e WebGL 2.
- **I limiti del dispositivo sono `wgpu::Limits::default()`**, quelli che ogni adattatore WebGPU garantisce, alzati alla risoluzione che la GPU permette. Valgono anche per Metal su macOS.
- **Gli sfondi si copiano con `copyExternalImageToTexture`** (ADR 0017). La copia resta com'era: tutta l'immagine, dritta, con l'alfa non premoltiplicato. Non è più un vincolo di WebGL 2, ma è ciò che serve.
- **Gli indici restano come sono.** Le forme dei fiori e le lettere stanno ciascuna in un solo buffer, con gli indici che contano già i vertici delle forme prima. Era nato perché WebGL 2 non sa spostare l'inizio dei vertici; funziona anche con WebGPU, e non si riscrive.
- **Senza WebGPU la pagina lo dice.** `web/site/play.html`, prima di caricare il gioco, controlla `navigator.gpu` e chiede un adattatore con `requestAdapter()`. Se manca l'uno o l'altro, al posto del gioco c'è un biglietto in inglese, con i colori e i caratteri della home page:
  - dice che il gioco richiede un browser con WebGPU: Chrome o Edge, Safari 26 o successivi, Firefox dove WebGPU è attivo;
  - ha un pulsante che torna alla home page;
  - il motivo va in console come avviso.
- **Anche un errore nel wasm arriva alla pagina.** Se il gioco si ferma (`App::fail`), per esempio perché il wasm non ottiene l'adattatore, `platform::halt` lo scrive in console e, nel browser, manda alla finestra l'evento `hirahira-halt`, con l'errore nel `detail`. La pagina lo ascolta e mostra lo stesso biglietto: niente pagina vuota. Su macOS `halt` scrive solo l'errore.
- **Se il wasm non si carica**, per esempio senza rete, il biglietto dice che il gioco non si è aperto e invita a ricaricare la pagina.

## Conseguenze

- Il wasm scende da 2,17 MB a 0,55 MB: da 0,91 MB a 0,25 MB con gzip, da 0,72 MB a 0,21 MB con brotli. Il JavaScript di wasm-bindgen scende da 157 KB a 102 KB, 15 KB con brotli.
- Il primo caricamento, con la pagina, il JavaScript, il wasm e il primo sfondo, passa da circa 0,85 MB a circa 0,33 MB con brotli d'inverno, 0,38 MB in primavera.
- I browser senza WebGPU non giocano più. Sono soprattutto Safari prima della versione 26, Firefox dove WebGPU non è ancora attivo e i dispositivi con GPU o driver esclusi dal browser. Vedono il biglietto invece del gioco.
- Il disegno si prova solo con WebGPU nel browser e con Metal su macOS.
- `hirahira` usa da `web-sys` anche `CustomEvent`, `CustomEventInit`, `Event` ed `EventTarget`, per l'evento `hirahira-halt`. Non sono dipendenze nuove (ADR 0006).
- Il biglietto e l'evento non si testano in CI. Si provano con Playwright sulla build, togliendo `navigator.gpu` con uno script iniziale o facendo fallire solo la seconda richiesta dell'adattatore.
