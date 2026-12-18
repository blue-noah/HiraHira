# 9. Browser version in WebAssembly

## Status

Accepted. On 15 December 2026 the WebGL 2 fallback was removed: in the browser there is only WebGPU (ADR 0023).

## Context

After macOS the game must run in the browser, without installing anything.

## Decision

- The same app (crate `hirahira`) compiles for `wasm32-unknown-unknown`. The differences between platforms are only in `platform.rs`:
  - clock;
  - seed;
  - window attributes: in the browser a canvas added to the page, which receives the keys without scrolling the page;
  - start of drawing and of the event loop;
  - settings (ADR 0013) and backgrounds: included on macOS, downloaded separately in the browser (ADR 0017).
- Drawing is asynchronous (`Renderer::new` is `async`): in the browser the GPU answers later and the renderer reaches the event loop as a user event; on macOS it is awaited with `block_on`.
- wgpu uses WebGPU. Until 15 December 2026 it fell back to WebGL 2 when the browser did not offer a WebGPU GPU; now without WebGPU the page explains what is needed, instead of the game (ADR 0023).
- Audio goes through Web Audio (cpal) and starts at the first key pressed, or when the first finger lifts (ADR 0019), as browsers require.
- On the web `wasm-bindgen`, `wasm-bindgen-futures` and `web-time` are needed. winit, wgpu and cpal already use them.
- `scripts/build-web.sh` builds with the `web` profile and prepares `web/dist` with `index.html`, `_headers` and the backgrounds in `backgrounds/`. The package is downloaded on every visit, so it is optimised for size:
  - the `web` profile uses `opt-level = "z"`, with full LTO, a single codegen unit and `panic = "abort"`, but without strip, which would remove the sections read by wasm-bindgen;
  - after wasm-bindgen, binaryen's `wasm-opt -Oz` shrinks the code and removes the names section. Locally it is optional, with a warning if it is missing; in CI it is mandatory (`HIRAHIRA_WASM_OPT=required`) and is installed from the official release with the SHA-256 checksum;
  - the wgpu features are the minimum: `webgpu`, `wgsl` and `std`. Without WebGL 2, wgpu-core and naga are not needed (ADR 0023).

## Consequences

- A single code base for macOS and the browser.
- The wasm weighs about 0.55 MB: 0.25 MB with gzip, 0.21 MB with brotli (ADR 0023). With WebGL 2 it weighed 2.17 MB, 0.91 MB and 0.72 MB; with the backgrounds included 9.1 MB, 6.9 MB and 6.3 MB; before these optimisations 11.4 MB, 7.4 MB and 6.5 MB.
- The backgrounds are not in the wasm (ADR 0017): the first load, with the first background, weighs about 0.33 MB with brotli in winter and 0.38 MB in spring.
- With `opt-level = "z"` the from-scratch build of the `web` profile is faster. The smoothness of the frames in the browser is still to be checked by playing.
- CI checks clippy for wasm and prepares the package on every PR.
