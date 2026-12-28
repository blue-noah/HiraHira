# 0054. The sites move from Cloudflare Pages to Workers

## Status

Accepted on 28 December 2026: the user asked for the move (issue #106). Changes where ADR 0015 publishes and what runs the endpoint of ADR 0034; the packages and the pages stay the same.

## Context

The three sites are Cloudflare Pages projects. Cloudflare recommends Workers with static assets for new projects and puts its new features there. Pages keeps working, so nothing forces the move and nothing justifies a site that is down during it.

Read in Cloudflare's documentation on 28 December 2026, and tried with Wrangler 4.173.1 on the published packages, 299 addresses compared one by one with the live sites:

- Files are free and unlimited, as on Pages. `_headers` and `_redirects` work the same way.
- `X-Content-Type-Options` and `Referrer-Policy`, which Pages adds by itself, are not there. Neither is `Access-Control-Allow-Origin: *`.
- The type of `.adf`, `.rom` and `.data` files, and of `SHA256SUMS`, is not known.
- With `not_found_handling = "404-page"` the 404 takes the headers of the path that was asked for: a missing file of `/v/` is "not found, keep it for a year". While a new version spreads over Cloudflare's network a browser can ask for a file that its location does not have yet, and the game would stay broken there.
- Pages adds the Web Analytics script to every page; Workers do not.
- Wrangler takes over a domain that already has a DNS record when it runs without a terminal, as in the CI.
- A Worker runs before the zone's cache, so the zone's Cache Rule for `/v/` and `/player-build/` no longer has anything to do: the files are cached by Workers.

## Decision

- **Three Workers,** `hirahira`, `hirahira-amiga` and `hirahira-msx`, configured in `web/cloudflare/main.toml`, `amiga.toml` and `msx.toml`. The deploy workflow publishes the packages the CI built, as before.
- **Files are served without running any code.** The code runs in two cases:
  - `/api/*` on the main site: `worker.js` calls the endpoint of ADR 0034, unchanged, with the same two datasets;
  - a path that matches no file: `files.js` answers with the site's `404.html`, status 404 and `Cache-Control: no-store`. `not_found_handling` stays unset for this reason.
- **`_headers` says what Pages added by itself,** and the types that are not known. `Access-Control-Allow-Origin` is left out: no page reads another site's files.
- **No logs** (`observability` off): they would hold the address of who calls the endpoint.
- **In two steps.** First the Workers are published next to the Pages projects, on their `workers.dev` addresses, which search engines are told to skip. When they have been checked there, the domains move one at a time, the MSX site first and the main one last. The Pages projects stay for a while, as the way back.
- **The Web Analytics script goes into the pages when the domains move,** not before: until then Pages adds its own, and visits would count twice.
- **The CI's token needs two more permissions:** Account › Workers Scripts › Edit, and Zone › Workers Routes › Edit on `keepcalm.fun` for the domains.

The MSX site's domain moved first, on 28 December 2026.

## Consequences

- `web/cloudflare/worker.test.mjs` tries the code with a mock of the files, and checks that the configurations and the headers keep what it counts on.
- A missing path now counts as a Worker request, among the 100,000 a day of the free plan that the endpoint already uses. Files do not count.
- Going back means publishing on Pages again: the packages do not change.
