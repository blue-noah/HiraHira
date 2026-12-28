# HiraHira's generated assets (ADR 0007, assets/build/amiga/README.md). Everything runs locally.
#
#   make assets        redoes in order the full-quality masters, the reductions and the Amiga files
#   make masters       only the flower masters, with their fingerprint (needs the GPU)
#   make amiga-assets  only the assets, from the masters that are there
#   make assets-check  redoes everything in a temporary folder and says which generated files no
#                      longer match rigs, paintings and code; exits with 1 if something changed
#   make site          writes the websites' pages and blossom pictures in web/site, web/amiga and web/msx:
#                      Zola assembles them from site/ and the game's data (scripts/site.sh, plan
#                      docs/plans/site.md)
#   make site-check    says which files of the three sites differ from what it writes;
#                      exits with 1 if any do
#   make lighthouse    measures the pages of the three sites with Lighthouse, on a simulated phone; with
#                      URL="https://… https://…" the pages at those addresses, with DESKTOP=1 as on a
#                      computer. The reports are left in web/lighthouse/reports
#
# The Amiga game is built with amiga/Makefile.

.PHONY: assets masters amiga-assets assets-check site site-check lighthouse

assets:
	scripts/assets.sh masters
	scripts/assets.sh build

masters:
	scripts/assets.sh masters

amiga-assets:
	scripts/assets.sh build

assets-check:
	scripts/assets.sh check

site:
	scripts/site.sh write

site-check:
	scripts/site.sh check

# Playwright's Chromium, from the smoke test, is the browser of both.
lighthouse: web/smoke/node_modules web/lighthouse/node_modules
	node web/lighthouse/lighthouse.mjs $(if $(DESKTOP),--desktop) $(URL)

web/%/node_modules: web/%/package-lock.json
	npm ci --prefix web/$* --no-audit --no-fund
	touch $@
