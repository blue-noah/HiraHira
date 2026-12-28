# 0047. The website is a year

## Status

Superseded by ADR 0051 on 28 December 2026. Accepted on 27 December 2026. The user chose it among three mockups (issue #184), and asked for captures of every platform, a way to switch from one to another, legible names and vector animations.

## Context

The website had the look of many others: cream paper, a serif title, cards in a grid, a picture on the right. The user asked for a design of its own, minimal and careful in the details, that is also a technical demonstration: fast, light, and easy to read for search engines and for agents.

The game has something no other falling-block game has: 24 real flowers, each in the months it blooms in Japan. The site told it in a list.

## Decision

- **The home page opens on the year.** One month is one width, from March to February; every flower stands at the date it blooms, on the flat colour of its season, over a line for each colour that shows how long. A line marks today. All the texts of the site before stay, under it.
- **It is a region that scrolls sideways, first of all.** Without a script, with reduced motion, on a phone or on paper it is plain HTML: a focusable `role="region"`, or the manual in print. On a wide window, where the browser ties animations to the scroll, a line of script in the `<head>` adds a class and the page's own scroll carries the year by (`position: sticky`, a named view timeline), with no script running while it moves. A flower reached with Tab brings its month into view; the arrows and a horizontal wheel work too.
- **Nothing stands on a text.** The title and its flower have a cell each, beside one another on a wide window and one above the other on a tall one; a name has the row of its flower for itself; the line of today has a lane between the flowers and the months; the menu has the top. The first mockup laid the flower over the page, and on a small window it covered the title. The smoke test measures every pair of texts and drawings at 15 sizes and five dates, and the contrast of the names against the pixels really behind them.
- **The flowers open with the scroll.** They are images; at the first scroll the ones still out of sight are replaced by the same drawings inside the page, and each petal grows on the timeline of the scroll. Petals of the season drift in bands above the names, and one gust of less than five seconds crosses the first screen. Only `transform`, `scale`, `rotate` and `opacity` move, nothing moves by itself after the gust, and nothing at all with reduced motion or where the browser lacks scroll-driven animations.
- **One switch for the four machines,** browser, Mac, Amiga and MSX: radio buttons and CSS, so it works without a script and with the arrows. Each has a real capture, what it is and where to play it. The Mac app is shown as not yet available.
- **Every flower has its page,** `/flowers/<name>`, from the same data: its drawing, its months, its story, its place in the game, the flowers before and after.
- **Every text also in Markdown.** `/index.md` and `/flowers/<name>.md` are derived from the built pages by `scripts/site-markdown.py`, so the words are written once; `/llms.txt` lists them. They are `noindex`, so that search engines list the pages. `sitemap.xml` is written from the game's data too, without dates: we would have to keep them true by hand.
- **Shippori Antique for the headings,** a plain Japanese display letter by FONTDASU, under the SIL Open Font License, instead of EB Garamond, which stays the game's and the ports'. Two subsets, Latin (6 KB, preloaded) and the characters the pages use (12 KB): `scripts/site-fonts.sh` draws the macron vowels it lacks. The fallback has its measures, so nothing moves when it arrives.
- **A budget:** the first load of the home page within 50 KB on a desktop and on a phone, without the captures, which are lazy (a phone may fetch the first, 35 KB, early), no layout shift to speak of, AA contrast on every ground. The smoke test measures all three.

## Consequences

- The styles of the main site are its own (`site/styles/year`); the Amiga and MSX sites keep `tokens.css` and `site.css` and do not change.
- `flowers.toml` holds the months as numbers beside the words; a test checks that they agree.
- A new Japanese character in a page needs `scripts/site-fonts.sh` again. A test finds the missing ones.
- The page is long to scroll on a desktop: a skip link, the menu and the End key go past the year.
