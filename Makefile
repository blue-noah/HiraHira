# HiraHira's generated assets (ADR 0007, assets/build/amiga/README.md). Everything runs locally.
#
#   make assets        redoes in order the full-quality masters, the reductions and the Amiga files,
#                      and the desktop backgrounds; FROST=simple picks the simple frost
#   make masters       only the flower masters and the fonts, with the masters' fingerprint (needs the GPU)
#   make amiga-assets  only the assets, from the masters that are there
#   make assets-check  redoes everything in a temporary folder and says which generated files no
#                      longer match rigs, paintings and code; exits with 1 if something changed
#   make site          writes the website's pages and blossom pictures in web/site from the
#                      templates and the game's data (crates/hirahira_site, plan docs/plans/site.md),
#                      and the Amiga 1200 site's pages in web/amiga
#   make site-check    says which files of web/site and web/amiga differ from what the generator
#                      writes; exits with 1 if any do
#
# The Amiga game is built with amiga/Makefile.

.PHONY: assets masters amiga-assets assets-check site site-check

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
	cargo run -q --locked -p hirahira_site -- web/site web/amiga

site-check:
	cargo run -q --locked -p hirahira_site -- --check web/site web/amiga
