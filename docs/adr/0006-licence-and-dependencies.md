# 6. Proprietary licence and dependencies

## Status

Accepted

## Context

The game has a proprietary licence, at least for now, and aims for a small binary and for code we fully control.

## Decision

- Proprietary licence, "all rights reserved" (`LICENSE`); the workspace crates are not published.
- The game depends only on `wgpu`, `winit` and `cpal`. The core has no dependencies.
- In the browser the bridges to JavaScript are also needed, already dependencies of wgpu and winit: `wasm-bindgen`, `wasm-bindgen-futures`, `web-time` and `web-sys`. `web-sys` is needed to remember the settings (ADR 0013) and to download the backgrounds and have the browser decode them (ADR 0017), with only the `Blob`, `ImageBitmap`, `Response`, `Storage` and `Window` features.
- Build and test tools may use other libraries, even outside Rust: `scripts/glyphs.py` uses fontTools to read the font (ADR 0021).
- A font under the SIL Open Font License 1.1 may enter the game as data generated into the code, not as a file read at runtime: today EB Garamond, for the menu text (ADR 0021). The licence sits next to the font in `assets/fonts/` and goes with the web package.
- Only dependencies with permissive licences are allowed, checked by `cargo deny` (`deny.toml`).

## Consequences

- No copyleft licence may enter the binary. The OFL is not copyleft for the program: it only asks that the font keep its licence and not be sold on its own.
- What little utility libraries would give the game, we write ourselves.
