# 0043. The game's page says whether the browser can play

## Status

Accepted on 27 December 2026. The user approved the new event and the correction of the iOS version.

## Context

The statistics of ADR 0034 have one event per game. A browser without WebGPU never plays, so it never sends one: we could not tell how many visitors meet the "This garden needs WebGPU" card, nor how many open the game and leave.

The version of iOS was also wrong. From iOS 26 Safari's User-Agent says iOS 18 for ever, so a phone that can play looked like one that cannot.

## Decision

- **One more event, when `/play` opens in the browser,** sent before the game loads: `webgpu` (`ok`, `missing`, `no-adapter` or `failed`), the size of the screen in CSS pixels with its pixel ratio, the browser's first language without the country, and the families and major versions of browser and system. Nothing else (`hirahira_game::stats::OPENING_FIELDS`).
- **The same promises as ADR 0034:** no cookie, no identifier, nothing with Do Not Track or Global Privacy Control, three months. The event cannot be linked to the games played after it: the two are only compared as totals.
- **The exact size of the screen, not a band as in the games.** By itself it singles out nobody, and the layouts for phones (ADR 0019) need it. The language says whether a translation is worth making; the system's own language cannot be read.
- **The same endpoint, another dataset,** `hirahira_openings`, through the `OPENINGS` binding: the games' rows and queries stay as they are. `scripts/stats-query.sh openings` reads it.
- **On iOS the system's version is Safari's own** (`Version/26`). Browsers that do not carry it keep the User-Agent's, except 18, which counts as unknown.
- **The site's Statistics section lists both notes.**

## Consequences

- Rows written before this change can say iOS 18 for a later one.
- An iPad that asks for the desktop site still counts as a Mac.
- Robots that run the page's script count as openings. Losing the GPU during a game, or failing to load it, does not change the event: it has already gone.
- The Amiga and MSX pages do not send it: they do not need WebGPU.
