# 14. Each season has its own sounds

## Status

Accepted. Extends ADR 0008.

## Context

With ADR 0008 only the key changed from one season to the next: tempo, timbres and effects stayed the same all year. The season transition was abrupt, while the background dissolves in 2 seconds. The player must recognise the season by ear too, and the seasonal blossoms (plan `seasonal-blossoms.md`) make the seasons even more important.

## Decision

- A profile per season (`SeasonSound`) gathers key, tempo, melody timbre, effect timbres and ambient sounds:

| | Spring | Summer | Autumn | Winter |
| --- | --- | --- | --- | --- |
| Key and tempo | D major, 72 | G major, 66 | A minor, 60 | E minor, 63 |
| Melody | koto | flute | low koto, sparser | celesta |
| Landing | soft thud | drop in water | wood | muffled thud on snow |
| Gust and season change | bells, koto chord | fūrin | woodblocks (mokkin) | celesta and sleigh bells |
| Ambience | little birds | cicadas | crickets (suzumushi) | wind and a distant bell |

- The bells ring only in the game's winter season, not in the real December, and only on reward events: gust, full field, season change. No recognisable melody: Christmas is evoked through the timbre.
- The cicadas sing only in summer.
- The ambient sounds are rare and quiet, have 8 voices all to themselves, so they never take a voice from the music, and can be turned off. The switch is the Ambience row of the menu, with the little bird that falls asleep when they are off, and it is remembered by `SettingsStore` (ADR 0013).
- At the season change the bed and the ambience of the ending season fade out over 2 seconds, as long as the background, while the chord of the new one comes in.
- The new timbres (celesta, fūrin, wood, flute, chirp, sleigh bell, cricket, cicada) are synthesised like the others: no samples, no allocations in the audio thread.

## Consequences

- The arenas will be able to have their own profiles without changing the structure. For now every season of the catalogue picks one of the four profiles (`Sound`), and the game starts in today's real season (ADR 0022): in December, in the Japanese garden, the bells can be heard in the real December too.
- A test keeps the average volume of the four seasons within 1 dB of the mean.
- The `listen` example records 45 seconds per season as WAV, to listen without playing.
