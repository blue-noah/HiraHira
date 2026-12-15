# 17. Nel browser gli sfondi si scaricano a parte

## Stato

Accettata. Provata in Chromium con WebGPU e, finché c'era, con WebGL 2: sfondi dritti, colori giusti, nessun errore in console. Supera in parte l'ADR 0007 per il browser. Dal 15 dicembre 2026 nel browser c'è solo WebGPU (ADR 0023).

## Contesto

Nel browser il wasm pesava 9,1 MB, 6,3 MB con brotli, e l'89% erano i quattro sfondi QOI inclusi con `include_bytes!`. Il gioco partiva solo dopo averli scaricati tutti, anche se all'inizio se ne vede uno solo. Il codice, da solo, pesa circa 0,7 MB con brotli.

Il gioco non deve avere un decoder di immagini (ADR 0006), ma il browser ne ha già uno.

## Decisione

- **Su macOS non cambia niente.** Gli sfondi restano QOI inclusi nel binario (ADR 0007) e sono tutti appesi prima del primo frame.
- **Nel browser gli sfondi non sono nel wasm.** Sono file WebP accanto al gioco, in `web/dist/backgrounds/`.
- **Il formato è WebP con perdita, qualità 82, 1280 × 720.** A parità di qualità misurata (PSNR e DSSIM rispetto al QOI), sui quattro dipinti:

  | Formato | Peso dei quattro sfondi | PSNR medio |
  | --- | --- | --- |
  | JPEG q85 | 866 KiB | 35,8 dB |
  | WebP q82 | 576 KiB | 36,2 dB |
  | AVIF q70 | 593 KiB | 36,8 dB |
  | AVIF q60 | 421 KiB | 35,0 dB |

  AVIF pesa circa il 25% in meno a parità di qualità, ma quando si è scelto non c'era in Safari 15, che allora giocava con WebGL 2. WebP c'è in tutti i browser che hanno WebGPU. Ora che il gioco chiede WebGPU (ADR 0023) anche AVIF andrebbe bene; WebP resta perché funziona. La differenza è di circa 40 KB sul primo sfondo. A qualità 82 i dipinti morbidi non mostrano blocchi né aloni; si perde solo un poco della grana della carta.
- **I file si preparano con `scripts/build-web-backgrounds.sh`**, dai dipinti originali in `assets/art/backgrounds`, con ImageMagick: Lanczos a 1280 × 720, metadati tolti, `webp:method=6`. Si versionano in `assets/build/web/`, come i QOI, e si rigenerano a mano. `scripts/build-web.sh` li copia nel pacchetto.
- **I dipinti li decodifica il browser.** Il percorso è `fetch`, poi `Response.blob()`, poi `createImageBitmap`. L'`ImageBitmap` va sulla GPU con `Queue::copy_external_image_to_texture` di wgpu, senza passare dalla memoria del wasm:
  - la copia è `copyExternalImageToTexture` di WebGPU: tutta l'immagine, dall'origine, senza capovolgere e senza premoltiplicare l'alfa. Finché c'era WebGL 2 (ADR 0023) era anche l'unica copia che `texSubImage2D` accettava da un `ImageBitmap`;
  - la texture è `Rgba8Unorm`, con l'uso `RENDER_ATTACHMENT` oltre a `COPY_DST` e `TEXTURE_BINDING`, come richiede WebGPU per queste copie.
- **Porta e adapter.** La porta `Gallery` sta in `hirahira_render` e dà il dipinto di una stagione, in modo asincrono. Gli adapter sono due:
  - `Bundled` decodifica i QOI inclusi, e nel wasm non viene compilato;
  - `Downloads` scarica e decodifica nel browser, in `platform.rs` dell'app.

  L'ordine è uguale per tutti ed è testato, in `hang_in_order`: prima la stagione con cui comincia la partita, poi le seguenti dell'arena, nell'ordine in cui il giocatore le incontra. Su macOS, con `hang_everything`, seguono i dipinti delle altre arene; nel browser quelli di un'arena si scaricano quando la si sceglie (ADR 0022). I dipinti si scaricano uno alla volta. Un dipinto che non arriva va in console e non ferma gli altri.
- **Il gioco parte subito.** Nel browser il disegno è pronto senza sfondi e il ciclo degli eventi parte; i dipinti arrivano dopo, come eventi utente, e il renderer li appende (`Renderer::hang`).
- **Mentre un dipinto manca**, al suo posto c'è il colore medio della stagione: la media dei pixel del dipinto. Un test controlla che corrisponda ai QOI.
  - Un dipinto che arriva mentre il suo colore si vede sfuma sopra il colore in 0,8 secondi, con una curva morbida.
  - Un dipinto che arriva prima che la sua stagione si veda compare subito, come su macOS.
  - Colore e dipinto si fondono come un solo strato. Durante un cambio di stagione la sfumatura resta quella di sempre.
  - Il colore è un quadrilatero della pipeline degli sfondi su un pixel bianco (`Texture::Tone`), quindi in pausa diventa grigio come il dipinto.

  Lo stato di ogni dipinto (`Backdrops`) è puro e testato; il frame lo riceve con `Frame::with_backdrops`.
- **La cache usa la versione nell'indirizzo.** `scripts/build-web.sh` calcola la versione degli sfondi dal loro contenuto: i primi 12 caratteri dello SHA-256. La passa al gioco in `HIRAHIRA_BACKGROUNDS_VERSION`, e il gioco chiede `backgrounds/garden-spring.webp?v=<versione>`, con il nome del dipinto che dà il catalogo (ADR 0022). In `web/_headers`, sotto le regole di JS e wasm (ADR 0015), una regola dice a Cloudflare Pages di servire `/backgrounds/*` con `Cache-Control: public, max-age=31536000, immutable`.
  - Un dipinto nuovo ha un indirizzo nuovo, quindi la cache lunga non mostra mai un dipinto vecchio, e i nomi dei file restano stabili.
  - JS e wasm cambiano a ogni build e stanno in `/v/<impronta>/` (ADR 0015). Gli sfondi hanno una versione loro e restano in cache tra una build e l'altra finché i dipinti non cambiano.
  - I nomi con l'hash avrebbero chiesto di comunicare al wasm quattro nomi; così basta una variabile d'ambiente.

## Conseguenze

- Il wasm scende da 9,1 MB a 2,1 MB: da 6,9 MB a 0,85 MB con gzip, da 6,3 MB a 0,67 MB con brotli. Senza WebGL 2 è sceso ancora, a 0,55 MB, 0,21 MB con brotli (ADR 0023).
- Il primo caricamento (pagina, JavaScript, wasm e primo sfondo) passa da 6,3 MB a 0,85 MB con brotli, che Cloudflare usa con tutti i browser moderni. Con gzip è 1,02 MB.
- Gli altri tre sfondi, circa 440 KB, arrivano mentre si gioca la prima stagione. Una seconda visita non li riscarica.
- Le prime frazioni di secondo il giardino è a tinta unita. Su una rete lenta può durare qualche secondo; il gioco è già giocabile.
- Il primo sfondo non si scarica insieme al wasm, perché toglierebbe banda al gioco, che deve partire per primo. Un `<link rel="preload">` lo anticiperebbe, ma andrebbe tenuto allineato alla stagione iniziale e alla versione.
- Un dipinto che non arriva non si richiede: resta il colore fino alla visita successiva.
- `web-sys` serve anche per scaricare e decodificare gli sfondi (ADR 0006), e `hirahira_render` lo usa nel browser per il tipo `ImageBitmap`.
- La copia di un `ImageBitmap` e la sfumatura nel browser non si possono testare in CI. Si verificano giocando online, con WebGPU.
