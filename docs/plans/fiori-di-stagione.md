# Piano: fiori di stagione, difficoltà e arene

Obiettivo dell'utente: "i fiori che scendono devono essere di stagione. Ogni stagione ha il suo set di 2, 3, 4, 5, 6, 7 fiori, in funzione del livello di difficoltà. Poi faremo anche arene in posti del mondo differenti, dove fiori e stagioni sono funzione del posto del mondo." Il massimo è poi sceso a 6.

Questo piano sostituisce "fiori dal mondo", che teneva un giardino fisso per tutta la partita. Si costruisce sopra i fiori vettoriali dell'ADR 0010 e del piano `animazioni-vettoriali.md`: un fiore è un insieme di dati del rig, non una tavola dipinta.

**In sintesi.**

- Il core vede solo 6 **posti** astratti. Quale fiore occupa un posto lo decide il catalogo, in base all'arena e alla stagione mostrata.
- Ogni posto ha un **colore fisso** in tutte le stagioni e in tutte le arene. Il colore dice al giocatore quali fiori si uniscono; la forma racconta la stagione.
- Al **cambio di stagione** ogni fiore del campo diventa il fiore dello stesso posto nella stagione nuova, con un'onda di vento.
- La **difficoltà** ha due impostazioni separate: quanti fiori sono in gioco (da 2 a 6) e la velocità di discesa (5 livelli).
- Le **arene** sono luoghi del mondo con le loro stagioni, da 2 a 6, e i loro fiori. La prima è il giardino giapponese di oggi.

## 1. Decisioni prese

Tutte dell'11 dicembre 2026.

| Tema | Decisione |
| --- | --- |
| Fiori per stagione | da 2 a 6, scelti dal giocatore; il massimo è 6, non 7 |
| Colori dei posti | rosa, cremisi, viola, giallo, blu, bianco. Il blu sostituisce la menta della giada: i fiori menta veri sono pochi e si confondono con il verde degli sfondi. La lavanda si sposta verso il viola per restare distinta dal blu. L'arancio è tolto |
| Pezzi di stagione | ammessi anche pezzi che non sono fiori, come foglie e bacche, per l'inverno e la stagione secca |
| Fiori legati al lutto | higanbana e crisantemo restano nel catalogo giapponese, disegnati come botanica e senza contesto funebre |
| Difficoltà | due impostazioni indipendenti nel menu: numero di fiori e velocità |
| Ordine di entrata | giallo, blu, cremisi, bianco, rosa, viola (sezione 2) |

## 2. Il concetto

### Posti, colori e ordine di entrata

Il core sceglie già i fiori di ogni coppia tra i primi N tipi della lista (`Varieties::active`). Con N fiori si gioca con i primi N posti. Ogni prefisso della lista, da 2 a 6, deve quindi essere leggibile da solo.

L'ordine di entrata:

| Posto | Colore | Perché in questa posizione |
| --- | --- | --- |
| 1 | giallo | chiaro e caldo |
| 2 | blu | opposto al giallo per tinta e luminosità; giallo e blu restano distinti anche per chi non distingue rosso e verde |
| 3 | cremisi | scuro e caldo, lontano da entrambi |
| 4 | bianco | il più chiaro, neutro |
| 5 | rosa | tra il bianco e il cremisi: si distingue per tinta e luminosità, entra quando il giocatore è già esperto |
| 6 | viola | il più vicino agli altri, al blu e al rosa: entra per ultimo, solo al livello più difficile |

Oggi la partita parte con sakura, camelia, glicine e forsizia e aggiunge la giada. Con questo ordine la partita a 4 fiori diventa giallo, blu, cremisi e bianco.

### Il cambio di stagione

Se i fiori posati restassero quelli della stagione vecchia, nel campo convivrebbero due set, fino a 12 tipi. Per evitarlo:

- **Nel core** non cambia nulla: un posto resta lo stesso posto.
- **A schermo** un'onda di vento attraversa il campo da sinistra a destra in circa 40 tick. Ogni fiore si chiude a bocciolo (apertura e scala scendono), cambia forma, e si riapre come fiore della stagione nuova, con un ritardo per colonna.
- **Il colore del posto non cambia**, quindi i gruppi già quasi completi restano riconoscibili durante tutta l'onda.
- **Le anteprime e la coppia in discesa** cambiano con la stessa onda.

La trasformazione usa l'apertura dei petali e la scala del piano `animazioni-vettoriali.md`. Alla scena serve solo sapere, per ogni fiore e per le anteprime, se disegnare la stagione nuova o la precedente (ADR 0018).

### La difficoltà

| Impostazione | Valori | Nelle regole |
| --- | --- | --- |
| Fiori in gioco | da 2 a 6 | `Varieties { initial: N, max: N, add_one_every_seasons: 0 }`. Il numero resta fisso per tutta la partita |
| Velocità | 5 livelli, da "brezza" a "tempesta" | un preset di `Speed`: velocità iniziale, velocità massima, passo e ritmo dell'accelerazione. Il livello 3 è la velocità di oggi (48 tick per riga all'inizio, 12 al massimo) |

Le due impostazioni sono indipendenti: 25 combinazioni, tutte valide per `Rules::validate`. Il punteggio per ora non dipende dalla difficoltà; se un giorno si confronteranno i punteggi tra giocatori servirà un moltiplicatore.

### Le regole di leggibilità di ogni set

Valgono per ogni stagione di ogni arena. Il catalogo le verifica nei test (sezione 5).

1. **6 sagome diverse per stagione**, prese da una tassonomia fissa:

   | Sagoma | Esempi |
   | --- | --- |
   | stella tonda: 5 petali larghi, piatta | ciliegio, susino |
   | rosetta piena: petali a strati | camelia, peonia |
   | grappolo o spiga | glicine, lavanda |
   | stella appuntita: petali stretti | forsizia |
   | campana pendula | mughetto |
   | trombetta: corona al centro di una stella | narciso |
   | coppa: da 4 a 6 petali raccolti | loto, tulipano |
   | disco raggiato: cuore grande e raggi | girasole, cosmo |
   | pompon: sfera di fiorellini | ortensia, crisantemo a pompon |
   | forma unica: al massimo una per stagione | higanbana, iris, ciclamino |
   | pezzo di stagione: foglia o bacche | acero, nanten |

2. **Colori distinti anche senza colori.** Il colore del posto è una famiglia, non un solo valore: ogni fiore ha la sua sfumatura, ma resta nella famiglia. In scala di grigi e nelle simulazioni di protanopia, deuteranopia e tritanopia ([Machado, Oliveira e Fernandes, 2009](https://www.inf.ufrgs.br/~oliveira/pubs_files/CVD_Simulation/CVD_Simulation.html)) ogni coppia di posti resta sopra una distanza minima.
3. **Ogni prefisso è leggibile:** i primi 2, 3, 4, 5 e 6 posti di ogni stagione rispettano le regole 1 e 2 da soli.
4. **Uno stile solo:** forme vettoriali con le pennellate dello shader (ADR 0010). Cambia la botanica, non la direzione artistica.
5. **Originalità:** fiori veri disegnati nello stile di HiraHira, senza riferimenti a personaggi o forme di altri giochi del genere.

## 3. Il catalogo del giardino giapponese

La prima arena è il giardino giapponese di oggi, con le sue 4 stagioni. Il clima di riferimento è quello di Kyoto e Tokyo.

Ricerca dell'11 dicembre 2026. Ogni stagione elenca i posti nell'ordine di entrata. I "kigo" sono le parole di stagione della poesia giapponese: dicono a quale stagione la tradizione associa un fiore.

#### Primavera

| Posto | Fiore | Specie | Fioritura | Sagoma | Note |
| --- | --- | --- | --- | --- | --- |
| giallo | [rengyō](https://ja.wikipedia.org/wiki/レンギョウ), forsizia | *Forsythia suspensa* | marzo–aprile | stella appuntita, 4 lobi profondi | il fiore di oggi |
| blu | [nemofila](https://ja.wikipedia.org/wiki/ネモフィラ) | *Nemophila menziesii* | aprile | coppa | originaria della California, ma ormai un'immagine della primavera giapponese |
| cremisi | [botan](https://ja.wikipedia.org/wiki/ボタン_(植物)), peonia arborea | *Paeonia suffruticosa* | aprile–maggio | rosetta piena | si disegna la forma doppia; come kigo è d'estate |
| bianco | [asebi](https://ja.wikipedia.org/wiki/アセビ) | *Pieris japonica* | marzo–maggio | campana pendula | autoctona, kigo di primavera, legata a Nara. Poche campanelle grandi, per non confonderla con il grappolo del glicine |
| rosa | [sakura](https://ja.wikipedia.org/wiki/ソメイヨシノ) Somei-yoshino | *Prunus × yedoensis* | fine marzo–aprile | stella tonda | il fiore di oggi |
| viola | [fuji](https://ja.wikipedia.org/wiki/フジ_(植物)), glicine | *Wisteria floribunda* | aprile–giugno | grappolo | il fiore di oggi, con il colore spostato verso il viola |

#### Estate

| Posto | Fiore | Specie | Fioritura | Sagoma | Note |
| --- | --- | --- | --- | --- | --- |
| giallo | [himawari](https://ja.wikipedia.org/wiki/ヒマワリ), girasole | *Helianthus annuus* | estate–inizio autunno | disco raggiato | originario del Nord America |
| blu | [ajisai](https://ja.wikipedia.org/wiki/アジサイ), ortensia | *Hydrangea macrophylla* | giugno–luglio | pompon | è blu nei terreni acidi e rosa negli altri: si disegna blu |
| cremisi | [sarusuberi](https://ja.wikipedia.org/wiki/サルスベリ), lagerstroemia | *Lagerstroemia indica* | luglio–ottobre | grappolo, a pannocchia | — |
| bianco | [kuchinashi](https://ja.wikipedia.org/wiki/クチナシ), gardenia | *Gardenia jasminoides* | giugno–luglio | rosetta piena | in natura ha 6 lobi: si disegna la forma doppia (yae) |
| rosa | [hasu](https://ja.wikipedia.org/wiki/ハス), loto | *Nelumbo nucifera* | luglio–agosto | coppa | — |
| viola | [hanashōbu](https://ja.wikipedia.org/wiki/ハナショウブ), iris giapponese | *Iris ensata* | giugno | forma unica | — |

#### Autunno

| Posto | Fiore | Specie | Fioritura | Sagoma | Note |
| --- | --- | --- | --- | --- | --- |
| giallo | [kiku](https://ja.wikipedia.org/wiki/キク), crisantemo | *Chrysanthemum × morifolium* | autunno | pompon | botanica, senza contesto funebre |
| blu | [rindō](https://ja.wikipedia.org/wiki/リンドウ), genziana | *Gentiana scabra* | settembre–novembre | campana rivolta in alto | — |
| cremisi | [higanbana](https://ja.wikipedia.org/wiki/ヒガンバナ), giglio ragno rosso | *Lycoris radiata* | metà settembre | forma unica | botanica, senza contesto funebre |
| bianco | [shūmeigiku](https://ja.wikipedia.org/wiki/シュウメイギク), anemone giapponese | *Anemone hupehensis* var. *japonica* | autunno | stella tonda | la forma base è rosso-viola; la bianca è una varietà diffusa |
| rosa | [kosumosu](https://ja.wikipedia.org/wiki/コスモス), cosmo | *Cosmos bipinnatus* | autunno | disco raggiato | originario delle Americhe |
| viola | [hagi](https://ja.wikipedia.org/wiki/ハギ), lespedeza | *Lespedeza* | luglio–ottobre | grappolo | — |

#### Inverno

Pochi fiori aprono davvero tra dicembre e febbraio: due posti sono pezzi di stagione e alcuni fiori sono di fine inverno.

| Posto | Fiore | Specie | Fioritura | Sagoma | Note |
| --- | --- | --- | --- | --- | --- |
| giallo | [fukujusō](https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html) | *Adonis ramosa* | gennaio–marzo | coppa | fiore del Capodanno |
| blu | [ryū no tama](https://ja.wikipedia.org/wiki/ジャノヒゲ): le bacche del ryū no hige | *Ophiopogon japonicus* | inverno | pezzo di stagione: grappolo di bacche | kigo d'inverno, tappezzante comune nei giardini; i mesi di maturazione sono da verificare |
| cremisi | [kantsubaki](https://ja.wikipedia.org/wiki/サザンカ), camelia d'inverno, per esempio 'Shishigashira' | *Camellia sasanqua* × *japonica* | dicembre–febbraio ([calendario](https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html)) | rosetta piena | kigo d'inverno; la *Camellia japonica* fiorisce da febbraio ad aprile ed è kigo di primavera |
| bianco | [suisen](https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html), narciso | *Narcissus tazetta* var. *chinensis* | fine dicembre–marzo | trombetta | — |
| rosa | [ume](https://ja.wikipedia.org/wiki/ウメ), susino | *Prunus mume* | gennaio–marzo; a Tokyo i primi fiori tra fine gennaio e inizio febbraio | stella tonda | — |
| viola | [habotan](https://ja.wikipedia.org/wiki/ハボタン), cavolo ornamentale | *Brassica oleracea* var. *acephala* | le foglie si colorano con il freddo | pezzo di stagione: rosetta di foglie, forma unica | kigo d'inverno, selezionato in Giappone nel periodo Edo, usato per il Capodanno |

#### Scartati dopo la verifica

| Fiore | Motivo |
| --- | --- |
| suzuran, mughetto giapponese | fiorisce a maggio–giugno ed è poco tipico dei giardini di Kyoto e Tokyo ([Convallaria majalis](https://en.wikipedia.org/wiki/Convallaria_majalis)) |
| ciclamino | mediterraneo, arrivato in Giappone in era Meiji; come kigo è di primavera ([シクラメン](https://ja.wikipedia.org/wiki/シクラメン)) |
| yukiwarisō | fiorisce a fine marzo–aprile ed è quasi sempre bianco sul versante del Pacifico ([ミスミソウ](https://ja.wikipedia.org/wiki/ミスミソウ)) |
| tsubaki, *Camellia japonica* | fiorisce da febbraio ad aprile ed è kigo di primavera ([ヤブツバキ](https://ja.wikipedia.org/wiki/ヤブツバキ)): l'inverno usa la kantsubaki |

In ogni stagione le 6 sagome sono diverse, e lo restano in ogni prefisso.

Le fonti valgono per la stagione di fioritura e il colore. I disegni restano stilizzati, ma stagione, colore e forma dei petali devono essere giusti.

Note per il disegno, dal piano precedente:

- in Giappone la camelia (anche la kantsubaki) che cade intera ricorda una testa mozzata ([Camellia japonica](https://en.wikipedia.org/wiki/Camellia_japonica)): nel vento si disperde in petali, non cade intera;
- il ciliegio fu usato dalla propaganda militarista nella seconda guerra mondiale ([Cherry blossom](https://en.wikipedia.org/wiki/Cherry_blossom)): niente immagini belliche;
- higanbana e crisantemo restano botanica: niente tombe, incenso o contesto funebre.

## 4. Le arene

Un'arena è un luogo del mondo. Porta con sé:

- le sue stagioni, da 2 a 6: 4 nei climi temperati, secca e piovosa ai tropici, le 6 *ṛtu* della tradizione indiana; nell'emisfero australe sono sfasate di sei mesi;
- per ogni stagione: 6 fiori o pezzi di stagione, uno per colore, con le regole della sezione 2;
- per ogni stagione: lo sfondo, la tinta della luce, le particelle (petali, foglie, neve, pioggia monsonica) e la tonalità della musica. L'audio cambia già tonalità con la stagione (ADR 0008);
- la stagione iniziale: quella vera del luogo nel giorno in cui si gioca. Un 11 dicembre Kyoto è in inverno e Città del Capo in estate.

La scelta dell'arena avviene da un atlante a punti: continenti stilizzati, niente bandiere né confini.

### Materiale di partenza

Il piano precedente aveva già ricercato, con le fonti, un fiore emblematico per stagione in 7 regioni. Non bastano per 6 posti per stagione, ma sono il punto di partenza di ogni arena:

| Arena | Fiori già ricercati |
| --- | --- |
| Mediterraneo | mandorlo, papavero, lavanda, ciclamino, ginestra |
| Europa del Nord e centrale | bucaneve, narciso, fiordaliso, brugo, tulipano |
| Africa australe | protea regale, dimorfoteca, agapanto, kniphofia, strelitzia |
| Asia meridionale e sud-orientale | sampaguita, cassia fistula, loto, ninfea blu, ibisco |
| Australia e Polinesia | acacia dorata, waratah, campanula reale, epacris, tiare |
| Nord America | lupino del Texas, trillium bianco, girasole, dalia, stella di Natale |
| Sud America | ipê giallo, cattleya, Victoria amazonica, copihue, passiflora |

Ogni arena si completa in una PR sua, con ricerca e fonti, e passa una revisione da parte di qualcuno della regione prima dell'uscita.

Per il Mediterraneo c'è già il brief dei quattro dipinti, con le fonti: `assets/art/mediterraneo-brief.md`. È un uliveto a terrazze sul mare. La ricerca ha corretto un'idea di partenza: il ciclamino selvatico più diffuso, *Cyclamen hederifolium*, fiorisce da fine estate all'autunno, non d'inverno.

### Fiori da maneggiare con cura nelle altre arene

La decisione sul lutto riguarda il giardino giapponese. Per le altre arene restano le cautele già ricercate:

| Fiore | Cautela |
| --- | --- |
| Giglio fiammante *Gloriosa superba* | velenoso, protetto in Zimbabwe, simbolo delle Tigri Tamil ([Gloriosa superba](https://en.wikipedia.org/wiki/Gloriosa_superba)): escluso |
| Patujú *Heliconia rostrata* | la sua bandiera è un simbolo politico in Bolivia ([bandiera del patujú](https://en.wikipedia.org/wiki/Flag_of_the_patujú_flower)): escluso, per la Bolivia la cantuta |
| Loto blu egizio *Nymphaea caerulea* | psicoattivo, illegale in alcuni paesi ([Nymphaea caerulea](https://en.wikipedia.org/wiki/Nymphaea_caerulea)): escluso |
| Calla *Zantedeschia aethiopica* | distintivo repubblicano irlandese ([Easter Lily](https://en.wikipedia.org/wiki/Easter_Lily_(badge))): escluso |
| Papavero | simbolo dei caduti nel Commonwealth: si disegna come fiore di campo, mai come la spilla |
| Fiordaliso | simbolo pangermanista in Austria: si associa solo all'Estonia |
| Tulipano rosso | simbolo dei martiri in Iran: mai associato all'Iran |
| Loto | simbolo di un partito in India: niente etichetta "fiore nazionale dell'India" |
| Girasole | simbolo della resistenza ucraina dal 2022: si presenta come fiore nativo del Nord America |
| Rosa rossa | simbolo socialista e laburista ([Fist and rose](https://en.wikipedia.org/wiki/Fist_and_rose)) |
| Frangipani, cempasúchil | fiori dei cimiteri e dei morti in Asia sud-orientale e in Messico |

## 5. Architettura

### Principio: la regola non conosce la pelle

| Strato | Cosa sa | Cosa non sa |
| --- | --- | --- |
| `hirahira_core` | 6 posti astratti, quanti sono in gioco, quante stagioni sono passate | quali fiori, quale arena, quale stagione si vede |
| `hirahira_garden` (nuovo) | il catalogo: arene, stagioni, fiori, colori, sagome, dati del rig, fonti | come si disegna un fiore |
| `hirahira_game` | l'arena della sessione, la stagione mostrata, quale fiore disegnare per ogni posto, il cambio di stagione, le impostazioni | la GPU, i file |
| `hirahira_render`, `hirahira_audio` | come si disegna un rig e come suona una stagione | le regole |
| `hirahira` (composition root) | dove si salvano le impostazioni su ogni piattaforma, il menu | — |

Arena e stagione mostrata non entrano mai nel core: le partite restano "regole + seme + pulsanti", e il determinismo è intatto.

### Modifiche per crate

**`hirahira_core`**

- `Blossom` diventa `Variety`, con 6 valori ordinali; `Cell::Blossom(Variety)` resta. `Rules::validate` accetta fino a 6 tipi.
- Il linguaggio dei test del campo passa da `s c w f j` a lettere neutre.
- Con le regole di oggi la partita di riferimento resta identica.
- Con le arene `Season` è uscita dal core (passo 6, ADR 0022): il core conta le stagioni passate, e la presentazione mostra `arena.seasons[(iniziale + passate) % numero]`.

**`hirahira_garden` (nuovo crate)**

- `no_std`, senza allocazioni, dati `const`; dipende solo da `hirahira_core`.
- `Arena`, `SeasonSet` (6 fiori nell'ordine dei posti, sfondo, tinta, particelle), `Flower` (nome, specie, sagoma, colori, dati del rig, fonte), `Silhouette`.
- I dati del rig (forme dei petali, numero, strati, centro) stanno qui; il tassellatore e lo shader restano nel renderer. Il passo 3 del piano `animazioni-vettoriali.md` mette quindi i 5 fiori di oggi nel formato del catalogo.
- I test verificano le regole di leggibilità: sagome diverse, distanza dei colori anche nelle simulazioni di daltonismo, prefissi leggibili, colori del posto nella famiglia giusta.

**`hirahira_game`**

- `Session::new(rules, seed, arena, start_season)`.
- Il presenter traduce ogni posto nel fiore della stagione mostrata e anima il cambio di stagione.
- Le impostazioni (`Settings`: fiori, velocità, arena) producono le `Rules` della partita.
- Nuova porta `SettingsStore`, con `load` e `save`, per ricordare le scelte.

**`hirahira` (composition root)**

- Lo schermo del menu prima della partita.
- Gli adapter di `SettingsStore`: un file nella cartella dell'applicazione su macOS, `localStorage` nel browser. Il browser richiede `web-sys` come dipendenza diretta: c'è già tra le dipendenze di wgpu e winit, ma va aggiunto all'ADR 0006.

### ADR nuove

| ADR | Decisione |
| --- | --- |
| 0011 Posti astratti nel core | il core conosce 6 tipi senza nome; fiori, colori e arene stanno fuori, e non entrano mai nelle regole né negli input |
| 0012 Catalogo in codice | `hirahira_garden` è l'unica fonte di verità per fiori, stagioni e arene, con le regole di leggibilità come test |
| 0013 Impostazioni e salvataggio | difficoltà in due impostazioni; porta `SettingsStore` con un adapter per piattaforma |

## 6. Il menu

All'inizio il gioco non disegnava testo, quindi il menu parlava solo per immagini. Ora ogni riga ha il nome e il valore scritti in inglese, con le lettere di EB Garamond (ADR 0021), e le immagini restano sotto, come illustrazione. Si usa con la tastiera, con il mouse o al tocco.

| Riga | Cosa mostra | Come si sceglie |
| --- | --- | --- |
| Fiori | la fila dei 6 fiori della stagione; quelli in gioco sono aperti e illuminati, gli altri chiusi a bocciolo | frecce sinistra e destra, da 2 a 6 |
| Velocità | un petalo che cade lungo una colonna, più o meno in fretta, e da 1 a 5 foglie | frecce sinistra e destra |
| Arena (Garden) | l'atlante a punti, solo con più di un'arena | frecce sinistra e destra, o un punto dell'atlante |
| Suoni d'ambiente | un uccellino sul ramo, che si addormenta quando sono spenti (ADR 0014) | frecce sinistra e destra, o invio |
| Suono | solo il valore, On o Off: come M | frecce sinistra e destra, o invio |
| Gioca | una coppia di fiori che scende | invio |

Le scelte si salvano subito e tornano alla partita successiva.

**Com'è fatto (passo 5).**

- Il menu è un secondo rotolo appeso davanti alla partita in pausa, nello stile dell'ADR 0016: seta, bastone, rullo e cordino del campo, e al posto del campo una carta washi. Si srotola dall'alto quando si apre e si arrotola quando si chiude.
- In alto il titolo, HiraHira, tenue. Le righe, dall'alto: Blossoms, Pace, Ambience, Sound, Play. Con più di un'arena c'è anche Garden, tra Pace e Ambience (passo 6).
- La riga scelta ha le parole piene, mentre quelle delle altre righe sono sbiadite, i segni ‹ › attorno al valore, una velatura appena tinta del colore del cordino e, a sinistra, il fiorellino della stagione del divisore, che scivola da una riga all'altra. I fiori della riga scelta fremono e prendono un filo di luce; le foglie ondeggiano.
- I fiori in gioco si aprono e quelli fuori si chiudono a bocciolo piano, con il rig dei fiori.
- Il petalo cade lungo la sua colonna come cadrebbe una coppia di quel livello per due righe e mezza: alla velocità di sempre in 2 secondi.
- L'uccellino è un mejiro. Si addormenta in un paio di secondi: si fa una palla di piume più grigia, con la testa girata sotto l'ala, niente canto, e dietro di lui sorge una falce di luna.
- La carta si stringe attorno alle immagini; mentre il menu è aperto la tavoletta svanisce quasi del tutto. Su un telefono in verticale il rotolo cresce fino a quasi tutta la larghezza.
- La coppia di "gioca" entra dall'alto della sua colonna e si posa; ogni volta sono due fiori diversi tra quelli in gioco.
- Il menu compare all'avvio, sulla riga "gioca": basta un invio per giocare. Esc lo apre durante la partita, sempre sulla riga "gioca", e lo richiude.
- Al tocco si tocca direttamente la scelta, un segno ‹ › o un valore, e un tocco lungo apre il menu durante la partita. Con il mouse il passaggio sceglie la riga e il clic fa ciò che fa un tocco (ADR 0020).
- Lo stato sta in `hirahira_game::Menu`, puro e testato, con il tocco; il disegno nel modulo `menu` del renderer.

## 7. Roadmap

Ogni passo è una PR che passa il quality gate dell'ADR 0005. I passi si intrecciano con quelli del piano `animazioni-vettoriali.md` (indicati come "AV").

| # | PR | Dipende da | Contenuto | Criteri di accettazione |
| --- | --- | --- | --- | --- |
| 1 | Posti astratti | — | `Blossom` → `Variety` a 6 valori, DSL dei test, ADR 0011 | partita di riferimento identica; snapshot identico |
| 2 | Catalogo | AV 3 | `hirahira_garden` con il giardino giapponese, 4 stagioni × 6 fiori, regole di leggibilità come test; ADR 0012 | test delle regole sul catalogo; snapshot delle 4 stagioni approvato dall'utente |
| 3 | Cambio di stagione | 2, AV 4 | il presenter disegna i fiori della stagione e anima la trasformazione | test del presenter; snapshot del cambio approvato |
| 4 | Impostazioni | 1 | `Settings` → `Rules`, 5 preset di velocità, porta `SettingsStore` e adapter; ADR 0013 | 25 combinazioni valide; impostazioni che sopravvivono al riavvio su macOS e nel browser |
| 5 | Menu | 4, AV 3 | lo schermo delle scelte senza testo | test del menu nel livello applicazione; prova a mano su macOS e nel browser |
| 6 | Arene | 3 | `Season` fuori dal core, arena nel catalogo, stagione iniziale reale, atlante | test della stagione iniziale per emisfero; partita di riferimento identica |
| poi | Un'arena per PR | 6 | 6 fiori per stagione, sfondi, tinte, particelle, musica, fonti | regole di leggibilità passate; revisione culturale; snapshot approvato |

**Stato.** Il passo 1 è in #13, il 4 in #15, il 2 nella PR "Catalogo", il 5 nella PR "Menu". Nel passo 2:

- `hirahira_garden` contiene il giardino giapponese della sezione 3, con un rig disegnato per ognuno dei 24 fiori, e i dati del rig spostati dal renderer (ADR 0012);
- le soglie delle regole di leggibilità sono: almeno 14 in Oklab × 100 a colori normali, almeno 7 nelle tre simulazioni di Machado e almeno 6 di luminosità, per ogni coppia di posti di ogni prefisso;
- il renderer disegna il fiore della stagione mostrata;
- la luce della stagione e il colore dei petali in volo vengono dal catalogo; gli sfondi restano nel renderer finché l'arena è una sola.

Il passo 3 è nella PR "Cambio di stagione" (ADR 0018):

- l'onda parte con la sfumatura di sfondo e musica e attraversa il campo in 40 tick, poi la tavoletta;
- ogni fiore si chiude a bocciolo in 14 tick, cambia forma e si riapre in 24, e non torna mai alla stagione vecchia, nemmeno se la coppia corre più veloce del vento o un fiore cade;
- circa un fiore su tre lascia un petalo della stagione che finisce; ciò che vola al cambio resta della stagione vecchia;
- in pausa l'onda si ferma; l'esempio `season` salva i frame di ogni cambio.

Il passo 6 è nella PR "Arene" (ADR 0022):

- `Season` è uscita dal core, che conta solo le stagioni passate: la partita di riferimento è identica, con 20 stagioni passate;
- `hirahira_garden::Season` è un'arena e una delle sue stagioni. Ogni stagione del catalogo porta il mese in cui comincia, il dipinto con il suo colore medio, i colori del rotolo e il profilo sonoro: renderer e audio non hanno più tabelle per stagione;
- la partita comincia nella stagione vera di oggi: ogni stagione dichiara il suo mese d'inizio, invece di una regola per emisfero, così valgono anche 2, 3 o 6 stagioni lunghe diversamente. La data è in UTC, dall'orologio della piattaforma;
- i dipinti si trovano con il nome del catalogo: su macOS uno script di build include ogni QOI di `assets/build`, nel browser si pubblicano tutti i WebP e si scaricano quelli dell'arena scelta;
- il menu ha la riga Garden con l'atlante a punti solo con più di un'arena: con una il menu è identico a prima. L'arena si salva con la sua chiave, e una chiave sconosciuta riporta al giardino giapponese;
- le particelle sono ancora i petali dei fiori della stagione; i profili sonori restano i quattro dell'ADR 0014.

## 8. Rischi e punti aperti

| Tema | Nota |
| --- | --- |
| Reimparare le forme a ogni stagione | il colore del posto non cambia mai; l'onda di trasformazione mostra a quale fiore nuovo corrisponde ogni posto |
| Inverno blu | i fiori blu d'inverno sono rari: il giardino giapponese usa le bacche del ryū no tama, un pezzo di stagione (sezione 3) |
| Quantità di contenuto | circa 180 fiori per 8 arene: fattibile solo perché un fiore è un insieme di dati |
| Punteggio e difficoltà | nessun moltiplicatore per ora; da decidere prima di confrontare punteggi tra giocatori |
| Revisione culturale | per ogni arena, qualcuno della regione prima dell'uscita |
