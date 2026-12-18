# 1. Rust, wgpu and winit; MVP on macOS only

## Status

Accepted

## Context

HiraHira must reach the browser, the App Store (iOS, iPadOS, macOS) and Steam, and in the future the Amiga 1200 and MSX. Development happens on a Mac.

## Decision

- Rust as the language, with the toolchain pinned in `rust-toolchain.toml`.
- Drawing with `wgpu`, window and input with `winit`, audio output with `cpal`.
- The MVP is a native macOS app; the browser comes right after (ADR 0009). The other platforms arrive once the game is consolidated.

## Consequences

- CI builds the binary on macOS; the crates without system dependencies are checked on Linux, which is cheaper.
- Differences between platforms stay in the adapters (ADR 0002): adding a platform does not touch the rules.
