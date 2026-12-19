# 28. The title screen: the pond

## Status

Accepted on 19 December 2026, on macOS and in the browser. The Amiga 1200 keeps opening on the game for now: see the last section.

## Context

The game opened on the menu, a scroll hanging in front of the paused game (ADR 0013, 0020). It worked, but it was a settings page, not a welcome: the first thing the player saw was a grey garden and a list of rows. The user wants a real title screen, calm like the game, that says what HiraHira is before asking anything.

The art direction is a koi pond seen from above at dusk: the brief and the images generated from it are in `assets/art/pond-brief.md` and `assets/art/concept/pond-*.jpeg`. The game draws everything as vectors (ADR 0010, 0021) and nothing in the browser may depend on a heavy download (ADR 0017), so the images are a reference to match, not art to ship.

## Decision

- **The game opens on the pond.** On macOS and on the web page `/play` the first screen is a deep teal pond (#0A2229, #0F3139, #16424B), lighter towards the top left, with a soft vignette and a thin, shimmering network of caustics (#B8EBE6 at low opacity). It comes out of the dark in a second and a half.
- **What is in it.**
  - Under the surface, four koi: a kohaku, the guide, and a tancho, an ogon and a showa that wander along smooth closed paths. They are tinted and softened by the water the deeper they swim, and their soft shadows fall on the deeper water. Each body follows a wave that grows from a steady head to the fan of the tail, and bends into its turns with the tail on the side of the turn. The fins and the tail are translucent; scales are hinted on the light side.
  - On the surface, four lily pads at the left and right edges of the window, with fine veins and curled, darker rims, a closed lotus bud on one of them, and small sakura petals that drift, each with a faint ripple ring. Now and then one falls onto free water with a splash of rings, drifts and sinks.
  - The title "HiraHira" in EB Garamond (ADR 0021), in paper colour #F1E8DA, in the calm water of the upper centre, with "a falling-blossom puzzle" below it and a small red seal with 花 to its right, apart from the title. At the bottom a faint hint: "Arrows to choose · Enter to play · Q to quit". The middle dot joins the font, which now has 98 glyphs.
- **The menu is three large floating petals: Play, Settings, Quit**, their words in EB Garamond. The chosen petal is clearly brighter and a little larger, and sits in slow concentric ripple rings; the guide swims to it and nudges it, so that it bobs, then circles around it and comes back now and then. When the choice changes the rings glide to the new petal and the guide turns towards it. The layout has room for a fourth petal, "High scores", proposed in ADR 0027: with four the petals form a loose diamond, and the longest word fits its petal.
- **No koi ever swims under the title.** The middle of every koi stays below a ceiling that is under the calm water around the title, the line below it and the seal, and rises beside it with a smooth passage: the guide is projected under it at every step, the wanderers slip under it with a soft minimum.
- **Two design boxes.** The pond is composed for a wide window (16:9) and for a phone held upright; the box that can be scaled larger is chosen and scaled until it fits, and the pads stay at the edges of the window. Upright, the petals form a zigzag column under the title.
- **Controls.** The arrows, or W and S, choose a petal, stopping at the ends; Enter or Space confirm it. The mouse chooses the petal it passes over and a click confirms it; a tap does the same on a touch screen. Q asks before quitting (ADR 0026) and M switches the sound, as everywhere. Esc and P do nothing on the pond: there is no game to pause; nor does the long touch that opens the menu during a game.
- **Play starts the game.** The words fade, the koi dive, the petals sink and drift apart, and the water fades into the garden in about two seconds; then the game starts as it did before. The session waits paused, and still, behind the pond: the garden does not dim, so it shows as it is while the water fades.
- **Settings unrolls today's menu in front of the dimmed pond**, on its first row: the same scroll, the same rows, saved at every change (ADR 0013). Esc goes back to the pond; the "Play" row starts the game, through the same transition. If the choices change the rules or the arena, the new game is ready, paused, behind the pond.
- **Quit asks the question of Q.** Yes quits as Q does: the window closes on macOS, and in the browser the page goes to the landing page `/`. No leaves the pond as it was.
- **During the game Esc still opens today's menu, which gets no "Title" row.** That menu is a pause, and its job is to change a choice and go back to playing; the way out is Q, on every version. A "Title" row would make the paper, already six rows tall with the atlas, taller still on a phone, and it would give the menu two ways to leave the game with different meanings.
- **How it is built.**
  - `hirahira_game::title` holds the choice, the motion and the transitions, and is deterministic: the same times in give the same poses out. The guide is steered in fixed steps of 1/120 s, so it does not depend on the frame rate; the wanderers and the small petals are functions of time. `PondView` says what to draw, in pond units: the origin at the centre of the window, y upwards, one unit half the shorter side.
  - `hirahira_render::pond` turns it into figures: one quad per element, with its motif and parameters. `pond.wgsl` draws each motif as an analytic shape inside its quad, with the paper's grain where it helps: water, koi and their shadows, ripple rings, pads, lotus, petals and their shadows, the seal, the veil. There are no images and nothing to download.
  - The figures are a new kind of batch in the frame, with their own pipeline; the letters are the menu's. While the pond covers the window the garden is not drawn at all.

## Consequences

- The first screen is a welcome that says what the game is, and the settings are one choice away. Nothing is lost: the menu, its rows and its saving are the same.
- The cost of the pond is a single full-window pass for the water plus small quads, about seventy in all. On an Apple M4 a frame of the pond, built, drawn offscreen and waited for one at a time, takes about 3.6 ms at 1920 × 1080 and 8.8 ms at 2880 × 1800 (`cargo run --release -p hirahira_render --example title -- <folder> --time`); the caustics are about 2 ms of it at 1920 × 1080. A first version, with a finer search of the network and more noise, took 12.6 ms: the caustics are a single pass over the nine cells around each pixel, and the water bends with sines rather than noise. It fits a frame at 60 Hz with room to spare; at 120 Hz on a large Retina window it is close to the limit.
- The title example (`crates/hirahira_render/examples/title.rs`) saves the pond at several moments, upright and square, with each petal chosen, behind the settings and during the transition, to check it without opening the window.
- The renderer takes an optional pond besides the scene and the scrolls (`Renderer::render_pond`); `render_with` draws without it.
- **The Amiga 1200 is future work.** The pond fits its hardware well with dual playfield: the water, with its caustics cycled in the palette, on the back playfield; the koi as sprites between the two playfields; the pads, the petals, the words and the menu on the front one. It will need its own ADR, like ADR 0024 and 0026, and the space on the disk.
