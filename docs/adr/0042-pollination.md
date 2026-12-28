# 0042. Pollination: a rule of the game's own

## Status

Accepted on 27 December 2026.

## Context

The growing garden (ADR 0041) gave the game a goal, but every rule of the field was still the genre's own. We wanted one rule that belongs to a garden, that a player understands by watching, and that changes where a pair is worth putting. The breeze had failed that last test, so this rule was measured before it was drawn (#168).

Three ways for a rare blossom to be born were tried, over 12 games of 600 pairs each, with a player that plans two pairs ahead for the garden:

| A rare blossom is born where | Born every 100 pairs without looking for it | Does playing for it pay? |
| --- | --- | --- |
| two groups that touch flower in the same gust | 0.1 | yes, but nobody would ever see one |
| a second kind flowers in the same chain | 10 | hardly: 2% shorter seasons, it is a gift |
| a group flowers beside almost a group of another kind | 17 | yes, 12% shorter seasons |

## Decision

- **When a group flowers beside three or more connected blossoms of another kind, it leaves a rare blossom** (at most one short of a group: `Rules::rare`, `Event::RareBorn`). At most one per gust, in the lowest cell of the group that touches them.
- **A group that flowers next to the rare blossom gathers it,** as it does with the buds with frost. It makes the garden grow by 6, times the link of the chain; it gives no points, so the tables of the high scores stay comparable.
- **The garden grows from 60 to 100,** so that a season lasts as long as before for those who do not think about the rule.
- **One flower with petals of four colours, the same in every season,** with a light that breathes: every season has flowers of a single colour, and a golden one was taken for one of the kinds to match. It opens from a bud in a sparkle with two small bells, and leaves in golden pollen with a climbing koto.

With the numbers of the game (4 kinds, 12 games of 600 pairs, pairs in a season):

| Player | Before (garden 60) | Now, ignoring the rule | Now, playing for it |
| --- | --- | --- | --- |
| plans two pairs ahead | 24.7 | 28.6 | 22.8 |
| looks only at the pair in play | 29.6 | 31.6 | 29.8 |

Playing for it changes the best move in about one pair in five for the first, who makes a few less chains of three or more (142 against 177). The second gains little: the rule rewards planning, and does not punish those who do not. With 2 to 5 kinds in play the picture is the same; with 6, where the field already filled up now and then, the player that does not plan fills it more often.

## Consequences

- `Rules::default` has no rare blossoms: the reference game plays as before.
- **On the Amiga**, since 27 December 2026, the rare blossom opens from a bud in three pictures and has its two sounds. Since 28 December 2026 it has its light too, made of colours and of the sprite the petals already have, without new blits:
  - **The sparkle.** At its birth six small stars twinkle around it for 28 ticks, on the petals' sprite, and fall with it if it falls.
  - **The golden pollen.** That sprite has the colours of one kind at a time, so the petals in flight turn to gold in 12 frames, at the birth and when it is gathered; three more leave it at its birth, and four when it is gathered. On the desktop only its own petals are golden.
  - **The breathing light.** While one is in the field the last of the bloom's six reserved colours is its light gold, which goes to a paler one and back in about two seconds, also under the veil of a season change; a bloom then has five. Only the gold breathes, not the whole blossom: that would take all its fifteen colours.
  - **A gleam over the painting** when it is gathered (ADR 0037).
  - The petals from the plants at the season change were tried and left out: the fade starts at once, and they were seen for half a second, under the veil, in the colours of the last group.
- The numbers come from automatic players: whether people notice the rule and enjoy it is still to be seen.
- `cargo run --release -p hirahira_core --example pollination` measures the rule again.
