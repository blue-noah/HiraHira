# 11. The core knows slots, not blossoms

## Status

Accepted.

## Context

The falling blossoms must be seasonal and, later on, depend on the arena: each season of each place has its own set of blossoms, from 2 to 6 depending on the difficulty (plan `seasonal-blossoms.md`). Until today the core knew five blossoms by name (sakura, camellia, wisteria, forsythia, jade). Tying the rules to those names would have brought seasons and arenas into the deterministic core.

## Decision

- The core knows six nameless **slots**, `Variety::First`…`Variety::Sixth`, in the order in which they come into play. With N varieties in play the first N slots are used, as `Varieties` already did.
- Which blossom fills a slot, what colour it is and what it looks like is decided by the presentation, based on the season shown and the arena. Arena and season shown never enter the rules or the inputs: a game stays "rules + seed + buttons".
- `Rules::validate` accepts up to 6 varieties.
- The field language in tests uses neutral letters, from `a` to `f`.
- Every slot keeps the index of the blossom that used to fill it: with today's rules the reference game is identical, and drawing maps today's blossoms to the first five slots. The sixth slot, which does not come into play with the default rules, is a white camellia until the catalogue arrives.

## Consequences

- The `hirahira_garden` catalogue (ADR 0012) will be able to give every slot its blossom in every season and arena without touching the core.
- The settings will be able to choose from 2 to 6 blossoms (ADR 0013).
- `Season` has also left the core (ADR 0022): the core counts the seasons that have passed, and the presentation chooses which one to show, from the arena and the starting season.
