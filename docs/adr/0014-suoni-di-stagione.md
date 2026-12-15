# 14. Ogni stagione ha i suoi suoni

## Stato

Accettata. Estende l'ADR 0008.

## Contesto

Con l'ADR 0008 tra una stagione e l'altra cambiava solo la tonalità: tempo, timbri ed effetti restavano uguali tutto l'anno. Il passaggio di stagione era brusco, mentre lo sfondo si dissolve in 2 secondi. Il giocatore deve riconoscere la stagione anche a orecchio, e i fiori di stagione (piano `fiori-di-stagione.md`) rendono le stagioni ancora più importanti.

## Decisione

- Un profilo per stagione (`SeasonSound`) raccoglie tonalità, tempo, timbro della melodia, timbri degli effetti e suoni d'ambiente:

| | Primavera | Estate | Autunno | Inverno |
| --- | --- | --- | --- | --- |
| Tonalità e tempo | re maggiore, 72 | sol maggiore, 66 | la minore, 60 | mi minore, 63 |
| Melodia | koto | flauto | koto grave, più rado | celesta |
| Atterraggio | colpo morbido | goccia nell'acqua | legno | colpo ovattato sulla neve |
| Raffica e cambio di stagione | campane, accordo di koto | fūrin | legni (mokkin) | celesta e sonagli |
| Ambiente | uccellini | cicale | grilli (suzumushi) | vento e una campana lontana |

- I sonagli suonano solo nella stagione invernale del gioco, non nel dicembre reale, e solo sugli eventi di premio: raffica, campo pieno, cambio di stagione. Nessuna melodia riconoscibile: il Natale si evoca con il timbro.
- Le cicale suonano solo d'estate.
- I suoni d'ambiente sono rari e quieti, hanno 8 voci tutte loro, così non tolgono mai una voce alla musica, e si possono spegnere. L'interruttore è la riga Ambience del menu, con l'uccellino che si addormenta quando sono spenti, ed è ricordato da `SettingsStore` (ADR 0013).
- Al cambio di stagione il tappeto e l'ambiente della stagione che finisce sfumano in 2 secondi, quanto lo sfondo, mentre entra l'accordo della nuova.
- I timbri nuovi (celesta, fūrin, legno, flauto, cinguettio, sonaglio, grillo, cicala) sono sintetizzati come gli altri: niente campioni, niente allocazioni nel thread dell'audio.

## Conseguenze

- Le arene potranno avere profili propri senza cambiare la struttura. Per ora ogni stagione del catalogo sceglie uno dei quattro profili (`Sound`), e la partita comincia nella stagione vera di oggi (ADR 0022): a dicembre, nel giardino giapponese, i sonagli si sentono anche nel dicembre reale.
- Un test tiene il volume medio delle quattro stagioni entro 1 dB dalla media.
- L'esempio `listen` registra 45 secondi per stagione in WAV, per ascoltare senza giocare.
