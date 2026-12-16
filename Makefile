# Gli asset generati di HiraHira (ADR 0007, assets/build/amiga/README.md). Tutto gira in locale.
#
#   make assets        rifà in ordine i modelli in massima qualità, le riduzioni e i file dell'Amiga,
#                      e gli sfondi del desktop; FROST=simple sceglie la brina semplice
#   make masters       solo i modelli dei fiori e i font, con l'impronta dei modelli (serve la GPU)
#   make amiga-assets  solo gli asset, dai modelli che ci sono
#   make assets-check  rifà tutto in una cartella temporanea e dice quali file generati non
#                      corrispondono più a rig, dipinti e codice; esce con 1 se qualcosa è cambiato
#
# Il gioco per Amiga si compila con amiga/Makefile.

.PHONY: assets masters amiga-assets assets-check

assets:
	scripts/assets.sh masters
	scripts/assets.sh build

masters:
	scripts/assets.sh masters

amiga-assets:
	scripts/assets.sh build

assets-check:
	scripts/assets.sh check
