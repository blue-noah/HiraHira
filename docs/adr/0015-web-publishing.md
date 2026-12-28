# 15. Web publishing on Cloudflare Pages

## Status

Accepted. Since 28 December 2026 the sites are Workers instead of Pages projects (ADR 0054), and the deploy's token has two more permissions.

## Context

The browser version must be reachable right away and by anyone, at `hirahira.keepcalm.fun`. The `keepcalm.fun` domain belongs to the author and already has its DNS on Cloudflare. The repository is private, so GitHub Pages would require a paid plan.

## Decision

- The browser version is published on **Cloudflare Pages**, in the `hirahira` project, with the custom domain `hirahira.keepcalm.fun`.
- The `deploy` workflow publishes it; it starts after every green CI run of a push to `main`. It rebuilds nothing: it takes the `hirahira-web` package produced and verified by the CI `web` job, that is exactly what CI has checked. If the merge touches nothing of the browser version, CI does not rebuild it and the workflow publishes nothing: the previous one stays online, and it is identical.
- The site has two pages, both in `web/site` and copied into `web/dist` by `scripts/build-web.sh`:
  - `/` is the presentation in English, indexable, with the manual and the 24 blossoms;
  - `/play` is the game, excluded from the index with `noindex`.

  `robots.txt`, `sitemap.xml` and the schema.org structured data (`VideoGame`) complete the site.
- The credentials are two repository secrets, `CLOUDFLARE_API_TOKEN` (with only the Cloudflare Pages: Edit permission) and `CLOUDFLARE_ACCOUNT_ID`. While they are missing, the workflow warns and does not publish.
- The rest of the domain is not touched:
  - `keepcalm.fun` stays free for other games or for a presentation page;
  - `www` stays the old site;
  - email stays on register.it.

- **Build version.** `hirahira.js` and `hirahira_bg.wasm` always go as a pair, because the names the JS calls in the wasm change with every build. `scripts/build-web.sh` puts them in `/v/<fingerprint>/`, where the fingerprint is the first 12 characters of the SHA-256 of the two files, and writes that address into the game page, `play.html`.
- **Cache.** `web/_headers` keeps the files in `/v/` in cache for a year and asks to revalidate only the page. Before, a browser could keep the old JS for 4 hours, combine it with the new wasm and stop with a `TypeError`.
- **Touch icon.** `web/_redirects` and `web/amiga/_redirects` serve `/apple-touch-icon.png` in place (status 200) at `/apple-touch-icon-precomposed.png`, which older iOS asks for first: on 19–21 December 2026 that address was one of the site's recurring 404s.

## Consequences

- Every merge into `main` goes online within a few minutes, even if it is halfway through a piece of work: `main` must always stay playable.
- The game is public from now on.
- Changing hosting means changing only the publishing step: the package stays the same.
