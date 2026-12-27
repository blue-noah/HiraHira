# 0046. iOS and Android from the same crate

## Status

Accepted on 27 December 2026 for iOS in the simulator. Android passes the compile check and has not run yet.

## Context

The Mac game is Rust, winit, wgpu and cpal, which all have iOS and Android back ends. The touch gestures (ADR 0019) and the upright layout are already played in the browser. The question was how much separates it from a phone.

## Decision

- **The same crate.** `crates/hirahira` is also the phone app: no second front end, no Swift. What differs is chosen by the system in `platform.rs`, next to what already tells the browser from the rest.
- **The picture covers the whole screen.** On iOS winit's inner size leaves out the notch and the home bar, while the drawing surface covers everything: the picture takes the outer size.
- **iOS asks for the next picture when the drawing is over.** It ignores a request made while it draws.
- **Going to another app pauses the game.**
- **No statistics from phones for now**: the desktop sends them with the system's `curl`, which an app on a phone may not start. For the same reason their telemetry has no `ram=`.
- **What is read or touched stays inside the safe area**: the title, the petals, the hint, the field, the panel and the scrolls keep clear of the clock, the camera and the home bar. The water and the paintings still fill the screen.
- **No Quit petal on iOS**, where an app does not close itself: the pond is laid out for four petals. Android keeps it.
- **The hints speak of what the player uses.** After a touch, in the browser too, the pond and the scores say "Tap"; after a key they name the keys again. A phone starts with the finger.
- **Outside the paper, a tap on the settings opened from the pond goes back to the pond**, like Esc: a finger had no other way back than starting a game. A click does the same. During a game nothing changes (ADR 0020).
- **The simulator's two obstacles are worked around in `scripts/ios-simulator.sh`, not in the game:**
  - wgpu 31 tries indirect command buffers on every GPU and the simulator stops the app: the script builds with a copy of wgpu-hal that does not try there;
  - an app built with the iOS 27 SDK must adopt UIKit's scenes, and winit 0.30 does not (rust-windowing/winit#4224): the script declares the SDK before.

## Consequences

- An app for the App Store needs a winit with scenes, or our own patch: declaring an older SDK is only good for trying.
- Not tried yet: a real iPhone, where neither the frame rate nor the GPU is the simulator's. In the simulator a game has been played with touches from XCUITest.
- Android starts from a library with an exported function, which the workspace's ban on `unsafe` forbids: it will need a small crate of its own. The drawing surface, lost in the background, must be made again.
