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
- A Worker takes a domain in two ways. A **custom domain** makes its own DNS record, and refuses a name that has one: Wrangler asks to replace it when it runs without a terminal, as in the CI, but with our token, which cannot edit the DNS, Cloudflare answered with error 100117 and the site stayed on Pages. A **route** puts the Worker in front of the record that is there, with the Workers Routes permission alone.
- A Worker runs before the zone's cache, so the zone's Cache Rule for `/v/` and `/player-build/` no longer has anything to do: the files are cached by Workers.

## Decision

- **Three Workers,** `hirahira`, `hirahira-amiga` and `hirahira-msx`, configured in `web/cloudflare/cloudflare.config.ts`, one for each mode. The deploy workflow publishes the packages the CI built, as before.
- **Files are served without running any code.** The code runs in two cases:
  - `/api/*` on the main site: `worker.js` calls the endpoint of ADR 0034, unchanged, with the same two datasets;
  - a path that matches no file: `files.js` answers with the site's `404.html`, status 404 and `Cache-Control: no-store`. `notFoundHandling` stays unset for this reason.
- **`_headers` says what Pages added by itself,** and the types that are not known. `Access-Control-Allow-Origin` is left out: no page reads another site's files.
- **No logs** (`observability` off): they would hold the address of who calls the endpoint.
- **In two steps.** First the Workers are published next to the Pages projects, on their `workers.dev` addresses, which search engines are told to skip. When they have been checked there, the domains move one at a time, the MSX site first and the main one last. The Pages projects stay for a while, as the way back.
- **The Web Analytics script goes into the pages when the domains move,** not before: until then Pages adds its own, and visits would count twice. The deploy adds it to the package (`web/cloudflare/visits.mjs`), so that the pages the CI opens count nothing. The MSX site never had it. Since 29 December 2026 (issue #265) the pages ask for it only without Do Not Track and Global Privacy Control, as they say, and `/status`, which says that nothing is sent, does not have it. Since 1 January 2027 every visit is counted, on the MSX site too: the script has no cookie and follows nobody, and the few visits of these sites were counted short. Do Not Track and Global Privacy Control still stop the notes of ADR 0034, and `/statistics` tells the two apart.
- **The CI's token needs two more permissions:** Account › Workers Scripts › Edit, and Zone › Workers Routes › Edit on `keepcalm.fun` for the domains.
- **The domains move with a route,** `<domain>/*`: the DNS does not change, so there is no moment without a site, and removing the route goes back to Pages. The DNS record still leads to the Pages project, which no longer answers. Before a Pages project is deleted, its domain has to become a custom domain of the Worker: its record is deleted by hand, then the Worker is published.

The MSX site's domain moved first, on 28 December 2026: 64 requests during the deploy, all answered. The Amiga site and the main one followed on the same day.

On 1 January 2027 the three domains became custom domains of their Workers, for the certificates. The old ones belonged to the Pages projects, which renew them with a file that the certificate authority asks for under `/.well-known/acme-challenge/`, and since the domains moved the Workers answer there, with a 404. The zone's own certificate covers only one level, so Amiga and MSX could have been left without one in February. With a custom domain Cloudflare issues a certificate for the domain and for the names under it, and renews it through the DNS. The old records, each a CNAME to its `pages.dev` address, had to be deleted first: about seven seconds without a record for each domain. The Pages projects no longer do anything for the domains.

Since 1 January 2027 the deploy uses `cf`, the tool Cloudflare now recommends, instead of Wrangler. `cf` publishes what a build tool has put together, so Cloudflare's Vite plugin copies the package next to its Worker, without changing it: `cf build --mode amiga`, then `cf deploy --prebuilt`. The versions are in `web/cloudflare/package-lock.json`.

## Consequences

- `web/cloudflare/worker.test.mjs` tries the code with a mock of the files, and checks that the configurations and the headers keep what it counts on.
- A missing path now counts as a Worker request, among the 100,000 a day of the free plan that the endpoint already uses. Files do not count.
- Going back means removing the route and the custom domain, and putting back the CNAME to the project's `pages.dev` address: the Pages project answers again, with the last version it was given. To publish there again, the deploy of ADR 0015 is in the history of `.github/workflows/deploy.yml`.
