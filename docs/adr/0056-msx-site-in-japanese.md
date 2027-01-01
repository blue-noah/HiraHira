# 0056. The MSX site in Japanese

## Status

Accepted on 1 January 2027.

## Context

The MSX was born in Japan, and much of its community is there: the V9968 itself is the work of a Japanese author. The site spoke English only.

## Decision

- **The MSX site has its page and its player in Japanese, at `/ja/` and `/ja/play`.** The other two sites, and the game's own words, stay in English, and the links that lead there say so.
- **They are templates of their own**, in `site/templates/msx/ja/`, with the drawings, the numbers and the keys from the same data as the English ones. A test compares the two: the sections, the rows of the controls, the keys, the sizes.
- **Nobody is sent from one language to the other**: a link in the bar, and `hreflang` in the page and in the sitemap for the search engines.
- **The text is in the system's Japanese fonts.** The cut of Shippori Mincho (ADR 0051) has the few words that the atlas quotes; a whole page would need hundreds of characters, and every device that reads Japanese has a font for them.
- **The page not found is one, in both languages**: the Worker answers with the same file everywhere.
- **The player in Japanese does not work without a network** (ADR 0052): the worker keeps `/play` only.

## Consequences

- A change to the MSX page is to be made in both languages. The test sees a missing section or row, not a text that is out of date.
- No native speaker has read the texts yet: corrections are welcome.
