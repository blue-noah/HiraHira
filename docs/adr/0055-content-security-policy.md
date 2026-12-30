# 0055. A Content-Security-Policy on the three sites

## Status

Accepted on 30 December 2026.

## Context

The sites had no Content-Security-Policy: a script that found its way into a page could run, and send what it read anywhere. The pages carry their scripts inside, so the policy has to know them.

## Decision

- **Everything is forbidden, then what a page uses is allowed**: its own files, the scripts inside it by their SHA-256, WebAssembly, the statistics (ADR 0034) and, where there is, the script of the visits. No other site may frame the pages.
- **The fingerprints are written by the build.** `_headers` has a mark, `SCRIPTS`, and `web/cloudflare/policy.mjs` puts them in its place as the last step of the three builds. The deploy runs it again, after it has added the script of the visits.
- **Styles inside the pages are all allowed**: the pages set positions and colours in `style` attributes, which have no fingerprint.
- **The emulators' pages have a policy of their own**, wider: their packer writes scripts that start other scripts. They may still talk only to their own site.
- **The tests play under the policy.** `web/smoke/serve.mjs` sends it with a built site.
- **The browser game's files are asked for as soon as the browser says that it has WebGPU**, while it still looks for a GPU: `/play` asks for the code and the WebAssembly together, instead of one after the other.

## Consequences

- A page that loads something new, from another site or of another kind, needs the policy changed: the browser's console says which rule stopped it.
- Cloudflare ignores a line of `_headers` over 2,000 characters: `policy.mjs` stops the build before that.
- A browser with WebGPU and no GPU to offer downloads the game, about 1.4 MB, without playing it.
