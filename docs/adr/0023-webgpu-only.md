# 23. WebGPU only in the browser

## Status

Accepted on 15 December 2026. Tested in Chromium with WebGPU, without `navigator.gpu` and with an adapter that is missing only inside the wasm, also in iPhone emulation. Supersedes in part ADRs 0009 and 0017.

## Context

In the browser wgpu chose WebGPU when there was a GPU, and otherwise fell back to WebGL 2 (ADR 0009). The fallback had a price:

- for WebGL 2 the wasm contained wgpu-core, wgpu-hal and naga, which translates WGSL into GLSL: three quarters of the code. The wasm weighed 2.17 MB, 0.72 MB with brotli;
- the device limits were those of WebGL 2;
- the copy of an `ImageBitmap` followed the rules of `texSubImage2D` (ADR 0017);
- every change to the drawing had to be tested twice.

In 2026 WebGPU is in Chrome and Edge, in Safari 26 on Mac, iPhone and iPad, and in Firefox where it is enabled. The user decided to remove WebGL 2.

## Decision

- **wgpu in the wasm has only the `webgpu` feature**, with `wgsl` and `std`. Without `webgl` there are no wgpu-core, wgpu-hal and naga: the WGSL goes to the browser as it is.
- **The instance is `wgpu::Instance::new`.** `new_instance_with_webgpu_detection`, which chose between WebGPU and WebGL 2, is no longer needed.
- **The device limits are `wgpu::Limits::default()`**, those that every WebGPU adapter guarantees, raised to the resolution the GPU allows. They also apply to Metal on macOS.
- **The backgrounds are copied with `copyExternalImageToTexture`** (ADR 0017). The copy stays as it was: the whole image, upright, with non-premultiplied alpha. It is no longer a WebGL 2 constraint, but it is what is needed.
- **The indices stay as they are.** The blossom shapes and the letters are each in a single buffer, with indices that already count the vertices of the preceding shapes. It came about because WebGL 2 cannot shift the start of the vertices; it also works with WebGPU, and is not rewritten.
- **Without WebGPU the page says so.** `web/site/play.html`, before loading the game, checks `navigator.gpu` and requests an adapter with `requestAdapter()`. If either is missing, instead of the game there is a card in English, with the colours and typefaces of the home page:
  - it says that the game requires a browser with WebGPU: Chrome or Edge, Safari 26 or later, Firefox where WebGPU is enabled;
  - it has a button that goes back to the home page;
  - the reason goes to the console as a warning.
- **An error in the wasm also reaches the page.** If the game stops (`App::fail`), for example because the wasm does not get the adapter, `platform::halt` writes it to the console and, in the browser, sends the `hirahira-halt` event to the window, with the error in the `detail`. The page listens for it and shows the same card: no blank page. On macOS `halt` only writes the error.
- **If the wasm does not load**, for example without a network, the card says that the game did not open and invites the player to reload the page.

## Consequences

- The wasm drops from 2.17 MB to 0.55 MB: from 0.91 MB to 0.25 MB with gzip, from 0.72 MB to 0.21 MB with brotli. The wasm-bindgen JavaScript drops from 157 KB to 102 KB, 15 KB with brotli.
- The first load, with the page, the JavaScript, the wasm and the first background, goes from about 0.85 MB to about 0.33 MB with brotli in winter, 0.38 MB in spring.
- Browsers without WebGPU can no longer play. They are mainly Safari before version 26, Firefox where WebGPU is not yet enabled and devices with GPUs or drivers excluded by the browser. They see the card instead of the game.
- Drawing is tested only with WebGPU in the browser and with Metal on macOS.
- `hirahira` also uses `CustomEvent`, `CustomEventInit`, `Event` and `EventTarget` from `web-sys`, for the `hirahira-halt` event. They are not new dependencies (ADR 0006).
- The card and the event are not tested in CI. They are tested with Playwright on the build, removing `navigator.gpu` with an initial script or making only the second adapter request fail.
