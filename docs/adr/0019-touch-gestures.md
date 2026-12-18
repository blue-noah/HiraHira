# 19. Touch gestures and portrait layout

## Status

Accepted. Tested in Chromium with iPhone emulation (390 × 844 and 844 × 390, touch events via CDP). Not yet tested on a real iPhone or in WebKit. Extends ADRs 0009 and 0016.

## Context

In the browser the game could only be played from the keyboard, so not on a phone. On an iPhone gestures are needed instead of keys, a page that neither scrolls nor zooms under the fingers, and a layout that uses a tall, narrow screen.

Buttons drawn on the screen would cover the garden and force the player to look where they tap. That is why the gestures are relative and work on the whole screen.

## Decision

- **The gestures.**

  | Action | Gesture |
  | --- | --- |
  | Move | Drag horizontally: one column for every cell the finger travels, measured in the current layout |
  | Rotate clockwise | Tap anywhere |
  | Rotate anticlockwise | Tap with two fingers |
  | Drop faster | Drag down and hold: the soft drop lasts until the finger lifts |
  | Pause | Automatic when the page goes to the background; a tap removes it |

  There is no hard drop, so dragging upwards does nothing.
- **The recognition rules.**
  - **Tap or drag.** A finger that moves less than 10 CSS points and is lifted within 200 ms is a tap. Beyond 10 points it is a drag, even if it starts after a long press, and the rotation does not start. A finger held still for more than 200 ms does nothing.
  - **One axis at a time.** The first movement beyond the threshold decides the axis, the one along which the finger moved most; on a tie horizontal wins. The other axis is ignored until the finger lifts.
  - **The steps.** Every cell travelled since the last step is a step in that direction. To go back one step the finger must travel back across the whole cell: a finger trembling on the boundary does not go back and forth.
  - **More fingers.** Two fingers put down together and lifted quickly, without moving, are a two-finger tap. Three fingers, two fingers that move or a finger cancelled by the system do nothing until all fingers lift. A second finger during a drag is ignored.
- **Two pure pieces in `hirahira_game`, 100% covered by tests.**
  - `Gestures` is the state machine. It receives the touches (id, phase, position in points, time) and the side of a cell. It returns gestures that know nothing about the game: `Tap`, `TwoFingerTap`, `Drag(direction)`, `Step(direction)` and `Lift`.
  - `TouchPad` translates the gestures into `Buttons`. A tap and a step are short queued presses; dragging down holds `SOFT_DROP` until `Lift`.
  - **One tick per press.** A slow frame can contain many ticks: if a long frame repeated the press in every tick, the core's auto-repeat would start. That is why the session asks for the buttons on every tick (`Session::advance_with`). Every short press stays held for exactly one tick and is released on the next, one after the other: three steps in a frame move three columns, no more.
- **The adapter.** `hirahira` uses winit's `Touch` events, which in the browser come from pointer events. Pixels become points with the window's scale factor, and the cell comes from `Layout`. No new `web-sys` features are needed. The automatic pause uses winit's `Occluded`, which in the browser follows `visibilitychange`; on macOS it fires when the window is hidden.
- **The audio.** It starts when the first finger lifts, not when it goes down: for browsers it is `pointerup`, not `pointerdown`, the gesture that unlocks audio on touch.
- **The portrait layout.** If the window is taller than it is wide and the cells come out larger, the tablet sits above the field, on the same axis, and the scroll hangs from the bottom of the tablet with its cord. Otherwise it stays beside it, as before.
  - On an iPhone in portrait (390 × 844) the cell goes from 35 to 43 points.
  - On a tablet in portrait (768 × 1024) the cells are larger with the tablet beside the field, which therefore stays there.
  - In landscape nothing changes: the choice is the same as before, and the frames of the `snapshot` example are the same as before, apart from GPU noise.
- **The page.**
  - The canvas has `touch-action: none`, so no scrolling, zoom or double tap.
  - No long-press menu, selection or tap highlight.
  - The viewport uses `viewport-fit=cover`, and the page body leaves out the notch and the home bar with `env(safe-area-inset-*)`.
  - On touch screens (`hover: none` and `pointer: coarse`) the row of keys is replaced by a small, faint gesture help: four icons with one word each, which fade out after 9 seconds.

## Consequences

- **Phones and tablets.** The game is played without a keyboard.
- **The menu.** While it is open, the gestures go to the menu instead of the `TouchPad`: the pictures are tapped directly, and a long press opens it during the game (ADR 0020).
- **The presses.** A fast drag across many columns arrives with a small delay, two ticks per column: 6 columns in 0.2 s.
- **To test on a real iPhone:**
  - WebGPU on Safari iOS 26 (ADR 0023);
  - the smoothness with the canvas at 3× and the mounting shader;
  - the audio unlock and the silent switch, which on iOS turns off Web Audio;
  - the safe area in landscape.
- **Chromium emulation.** With a scale factor other than 1, Chromium reports `devicePixelContentBoxSize` in CSS pixels: winit's window and its scale factor do not add up, and the steps become shorter. Safari does not have `devicePixelContentBoxSize`, and winit uses the CSS rectangle for the scale factor, which adds up. That is why the automated gesture tests use factor 1.
