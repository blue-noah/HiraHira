# 29. The sounds of the pond

## Status

Accepted on 19 December 2026, on macOS and in the browser. Extends ADR 0008, 0014 and 0028.

## Context

The title screen, the pond (ADR 0028), was silent apart from the game's music, which started behind it at a quarter of its volume as if the game were paused. The pond is a place of its own: it should sound like still water at dusk, in the season the game will start in, and the petals of the menu should answer the player lightly. Everything stays synthesised in code (ADR 0008), quiet, and never tiring when the player lingers.

## Decision

- **The synthesiser has two places, the pond and the garden.** `Synth::at(Place::Pond)` plays the pond instead of the game's music and ambience; `Cue::Leave` moves it into the garden, once. The app starts the audio on the pond while the title screen is shown, and the pond is not a pause: it plays at full volume, being quiet by itself.
- **The pond's sound bed** (`hirahira_audio::pond`):
  - **Water:** swells of filtered noise that rise in 3 seconds, hold for 2 to 4 and subside, a new one every 3.5 to 6 seconds, so they overlap and the water never stops. Each swell has its own filter, between 380 and 900 Hz, and its filter sways and laps at rates taken from it, so no two swells move together.
  - **Drops:** every 6 to 14 seconds a faint drop falls somewhere on the pond, each at its own pitch and place.
  - **A koi** comes up every 25 to 55 seconds, the first within 20: a low bubble, the water moved by its mouth and a smaller, higher bubble.
  - **Music:** sparse plucked notes in the season's key and melody timbre (koto in spring and autumn, flute in summer, celesta in winter), one every 2.4 to 6.5 seconds, wandering through the scale without leaps, sometimes with a grace note; every 10 to 20 seconds a long breathed note of a bamboo flute, like a shakuhachi, on the tonic, the third, the fourth or the fifth; under them a low drone of root and fifth that moves through the season's chords every 14 to 18 seconds. Winter is in E minor and only winter has the celesta; the pond rings no bells.
  - Every wait, pitch, place in the stereo field and filter comes from the seed: the same seed gives the same pond, another seed another one.
- **The title screen tells what happens** (`TitleEvent`): another petal chosen, a petal confirmed, the settings opened and closed, the game starting, and a small petal touching the water, with where across the window. The splash is told in the step its rings begin, once per fall, and not for the petals already afloat when the pond opens or for those that find no free water. The app takes the events every frame and turns each into a cue, as it does with the game's events.
- **The effects, all light:**
  - **Choosing a petal:** a water drop, a pure tone that springs up by half its pitch; each petal has its own degree of the season's scale, from the first downwards. A drop within 70 ms of the last one is not played, and one within 300 ms is softer, so a sweep of the pointer or keys pressed in a hurry never rattle. The keyboard's own repeats are already ignored.
  - **Confirming:** a koto note, the fifth and the octave of the season's key plucked together.
  - **Settings and back:** paper rustling, two crackles of high noise, like the scroll unrolling or rolling up.
  - **A small petal on the water:** a light, high drop where it fell, never twice the same, sometimes followed by a smaller one.
  - **Play:** a soft chord and a breath of water swell with the dissolve and fade by its end. The pond's music fades in 1.9 seconds, as long as the dissolve, and its water in 2.5; the game's first chord comes after one second, rising slowly, and its ambience after its usual wait. Nothing is cut: every sound fades out by itself, so there is no gap and no click.
  - **The pond again** after today's garden (`Cue::Return`, added on 29 December 2026): the same the other way round. The game's music fades in 1.9 seconds and its ambience in 2.5, the notes still waiting never start, and the water and the pond's music come in as when the title screen opens. The synthesiser stays the same one, so nothing is replaced or freed in the audio thread.
- **Switches.** Sound off, or M, silences everything, on the pond too. Ambience off removes the water, the distant drops and the koi, which are the pond's ambience, and keeps its music and the effects, as in the game. A new arena chosen in the settings retunes the pond to its season, without the chord of a season change.
- **Levels.** The pond is about 9 to 10 dB quieter than the game in RMS and 6 dB in peak. The drops and the paper are softer than the game's shift, its softest and most frequent sound, and the koto of a confirmation is softer than the landing of the same season, in peak and in RMS.

## Consequences

- `hirahira_audio` now depends on `hirahira_game`, as `hirahira_render` does, to turn the title screen's events into cues (`Cue::from`). The game crate still knows nothing about audio.
- The new timbres (water, drop, bamboo flute, paper) are synthesised like the others: no samples, no allocations in the audio thread.
- The `pond` example records half a minute of the pond per season, driven by the real title screen, the effects one by one and the start of the game in every season, to listen without playing:
  `cargo run --release -p hirahira_audio --example pond -- <folder>`.
- On the web the audio still starts with the player's first key, click or tap: the pond is heard from then on, without any further dialogue.
