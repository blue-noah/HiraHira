# HiraHira's generated assets (ADR 0007, assets/build/amiga/README.md). Everything runs locally.
#
#   make assets        redoes in order the full-quality masters, the reductions and the Amiga files,
#                      and the desktop backgrounds
#   make masters       only the flower masters, with their fingerprint (needs the GPU)
#   make amiga-assets  only the assets, from the masters that are there
#   make assets-check  redoes everything in a temporary folder and says which generated files no
#                      longer match rigs, paintings and code; exits with 1 if something changed
#   make site          writes the websites' pages and blossom pictures in web/site, web/amiga and web/msx:
#                      Zola assembles them from site/ and the game's data (scripts/site.sh, plan
#                      docs/plans/site.md)
#   make site-check    says which files of the three sites differ from what it writes;
#                      exits with 1 if any do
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
	scripts/site.sh write

site-check:
	scripts/site.sh check
