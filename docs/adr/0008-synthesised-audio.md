# 8. Audio sintetizzato nel codice

## Stato

Accettata. L'ADR 0014 la estende con un profilo sonoro per stagione e i suoni d'ambiente.

## Contesto

Il gioco deve essere rilassante e leggero, anche nel peso del binario, e girare un giorno su Amiga 1200 e MSX.

## Decisione

- Nessun campione registrato: musica ed effetti nascono da un sintetizzatore scritto da noi (crate `hirahira_audio`).
- La musica è generativa:
  - un tappeto di accordi lenti e una melodia pizzicata che passeggia nella scala pentatonica della stagione, a 66 battiti al minuto;
  - le tonalità sono re in primavera, sol in estate, la minore in autunno e mi minore in inverno.
- Gli eventi della partita diventano segnali (`Cue`):
  - spostamento e rotazione: un tocco leggero;
  - posa della coppia: un colpo sordo;
  - raffica: tre campane che salgono a ogni anello della catena;
  - brina: un luccichio;
  - campo pieno: il vento;
  - cambio di stagione: un accordo.
- Il `Synth` riserva la memoria alla creazione: nel thread dell'audio non alloca e non si blocca. Riceve i segnali da un canale.
- L'uscita usa `cpal` (`Speaker`), un adapter sottile escluso dalla copertura come il codice della GPU.
- Il tasto M toglie e rimette l'audio.

## Conseguenze

- L'audio non pesa nel binario.
- Lo stesso seme produce la stessa musica, così i test possono confrontarla.
- Su Linux la compilazione richiede le intestazioni ALSA (`libasound2-dev`).
