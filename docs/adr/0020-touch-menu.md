# 20. The menu by touch and with the mouse

## Status

Accepted. Tested in Chromium with iPhone emulation (390 × 844, touch events via CDP, scale factor 1 as in ADR 0019). Not yet tested on a real iPhone. The text, the mouse and taps on the words came later, with ADR 0021, and are also tested in Chromium with the mouse, with WebGPU and, while it existed, with WebGL 2 (ADR 0023). Extends ADRs 0013, 0016 and 0019.

## Context

The menu without text (ADR 0013, plan `seasonal-blossoms.md`, section 6) could only be used from the keyboard: on a phone the settings could not be changed. ADR 0019 proposed translating the relative gestures into arrows, but in the menu every choice is already a picture: tapping it is more direct than counting steps.

To open the menu during the game a gesture is needed that the game does not use. The two-finger tap rotates backwards, and a drag moves or drops.

The menu scroll, hung in the centre, half covered the tablet: the score stuck out from its edge.

## Decision

- **Direct touch.** With the menu open, taps go to the menu, not to the `TouchPad`. A tap chooses the row it falls in and, if it falls on a picture, immediately does what that picture means:

  | Tapped | What it does |
  | --- | --- |
  | A blossom | it becomes the last one in play: the third means three blossoms; the first and the second give two, the minimum |
  | A bamboo leaf | gives its speed: the first is the breeze, the fifth the storm |
  | The little bird | wakes it up or puts it to sleep, with the ambient sounds |
  | The pair of "play" | starts the game, or resumes it |

  Outside the paper, or in a row away from the pictures, the tap only chooses the row or does nothing. The tap areas are a little wider than the pictures, because a finger is thick.
- **The words.** With the text (ADR 0021) every row has the name on the left and the value on the right, and the pictures are below. The words can be tapped too:

  | Tapped | What it does |
  | --- | --- |
  | The ‹ or › sign around the value | like the left or right arrow |
  | The value | like Enter: turns the ambience or the sound off or on; on blossoms and speed it only chooses the row |
  | The name of Play, or its value | starts the game, or resumes it |
  | The name of another row | chooses the row |

  The ‹ › signs are shown only around the value of the chosen row, but they can be tapped in the others too: the tap chooses the row and changes the value together.
- **The Sound row.** Between the ambience and Play there is the sound row, like M, which remains the shortcut. It has no picture: the value, On or Off, is enough.
- **The mouse.** On macOS and in the browser the left click does what a tap does at the same point, as soon as the button goes down, and like every key it unlocks the audio in the browser. Hovering the mouse over a row chooses it (`Menu::hover`), like up and down, without changing anything. During the game the mouse does nothing. The events are winit's cursor events, the same on both platforms; in the browser winit sends touches only as `Touch`, so a finger does not also become a click.
- **The chosen row is visible.** The words of the chosen row are solid, almost black; those of the other rows are faded. The small blossom stays on the margin and the glaze behind the row also covers its picture. Around the value of the chosen row there are ‹ and ›; a sign that leads no further, like › at the storm, is barely hinted.
- **The long press.** A single finger that stays still for at least 0.6 s, below the 10-point movement threshold, is `Gesture::Hold`. It arrives while the finger is still down, and nothing else comes from it when it lifts. During the game, or in pause, it opens the menu like Esc. The recogniser receives no events from a still finger: the app polls it every frame with `Gestures::wait`.
- **Where the logic lives.** `Menu::tap`, in the pure model of `hirahira_game`, decides the row and the value from a point on the paper, with the same measures the menu uses to say where to draw (`MenuView`). The renderer walks the drawing path backwards with `paper_point`: from the window pixel to the paper cells. The app only does the wiring: the point where the finger lifts, `paper_point`, `Menu::tap`, saving.
- **The tablet fades.** While the menu unrolls the tablet, with the seats, the previews, the score and its cord, fades down to 6% with the same curve; it comes back while the menu rolls up. The field scroll stays.
- **The paper.** Before the text the paper was tight around the pictures (5.2 × 5.4 cells). With the text it is taller, 5.6 × 8.2 cells, with the title at the top.
- **Portrait.** On a phone in portrait the field cells are small: the menu scroll grows until it takes at most 90% of the width, always in the centre. In landscape it has the field cells, as before.
- **The sleeping little bird.** It becomes a greyer ball of feathers, with the tail low and the head turned onto its back, under the wing: the tip of the beak shows among the feathers, not the eye. The crescent moon stays above. The two silhouettes, awake and asleep, blend into each other.

## Consequences

- **Phones.** The settings can be changed by touch too, without drawn buttons: the words or the pictures are tapped.
- **The long press.** It has a small price: a finger held still for more than 0.6 s before dragging no longer drags, it opens the menu. Before, a finger held still for a long time did nothing.
- **One tap, one choice.** Tapping a picture in a row that is not chosen chooses it and changes the value together: there is no need for one tap to choose the row and one for the value. Tapping the pair starts immediately.
- **To test on a real iPhone:** the long press with Safari's context menu turned off by the page (ADR 0019), and the precision of taps with scale factor 3.
