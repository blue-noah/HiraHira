# 8. Audio synthesised in code

## Status

Accepted. ADR 0014 extends it with a sound profile per season and the ambient sounds.

## Context

The game must be relaxing and light, in the size of the binary too, and one day run on the Amiga 1200 and MSX.

## Decision

- No recorded samples: music and effects come from a synthesiser written by us (crate `hirahira_audio`).
- The music is generative:
  - a bed of slow chords and a plucked melody that wanders through the season's pentatonic scale, at 66 beats per minute;
  - the keys are D in spring, G in summer, A minor in autumn and E minor in winter.
- Game events become cues (`Cue`):
  - move and rotation: a light tap;
  - pair landing: a dull thud;
  - gust: three bells that rise with every link of the chain;
  - frost: a glint;
  - full field: the wind;
  - season change: a chord.
- The `Synth` reserves its memory on creation: in the audio thread it does not allocate and does not block. It receives the cues from a channel.
- The output uses `cpal` (`Speaker`), a thin adapter excluded from coverage like the GPU code.
- The M key mutes and unmutes the audio.

## Consequences

- The audio adds no weight to the binary.
- The same seed produces the same music, so tests can compare it.
- On Linux the build needs the ALSA headers (`libasound2-dev`).
