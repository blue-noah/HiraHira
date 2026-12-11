# Piano: fiori dal mondo, per tutte le stagioni

Obiettivo dell'utente: "fare in modo che ci siano fiori da tutti i paesi e per tutte le stagioni".

**In sintesi.**

- Il giocatore sceglie un **giardino**: una regione del mondo con i suoi 5 fiori.
- I 5 fiori di un giardino fioriscono in stagioni diverse: ogni giardino copre l'anno intero, e la rotazione delle stagioni già presente nel gioco lo racconta.
- Il core conosce solo 5 **tipi** astratti. Un catalogo in codice dice quale fiore corrisponde a ogni tipo in ogni giardino. Il giardino non entra mai nelle regole né negli input: il determinismo non cambia.
- L'arte di ogni giardino sta in un pacchetto separato, caricato a richiesta. Nel binario resta solo il giardino iniziale.
- Prima ondata: il giardino di oggi più 7 giardini regionali, su tutti i continenti abitati. Obiettivo: un catalogo di circa 20 giardini.

## 1. Design

### Raccomandazione: giardini regionali che coprono l'anno

| Aspetto | Decisione |
| --- | --- |
| Unità di contenuto | il **giardino**: una regione culturale e botanica (per esempio "Mediterraneo", "Africa australe"), con 5 fiori e uno sfondo |
| Paesi | ogni fiore porta con sé il paese o i paesi di cui è emblema; un giardino ne raccoglie più d'uno. Un giardino per paese non scala (circa 200 paesi) e molti paesi non hanno un fiore nazionale ufficiale |
| Stagioni | i fiori di un giardino coprono tutte e 4 le stagioni della sua regione. Così "tutte le stagioni" vale dentro ogni giardino, non solo nel catalogo. Unica eccezione ammessa: 3 stagioni su 4, quando l'unico fiore adatto alla quarta è da evitare (sezione 2) |
| Stagioni nella partita | la rotazione resta quella di oggi, nel core: cambia lo sfondo (luce e colori), la musica e le particelle. In più, al cambio di stagione il **fiore della stagione** del giardino attraversa lo schermo con i suoi petali e compare nel riquadro della stagione. È solo presentazione: nessun punteggio legato al fiore |
| Emisferi | la stagione mostrata è quella locale del giardino: in Africa australe la primavera è quella di settembre. Ai tropici le 4 stagioni del gioco seguono il ciclo locale (secca e piovosa); il catalogo lo annota per ogni fiore |
| Scelta | il giocatore sceglie il giardino prima della partita, da un atlante del mondo a icone (i 5 fiori e una miniatura dello sfondo). Niente testo nella prima versione: il gioco non disegna ancora testo |
| Progressione | all'inizio sono aperti 3 giardini; ogni **anno** completato in una partita (4 stagioni) apre il giardino successivo. Non si perde mai nulla. Va confermato con l'utente (vedi domande aperte) |
| Durante la partita | il giardino non cambia mai: il giocatore impara 5 forme e le ritrova fino alla fine. Cambiare i fiori a metà partita costringerebbe a reimparare il campo mentre si gioca |

Cose da non fare, per tenere il gioco rilassante e neutrale:

- nessuna bandiera e nessun confine politico nell'atlante: continenti stilizzati, punti sulla regione;
- nessun giardino "misto" che prende fiori da regioni diverse: i set sono curati perché siano leggibili.

### Leggibilità: regole per ogni set

Ogni giardino rispetta queste regole. Lo strumento degli asset le controlla in automatico (vedi sezione 4).

1. **5 sagome diverse.** Ogni fiore ha una sagoma presa da una tassonomia fissa, e nel set non se ne ripete nessuna:

   | Sagoma | Esempi |
   | --- | --- |
   | Stella tonda: 5 petali larghi, piatta | ciliegio, mandorlo, ibisco |
   | Rosetta piena: petali a strati | camelia, dalia, protea |
   | Grappolo o spiga | glicine, lavanda, lupino, brugo |
   | Stella appuntita: petali stretti | forsizia, ninfea, passiflora |
   | Campana pendula | bucaneve, copihue, ciclamino (petali rivolti in su) |
   | Trombetta: corona al centro di una stella | narciso |
   | Coppa: 4-6 petali raccolti | tulipano, papavero, loto |
   | Disco raggiato: cuore grande e raggi | girasole, fiordaliso, margherita |
   | Pompon: sfera di fiorellini | acacia, agapanto |
   | Forma unica | strelitzia, ginestra (fiore a farfalla) |

2. **Colori distinti anche senza colori.** Le 5 tinte dominanti si distinguono anche in scala di grigi e nelle simulazioni di protanopia, deuteranopia e tritanopia: a parità di sagoma non si conta mai solo sul colore.
3. **Il quinto fiore**, quello che entra dopo la prima stagione, è il più diverso dagli altri quattro per sagoma e luminosità.
4. **Palette ridotta.** Ogni fiore usa al massimo 3 colori più le sfumature; il set intero sta in 16 colori. Serve ai port per Amiga 1200 e MSX e tiene la grafica pulita.
5. **Stile unico.** Tutti i giardini usano lo stile pittorico del brief attuale: cambia la botanica, non la direzione artistica.
6. **Originalità.** Fiori veri, disegnati con lo stile di HiraHira: nessun riferimento a personaggi o forme di altri giochi del genere.

## 2. Catalogo dei fiori

### Criteri

- Un fiore entra nel catalogo se è emblema o fiore tipico della regione, ha una stagione di fioritura documentata e rispetta le regole di leggibilità del set.
- "Emblema" distingue tra **ufficiale** (legge, decreto, proclama) e **per tradizione**: per molti paesi il "fiore nazionale" non ha alcuna base legale. Giappone, Cina, India, Corea del Sud e Brasile non hanno un fiore nazionale ufficiale ([Floral emblem](https://en.wikipedia.org/wiki/Floral_emblem)).
- Le stagioni sono quelle locali: emisfero australe sfasato di sei mesi; ai tropici si indica il ciclo secco e piovoso.
- I fiori sensibili si usano solo come botanica, mai con etichette o immagini che richiamino il lutto, un partito o una guerra. Alcuni si escludono (tabella in fondo).

Legenda delle colonne: **Tipo** è la posizione nel core (il 5 entra dopo la prima stagione); **Stagione** è quella in cui il fiore è il "fiore della stagione".

### Prima ondata: 8 giardini

#### 0. Giardino di HiraHira: il giardino iniziale, quello di oggi

Il giardino di casa resta quello attuale, senza cambiare una tavola: sakura, camelia, glicine, forsizia, giada. È un giardino di fantasia ispirato all'Asia orientale, non una regione botanica, e per questo è esente dalle regole di copertura delle stagioni. La "giada" è la *Crassula ovata*: i suoi fiori esistono, ma la pianta è sudafricana e fiorisce d'inverno ([Crassula ovata](https://en.wikipedia.org/wiki/Crassula_ovata)). Un vero giardino dell'Asia orientale arriva nella seconda ondata.

Due note per i dettagli dell'arte: la camelia che cade intera in Giappone ricorda una testa mozzata ([Camellia japonica](https://en.wikipedia.org/wiki/Camellia_japonica)), e le pose del vento la disperdono già in petali; il ciliegio fu usato dalla propaganda militarista nella seconda guerra mondiale ([Cherry blossom](https://en.wikipedia.org/wiki/Cherry_blossom)), quindi niente immagini belliche.

#### 1. Mediterraneo

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Mandorlo](https://en.wikipedia.org/wiki/Almond) *Prunus dulcis* | nessuno | inverno: fiorisce a fine inverno, prima delle foglie | bianco rosato | stella tonda | — |
| 2 | [Papavero](https://en.wikipedia.org/wiki/Remembrance_poppy) *Papaver rhoeas* | nessuno | primavera: da fine primavera all'estate | rosso con macchia nera | coppa | nel Commonwealth è il simbolo dei caduti, con usi politici: si disegna come fiore di campo, mai come la spilla |
| 3 | [Lavanda](https://www.rhs.org.uk/plants/91398/lavandula-angustifolia/details) *Lavandula angustifolia* | nessuno | estate | viola | spiga | — |
| 4 | [Ciclamino](https://en.wikipedia.org/wiki/Cyclamen_hederifolium) *Cyclamen hederifolium* | nessuno | autunno: da fine estate all'autunno | rosa con V magenta | campana con petali rivolti in su | genere in [CITES Appendice II](https://en.wikipedia.org/wiki/List_of_species_protected_by_CITES_Appendix_II) per il commercio dei tuberi: nessun effetto su un disegno |
| 5 | [Ginestra](https://en.wikipedia.org/wiki/Spartium) *Spartium junceum* | Catalogna, per tradizione | tarda primavera ed estate | giallo | forma unica: fiore a farfalla | — |

Da controllare con `check`: rosso del papavero e magenta del ciclamino nelle simulazioni di daltonismo.

#### 2. Europa del Nord e centrale

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Bucaneve](https://en.wikipedia.org/wiki/Galanthus_nivalis) *Galanthus nivalis* | nessuno | inverno (gennaio–aprile) | bianco con segno verde | campana pendula | CITES Appendice II, IUCN quasi minacciato: nessun effetto su un disegno |
| 2 | [Narciso](https://en.wikipedia.org/wiki/Narcissus_pseudonarcissus) *Narcissus pseudonarcissus* | Galles, per tradizione | primavera | giallo, trombetta più scura | trombetta | — |
| 3 | [Fiordaliso](https://en.wikipedia.org/wiki/Centaurea_cyanus) *Centaurea cyanus* | Estonia, per tradizione (dal 1969) | estate | blu intenso | disco raggiato, frangiato | in Austria è un simbolo pangermanista, usato dalla FPÖ fino al 2017; in Francia ricorda i caduti: si associa solo all'Estonia |
| 4 | [Brugo](https://en.wikipedia.org/wiki/Calluna) *Calluna vulgaris* | Norvegia (sondaggio radiofonico del 1976) e Scozia, per tradizione | autunno: luglio–settembre | malva | spiga | — |
| 5 | [Tulipano](https://en.wikipedia.org/wiki/Tulip) | Turchia, Ungheria, Afghanistan, per tradizione. Non i Paesi Bassi: nel 2023 un voto ha scelto la margherita | primavera | rosso | coppa | in Iran il tulipano rosso è il simbolo dei martiri: mai associarlo all'Iran |

#### 3. Africa australe

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Protea regale](https://www.gov.za/about-sa/national-symbols/national-flower) *Protea cynaroides* | Sudafrica, **ufficiale** | inverno: giugno–ottobre ([SANBI](https://www.sanbi.org/gardens/kirstenboch/seasons/spring-flowering-plants-at-kirstenbosch/kirstenbosch-protea-garden/)) | rosa e crema | rosetta piena | — |
| 2 | [Dimorfoteca](https://en.wikipedia.org/wiki/Dimorphotheca_sinuata) *Dimorphotheca pluvialis* | nessuno | primavera: agosto–ottobre, la stagione dei fiori del [Namaqualand](https://en.wikipedia.org/wiki/Namaqualand) | bianco con base viola | disco raggiato | "margherita del Namaqualand" è la *D. sinuata*, arancione: va usato il nome giusto |
| 3 | [Agapanto](https://en.wikipedia.org/wiki/Agapanthus_praecox) *Agapanthus praecox* | nessuno | estate: dicembre–febbraio | blu | pompon | — |
| 4 | [Kniphofia](https://www.rhs.org.uk/plants/9766/kniphofia-uvaria/details) *Kniphofia uvaria* | nessuno | autunno: estate–autunno nei giardini britannici; i mesi in Sudafrica sono da verificare | rosso che sfuma nel giallo | spiga | — |
| 5 | [Strelitzia](https://en.wikipedia.org/wiki/Strelitzia_reginae) *Strelitzia reginae* | nessuno in Sudafrica (è il fiore di Los Angeles) | da fine inverno a inizio primavera | arancio e blu | forma unica | — |

Da controllare con `check`: arancio della strelitzia contro il rosso-giallo della kniphofia; la sagoma le separa nettamente.

#### 4. Asia meridionale e sud-orientale

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Sampaguita](https://en.wikipedia.org/wiki/Jasminum_sambac) *Jasminum sambac* | Filippine (1934) e Indonesia (1993), **ufficiale** | inverno: fiorisce tutto l'anno | bianco | stella tonda | è presente ai funerali in Indonesia e nelle Filippine (lieve) |
| 2 | [Cassia fistula](https://en.wikipedia.org/wiki/Cassia_fistula) | Thailandia: fiore e albero nazionale, simbolo reale | primavera: stagione calda e secca, prima del monsone | giallo | grappolo pendente | — |
| 3 | [Loto](https://en.wikipedia.org/wiki/Nelumbo_nucifera) *Nelumbo nucifera* | Vietnam, per tradizione; per l'India [mai ufficiale](https://thelogicalindian.com/no-national-flower/) | estate ([RHS](https://www.rhs.org.uk/Plants/11438/Nelumbo-nucifera/Details)) | rosa intenso | coppa | è il simbolo del partito [BJP](https://en.wikipedia.org/wiki/Bharatiya_Janata_Party) e un fiore sacro: niente etichetta "fiore nazionale dell'India", niente contesto religioso |
| 4 | [Ninfea blu](https://en.wikipedia.org/wiki/Nymphaea_nouchali) *Nymphaea nouchali* | Sri Lanka e Bangladesh | autunno: fine del monsone (mesi da verificare) | blu pallido | stella appuntita | — |
| 5 | [Ibisco](https://en.wikipedia.org/wiki/Hibiscus_rosa-sinensis) *Hibiscus rosa-sinensis* | Malesia, **ufficiale** dal 1960 | tutto l'anno ai tropici | rosso | forma unica: imbuto con colonna di stami | — |

Le stagioni di questo giardino sono le più incerte: ai tropici molti fiori fioriscono tutto l'anno. Da controllare con `check`: bianco della sampaguita contro il rosa del loto in scala di grigi, per cui il loto va tenuto rosa intenso.

#### 5. Australia e Polinesia

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Acacia dorata](https://en.wikipedia.org/wiki/Acacia_pycnantha) *Acacia pycnantha* | Australia, **ufficiale** dal 1988 (Wattle Day, 1° settembre) | inverno: luglio–novembre, picco luglio–agosto | giallo | pompon | — |
| 2 | [Waratah](https://www.anbg.gov.au/emblems/nsw.emblem.html) *Telopea speciosissima* | Nuovo Galles del Sud, **ufficiale** dal 1962 | primavera: settembre–novembre | cremisi | rosetta piena, a cupola | raccolta regolata dal 1945 |
| 3 | [Campanula reale](https://www.anbg.gov.au/emblems/act.emblem.html) *Wahlenbergia gloriosa* | Territorio della Capitale Australiana, **ufficiale** dal 1982 | estate: ottobre–marzo | blu-viola | campana | protetta in natura |
| 4 | [Epacris](https://en.wikipedia.org/wiki/Epacris_impressa) *Epacris impressa* | Victoria (la forma rosa), dal 1958 | autunno: da fine autunno a inizio primavera | rosa | spiga di tubetti | — |
| 5 | [Tiare](https://en.wikipedia.org/wiki/Gardenia_taitensis) *Gardenia taitensis* | Polinesia francese e Isole Cook | da verificare | bianco crema | stella appuntita, a girandola | non è originaria di Tahiti: l'hanno portata gli esseri umani |

Da controllare con `check`: cremisi del waratah contro il rosa dell'epacris. La Nuova Zelanda ha un giardino suo nella seconda ondata.

#### 6. Nord America

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Lupino del Texas](https://www.wildflower.org/plants/result.php?id_plant=LUTE) *Lupinus texensis* | Texas | primavera: marzo–maggio | blu con punta bianca | spiga | coglierlo non è vietato ([TPR](https://www.tpr.org/news/2026-03-31/bluebonnet-season-is-back-and-no-its-not-illegal-to-pick-them-in-most-places)) |
| 2 | [Trillium bianco](https://en.wikipedia.org/wiki/Trillium_grandiflorum) *Trillium grandiflorum* | Ontario, dal 1937 ([Assemblea legislativa](https://www.ola.org/en/photo/trillium)) | primavera: aprile–giugno | bianco | forma unica: 3 petali | — |
| 3 | [Girasole](https://en.wikipedia.org/wiki/Common_sunflower) *Helianthus annuus* | Kansas; Ucraina, per tradizione | estate | giallo | disco raggiato | dal 2022 simbolo della resistenza ucraina: si presenta come fiore nativo del Nord America, senza riferimenti |
| 4 | [Dalia](https://www.elimparcial.com/locurioso/2026/08/05/dia-nacional-de-la-dalia-por-que-es-la-flor-nacional-de-mexico/) | Messico, **ufficiale** (decreto del 1963) | autunno: estate–autunno, picco ad agosto | magenta | rosetta piena | — |
| 5 | [Stella di Natale](https://en.wikipedia.org/wiki/Poinsettia) *Euphorbia pulcherrima* | nessuno | inverno: le brattee si colorano verso Natale | rosso | stella appuntita (brattee) | la tossicità è un mito |

Da controllare con `check`: rosso della stella di Natale contro il magenta della dalia.

#### 7. Sud America

| Tipo | Fiore | Emblema | Stagione | Colore | Sagoma | Attenzione |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Ipê giallo](https://en.wikipedia.org/wiki/Handroanthus_chrysotrichus) *Handroanthus* | Brasile, solo per tradizione ([simboli del Brasile](https://en.wikipedia.org/wiki/National_symbols_of_Brazil)) | inverno: fine inverno e primavera australe | giallo oro | grappolo di trombette | — |
| 2 | [Cattleya](https://es.wikipedia.org/wiki/Cattleya_trianae) *Cattleya trianae* | Colombia, dal 1936 | primavera: aprile–maggio, Colombia | lilla, labello giallo | forma unica (orchidea) | IUCN in pericolo, CITES Appendice II: nessuna meccanica di raccolta |
| 3 | [Victoria amazonica](https://en.wikipedia.org/wiki/Victoria_amazonica) | Guyana ([Protected Areas Trust](https://protectedareastrust.org.gy/article/victoria-amazonica-guyanas-floating-jewel-of-nature/)) | estate: stagione di crescita (mesi da verificare) | bianco | rosetta piena | — |
| 4 | [Copihue](https://en.wikipedia.org/wiki/Lapageria) *Lapageria rosea* | Cile, **ufficiale** (decreto del 1977) | autunno: da fine estate all'autunno australe | rosso | campana pendula | protetta dal 1971; nella leggenda mapuche nasce dal pianto per i guerrieri caduti |
| 5 | [Passiflora](https://www.rhs.org.uk/plants/12356/Passiflora-caerulea/Details) *Passiflora caerulea* | Paraguay, non l'Argentina | estate–autunno | bianco con corona blu-viola | stella appuntita con corona | simbolo cristiano della Passione (lieve) |

In questo giardino ogni fiore segue la stagione della sua regione d'origine: la Colombia sta a nord dell'equatore, Cile e Brasile a sud.

### Seconda ondata (obiettivo: circa 20 giardini)

Candidati da verificare con la stessa ricerca, una PR per giardino.

| Giardino | Fiori candidati | Note |
| --- | --- | --- |
| Asia orientale | peonia arborea, susino (*Prunus mume*), ibisco di Siria, camelia | il susino è fiore **ufficiale** di Taiwan ([Prunus mume](https://en.wikipedia.org/wiki/Prunus_mume)) e l'ibisco di Siria un simbolo della resistenza coreana al dominio giapponese ([Hibiscus syriacus](https://en.wikipedia.org/wiki/Hibiscus_syriacus)): serve una revisione attenta |
| Ande | cantuta (Perù, Bolivia), ceibo (Argentina, Uruguay) | [cantuta](https://en.wikipedia.org/wiki/Cantua_buxifolia), [ceibo](https://en.wikipedia.org/wiki/Erythrina_crista-galli) |
| Aotearoa (Nuova Zelanda) | kōwhai, pōhutukawa | il pōhutukawa di Cape Reinga è sacro per i Māori ([Cape Reinga](https://en.wikipedia.org/wiki/Cape_Reinga)): serve una consultazione māori |
| Persia e Asia centrale | tulipani selvatici del Kazakistan, rosa damascena, gelsomino (Pakistan) | i tulipani selvatici sono protetti ([Astana Times](https://astanatimes.com/2023/04/blooming-beauty-forgotten-facts-about-kazakhstans-rich-tulip-heritage/)) |
| Africa occidentale e Madagascar | *Costus spectabilis* (Nigeria), flamboyant (endemico del Madagascar) | [Costus](https://en.wikipedia.org/wiki/Costus_spectabilis), [flamboyant](https://en.wikipedia.org/wiki/Delonix_regia) |
| Montagne d'Europa | stella alpina, altri fiori alpini | la stella alpina è emblema della FPÖ dal 2017 ([Leontopodium](https://en.wikipedia.org/wiki/Leontopodium_nivale)): niente etichetta "Austria" |
| Scandinavia e Baltico | mughetto (Finlandia), margherita (Danimarca) | [mughetto](https://en.wikipedia.org/wiki/Convallaria_majalis), [margherita](https://en.wikipedia.org/wiki/Leucanthemum_vulgare) |
| Caraibi e America centrale | da ricercare | il frangipani è originario di qui ([Plumeria](https://en.wikipedia.org/wiki/Plumeria)) |
| Himalaya, Penisola arabica e Levante, Africa orientale, Artico | da ricercare | — |

### Fiori da escludere o da maneggiare con cura

| Fiore | Decisione | Motivo |
| --- | --- | --- |
| Crisantemo | escluso | fiore dei funerali e delle tombe in Italia, Francia, Belgio e altri paesi; bianco, è lutto in Cina, Giappone e Corea; emblema imperiale giapponese ([Chrysanthemum](https://en.wikipedia.org/wiki/Chrysanthemum)) |
| Giglio fiammante *Gloriosa superba* | escluso | velenoso fino a essere mortale, protetto in Zimbabwe, simbolo delle Tigri Tamil ([Gloriosa superba](https://en.wikipedia.org/wiki/Gloriosa_superba)) |
| Patujú *Heliconia rostrata* | escluso | la sua bandiera è un simbolo politico in Bolivia ([bandiera del patujú](https://en.wikipedia.org/wiki/Flag_of_the_patujú_flower)); per la Bolivia si usa la cantuta |
| Loto blu egizio *Nymphaea caerulea* | escluso | psicoattivo, illegale in Lettonia, Polonia e Russia ([Nymphaea caerulea](https://en.wikipedia.org/wiki/Nymphaea_caerulea)) |
| Calla *Zantedeschia aethiopica* | escluso | distintivo repubblicano irlandese ([Easter Lily](https://en.wikipedia.org/wiki/Easter_Lily_(badge))) |
| Frangipani, cempasúchil | fuori dalla prima ondata | fiore dei cimiteri e dei fantasmi in Malesia, Indonesia e Filippine ([Plumeria](https://en.wikipedia.org/wiki/Plumeria)); "flor de muertos" in Messico ([Tagetes erecta](https://en.wikipedia.org/wiki/Tagetes_erecta)) |
| Rosa rossa | con cura | simbolo socialista e laburista ([Fist and rose](https://en.wikipedia.org/wiki/Fist_and_rose)) |

## 3. Architettura

### Principio: la regola non conosce la pelle

| Strato | Cosa sa | Cosa non sa |
| --- | --- | --- |
| `hirahira_core` | 5 tipi astratti, quanti sono in gioco, le stagioni come ritmo della partita | che i tipi siano fiori, quali fiori, quale giardino |
| `hirahira_garden` (nuovo) | il catalogo: giardini, fiori, colori, sagome, stagioni di fioritura, voce musicale | come si disegna o si carica un'immagine |
| `hirahira_game` | quale giardino è attivo nella sessione; la scena con tipi astratti e giardino | i file e la GPU |
| `hirahira_render`, `hirahira_audio` | come si disegna e si suona un fiore di un giardino | le regole |
| `hirahira` (composition root) | da dove arrivano i pacchetti d'arte su ogni piattaforma | — |

Il giardino non arriva mai al core. Le partite registrate e il multiplayer restano "regole + seme + pulsanti". Un replay può salvare il giardino come metadato di presentazione, senza effetto sul risultato. In multiplayer ogni giocatore può vedere il proprio giardino.

### Modifiche per crate

**`hirahira_core`**

- `Blossom` diventa `Variety`, con varianti ordinali `First`, `Second`, `Third`, `Fourth`, `Fifth`: il nome si allinea a `Rules.varieties`, che già conta i tipi. `Cell::Blossom(Variety)` resta: la cella contiene un fiore, il core non sa quale.
- Il linguaggio dei test del campo passa da `s c w f j` a `a b c d e`.
- Nessun cambio di comportamento: la partita di riferimento (punteggio 1660, 538 coppie, estate) resta identica.

**`hirahira_garden` (nuovo crate)**

- `no_std`, senza allocazioni e senza dipendenze oltre a `hirahira_core` (per `Variety` e `Season`): dati `const`, riusabili anche come fonte per i port.
- Tipi principali:
  - `GardenId`: enum dei giardini, così ogni `match` resta esaustivo;
  - `Garden`: regione, emisfero, `flowers: [Flower; 5]` nell'ordine dei tipi, `featured: [Variety; 4]` (il fiore di ogni stagione), voce musicale;
  - `Flower`: specie, paesi di cui è emblema, `Silhouette`, colore dominante e palette (`Rgb`), stagioni di fioritura;
  - `Silhouette`: la tassonomia della sezione 1.
- È l'unica fonte di verità: la leggono il gioco (colori dei petali, fiore della stagione), il renderer (quale pacchetto), l'audio (quale voce) e lo strumento degli asset (brief e controlli).
- I test verificano le regole di leggibilità che non hanno bisogno delle immagini: 5 sagome diverse, 4 stagioni coperte, palette di al massimo 16 colori, identificatori unici, distanza minima tra i colori anche nelle simulazioni di daltonismo.

**`hirahira_game`**

- `Session::new(rules, seed, garden)`; la scena porta `garden: GardenId`.
- `Image::Blossom(Variety, Pose)`, `Image::Ghost(Variety)` e `Tint::Blossom(Variety)` restano astratti.
- Il presentatore emette il "fiore della stagione" al cambio di stagione, leggendo `Garden::featured`.
- Nuova porta `ArtSource` per i pacchetti d'arte, a richiesta e interrogazione (`request(id)`, `poll(id)`), così funziona anche sul web senza runtime asincrono. Finché il pacchetto non è pronto si gioca con il giardino incluso.

**`hirahira_render`**

- `atlas.rs`: la mappatura tipo → tessera non cambia, perché ogni pacchetto ha la stessa griglia; i colori dei petali arrivano dal catalogo invece che da `colour(Blossom)`.
- `gpu.rs`: al posto di `include_bytes!` per tutto, una texture composta in memoria: le righe del giardino attivo più la tavola comune (brina, stelline, vento, petali), che esiste una volta sola. Cambiare giardino riscrive solo le righe dei fiori.
- Lo sfondo prende una correzione di colore per stagione (uniform dello shader) quando il giardino ha un solo sfondo.

**`hirahira_audio`**: `Key::of(season)` resta; si aggiunge la voce del giardino (sezione 5).

**`hirahira` (composition root)**: sceglie gli adapter di `ArtSource`: incluso nel binario, file nel bundle (macOS, iOS, Steam), fetch (web).

**`hirahira_assets`**: diventa a più comandi: `build` (pacchetti per giardino), `brief <giardino>` (brief per Nano Banana generato dal catalogo), `check` (controlli automatici). Dipende da `hirahira_garden`.

### ADR nuove

Numeri indicativi: `hirahira_audio` cita già una ADR 0008 sull'audio.

| ADR | Decisione |
| --- | --- |
| 0009 Tipi astratti nel core | il core conosce 5 tipi senza nome; fiori, giardini e colori stanno fuori, e il giardino non entra mai nelle regole né negli input |
| 0010 Catalogo dei giardini in codice | `hirahira_garden`, `no_std` e senza dipendenze, è l'unica fonte di verità per gioco e strumenti, con le regole di leggibilità come test |
| 0011 Pacchetti d'arte per giardino | sostituisce in parte la 0007: nel binario solo il giardino iniziale, gli altri caricati a richiesta tramite la porta `ArtSource`; tavola comune separata; due risoluzioni; sfondi 640 × 360 |
| 0012 Brief parametrico e controlli sugli asset | il brief di ogni giardino si genera dal catalogo; lo strumento rifiuta tavole che non rispettano griglia, colori, sagome e peso |

Le ADR seguono lo stile del progetto: si spiega solo perché si sceglie la soluzione.

## 4. Asset e peso

### Misure di oggi

Misurate sui file in `assets/build` con lo stesso encoder QOI del progetto; WebP solo come confronto.

| Immagine | Pixel | QOI | QOI + gzip | WebP lossless | WebP q85 |
| --- | --- | --- | --- | --- | --- |
| Atlante attuale (6 tavole, tessere 192) | 960 × 2304 | 1313 KB | 1082 KB | 884 KB | 301 KB |
| Una tavola di fiore, tessere 192 | 960 × 384 | 195 KB | 159 KB | 126 KB | 46 KB |
| Una tavola di fiore, tessere 128 | 640 × 256 | 105 KB | 85 KB | 70 KB | 32 KB |
| Una tavola di fiore, tessere 96 | 480 × 192 | 67 KB | 53 KB | 46 KB | 23 KB |
| Sfondo primavera | 1280 × 720 | 1787 KB | 1547 KB | 1212 KB | 177 KB |
| Sfondo ridotto | 640 × 360 | 487 KB | 428 KB | 333 KB | 59 KB |
| Sfondo ridotto, 256 colori indicizzati (grezzo) | 640 × 360 | 230 KB | 155 KB | — | — |

Il binario di release pesa 12 MB, di cui 8,3 MB di immagini: il codice pesa circa 3,7 MB. Lo sfondo è l'immagine più cara ed è anche quella che perde meno riducendola: il brief lo vuole morbido, poco contrastato e leggermente sfocato.

### Decisioni

| Tema | Decisione |
| --- | --- |
| Pacchetto per giardino | 5 tavole di fiori + 1 sfondo. La tavola comune (brina, stelline, vento, petali) esiste una volta sola |
| Risoluzioni | due tagli dalle stesse tavole sorgente: tessere da 192 px per desktop HiDPI, iPad e Steam; da 128 px per il web. A 1080p una tessera occupa circa 127 px (1,6 celle da 1080/13,6 px) |
| Sfondi | **uno per giardino**, 640 × 360, ingrandito dalla GPU con filtro lineare. La stagione cambia luce e colori con una correzione nello shader e con particelle stagionali (petali, foglie, neve). Il giardino iniziale tiene i suoi 4 sfondi dipinti, ridotti a 640 × 360 |
| Griglia dell'atlante | 10 colonne invece di 5: una riga per fiore. 5 fiori + tavola comune a 192 px fanno 1920 × 1152, sotto i 2048 px garantiti da WebGL 2 ([`Limits::downlevel_webgl2_defaults`](https://docs.rs/wgpu/latest/wgpu/struct.Limits.html)). L'atlante attuale è alto 2304 px e funziona solo perché `gpu.rs` alza il limite a quello dell'adattatore |
| Dove stanno | nel binario solo il giardino iniziale e la tavola comune. Gli altri sono file accanto al binario: risorse del bundle su macOS e iOS, depot su Steam, file statici con l'hash nel nome sul web |
| Caricamento | da `ArtSource`: su nativo una lettura di file al momento della scelta; sul web una fetch, con compressione HTTP del server |
| Formato | QOI resta per tutto, decodificato dal nostro codice. Più avanti si può aggiungere un formato indicizzato a 256 colori per gli sfondi: è il formato naturale di Amiga e MSX e sul web pesa un terzo |
| Budget | lo strumento fallisce se un pacchetto supera il budget: 1,6 MB nativo, 1,1 MB web |

### Stima del peso

| Scenario | Nel binario | Totale da scaricare |
| --- | --- | --- |
| Oggi: 1 giardino, tutto nel binario | 12 MB | 12 MB |
| 8 giardini fatti come oggi (5 tavole a 192, 4 sfondi 1280 × 720 ciascuno) | circa 68 MB | 68 MB |
| 20 giardini fatti come oggi | circa 164 MB | 164 MB |
| **Proposta, nativo, 8 giardini**: binario con codice, giardino iniziale e 4 sfondi a 640 | circa 7 MB | circa 17 MB (7 pacchetti da 1,5 MB) |
| **Proposta, nativo, 20 giardini** | circa 7 MB | circa 35 MB |
| **Proposta, web**: giardino iniziale a 128 px con lo sfondo della primavera; gli altri 3 arrivano durante la partita | wasm da misurare + 1,2 MB | +1,5 MB in partita, +1 MB per ogni altro giardino scelto |

Il solo passaggio degli sfondi a 640 × 360 porta il binario di oggi da 12 a circa 7 MB.

### Generazione riproducibile

Nano Banana non è deterministico: "riproducibile" vuol dire che il **processo** si ripete uguale e che il risultato si verifica in automatico.

1. **Brief parametrico.** Il brief attuale diventa un modello (`assets/art/brief/`) con le parti comuni (tela, griglia, stile, pose, divieti) e dei segnaposto per ogni fiore: specie, sagoma, numero e forma dei petali, colori in esadecimale. `hirahira-assets brief <giardino>` lo riempie con i dati del catalogo e stampa il brief completo: un giardino = 6 immagini (5 tavole + 1 sfondo).
2. **Ancora di stile.** Ogni sessione di generazione allega come riferimento la tavola del ciliegio approvata, perché tutti i giardini abbiano la stessa mano.
3. **Sorgenti versionate.** Le tavole JPEG stanno in `assets/art/gardens/<giardino>/`, con un file `generation.md` che annota modello, data e brief usato.
4. **Controlli automatici** con `hirahira-assets check`, in CI:
   - sfondo blu uniforme, 10 sprite in una griglia 2 × 5, nessuno sprite che esce dalla cella;
   - colore dominante di ogni sprite vicino a quello del catalogo;
   - sagome distinte: la sovrapposizione delle maschere delle pose di base, normalizzate, sotto una soglia per ogni coppia di fiori del set;
   - colori distinti anche in scala di grigi e con le matrici di simulazione del daltonismo di [Machado, Oliveira e Fernandes (2009)](https://www.inf.ufrgs.br/~oliveira/pubs_files/CVD_Simulation/CVD_Simulation.html);
   - peso dei pacchetti entro il budget.
5. **Revisione umana** dell'esempio `snapshot`, che salva i frame in PNG per ogni giardino.

Gli errori come quello noto della forsizia (5 petali in volo invece di 4) si correggono rigenerando solo i frame sbagliati, come già fatto.

### Con gli SVG della fase 2

- Un fiore diventa una descrizione vettoriale: forma del petalo, numero, strati, colori. Stima: pochi KB per fiore; le pose di atterraggio e vento possono diventare trasformazioni e particelle invece di disegni separati. Tutti gli sprite di 20 giardini starebbero sotto 1 MB e potrebbero tornare nel binario.
- Gli sfondi restano raster, a meno di ridisegnarli a livelli vettoriali con gradienti: è una decisione da prendere in fase 2.
- La porta `ArtSource` e il catalogo non cambiano: cambia solo cosa c'è dentro un pacchetto.
- La descrizione parametrica del fiore va bene anche per Amiga e MSX: si rasterizza alla risoluzione e con la palette della macchina.

## 5. Audio

**Raccomandazione:** la tonalità resta legata alla stagione; ogni giardino aggiunge un **timbro**.

- La tonalità (`Key::of(season)`: re, sol, la minore, mi minore, scale pentatoniche) è l'asse del tempo: il giocatore sente la stagione cambiare. Cambiarla per giardino confonderebbe questo segnale.
- Il timbro dà il carattere del luogo. Il sintetizzatore offre una famiglia piccola di voci: corda pizzicata, percussione a lamelle, soffio di flauto, campana, cuscino d'archi. Ogni giardino sceglie una voce per la melodia e una per l'accompagnamento: costa pochi byte nel catalogo.
- Niente scale "etniche" né strumenti caricaturali: restano la pentatonica e il tono rilassato, e si evita lo stereotipo.
- Test: l'uscita del sintetizzatore per ogni voce è deterministica (impronta dei primi N campioni), non satura (picco sotto 1,0), e tutte le voci hanno volume medio entro ±1 dB.

Il crate `hirahira_audio` è in costruzione: questo passo arriva dopo che la musica per stagione è unita.

## 6. Roadmap

Ogni passo è una PR che passa il quality gate dell'ADR 0005: 100% di copertura, nessun mutante sopravvissuto nel core, clippy pedantic senza avvisi. "Snapshot" vuol dire l'esempio che salva i frame in PNG, rivisto a occhio.

| # | PR | Contenuto | Criteri di accettazione e test |
| --- | --- | --- | --- |
| 1 | Tipi astratti nel core | `Blossom` → `Variety`, DSL dei test `a`–`e`, ADR 0009 | partita di riferimento identica (1660 punti, 538 coppie, estate); frame dello snapshot identici pixel per pixel |
| 2 | Catalogo | crate `hirahira_garden` con il solo giardino iniziale; i colori dei petali escono da `atlas.rs` e vengono dal catalogo; ADR 0010 | test delle regole di leggibilità sul catalogo; frame identici a prima |
| 3 | Atlante a 10 colonne e sfondi a 640 | nuova griglia, tavola comune separata, sfondi 640 × 360, due tagli 192 e 128 | atlante ≤ 2048 px per lato; binario di release ≤ 7,5 MB (oggi 12 MB); snapshot approvato dall'utente |
| 4 | Pacchetti a richiesta | porta `ArtSource`, adapter "incluso" e "file nel bundle", texture composta a runtime; ADR 0011 | il gioco parte con il giardino incluso anche senza file esterni; un pacchetto mancante o corrotto dà un errore chiaro e si resta sul giardino incluso; test della porta con un adapter finto |
| 5 | Brief parametrico e controlli | comandi `brief` e `check` dello strumento; ADR 0012 | `brief` del giardino iniziale riproduce il brief attuale nei contenuti; `check` passa sulle tavole attuali e boccia tavole di prova sbagliate (sfondo, griglia, colore, sagome, peso) |
| 6 | Stagione nello sfondo | correzione di colore per stagione nello shader, particelle stagionali, fiore della stagione al cambio | test della correzione di colore; snapshot delle 4 stagioni con un solo sfondo |
| 7–13 | Un giardino per PR | catalogo, tavole sorgente con `generation.md`, sfondo, pacchetti; ordine: Mediterraneo, Africa australe, Sud America, Asia meridionale, Nord America, Australia e Polinesia, Europa del Nord e centrale | `check` passa; pacchetto entro budget; fonti botaniche nel commento del catalogo; snapshot approvato dall'utente; revisione culturale fatta (sezione 7) |
| 14 | Scelta del giardino | schermata atlante a icone, scelta salvata, progressione degli anni | test della progressione nel livello applicazione; serve una porta per il salvataggio, che oggi non esiste |
| 15 | Voce per giardino | timbri del sintetizzatore e voce nel catalogo | test deterministici, di picco e di volume della sezione 5 |
| 16 | Web | adapter `ArtSource` con fetch, file con hash nel nome | primo frame con il solo giardino incluso; un secondo giardino si carica senza fermare il gioco |
| poi | Catalogo completo | i giardini della seconda ondata, uno per PR | come 7–13 |

I passi 1–5 non aggiungono contenuti visibili, ma rendono ogni giardino successivo un lavoro di sola arte e dati. Il passo 3 da solo dimezza quasi il binario.

## 7. Rischi e domande aperte

### Rischi

| Rischio | Mitigazione |
| --- | --- |
| Un fiore offende o rattrista in una cultura (lutto, politica) | regole del catalogo nella sezione 2; per ogni giardino una revisione da parte di qualcuno della regione prima dell'uscita; nessuna bandiera né confine |
| Stereotipi culturali in sfondi e musica | sfondi di paesaggio e giardino, niente persone né monumenti; musica con timbri, non con cliché |
| Inesattezze botaniche | fonti nel catalogo; i fiori sono stilizzati ma la stagione e i colori devono essere giusti |
| Stile incoerente tra 40 e più tavole generate | ancora di stile, brief generato, controlli automatici, revisione dello snapshot |
| Nano Banana sbaglia dettagli (conteggio dei petali, celle) | `check` li trova; si rigenerano solo i frame sbagliati |
| Arte generata con l'IA e negozi | Steam chiede di dichiarare i contenuti generati con l'IA che arrivano ai giocatori ([PC Gamer, 2026](https://www.pcgamer.com/software/ai/steam-updates-ai-disclosure-form-to-specify-that-its-focused-on-ai-generated-content-that-is-consumed-by-players-not-efficiency-tools-used-behind-the-scenes/)); va verificato anche per l'App Store e va tenuto il registro `generation.md` |
| Il giocatore deve imparare 5 forme nuove per ogni giardino | il giardino non cambia in partita; l'anteprima mostra i 5 fiori prima di iniziare; regole di sagoma e colore |
| Peso sul web | pacchetti a richiesta, taglio a 128 px, budget in CI |
| Il gioco non disegna testo | prima versione dell'atlante solo a icone; nomi e schede dei fiori quando arriva il testo |
| Lavoro che cresce (20 giardini × 2 risoluzioni × 6 immagini) | prima ondata di 8; ogni giardino è una PR di soli dati e arte |

### Domande aperte per l'utente

1. **Progressione:** giardini che si aprono completando gli anni, oppure tutti aperti da subito? E in futuro giardini a pagamento (DLC su Steam, acquisti nell'App Store)?
2. **Giardino iniziale:** il set attuale contiene la "giada", un fiore inventato. Lo teniamo così, o lo sostituiamo con un fiore vero dell'Asia orientale (per esempio il susino, *Prunus mume*, che fiorisce in inverno) e rigeneriamo una tavola?
3. **Sfondi:** uno per giardino con le stagioni fatte da luce e particelle (raccomandato), oppure 4 sfondi dipinti per ogni giardino, che quadruplicano il peso degli sfondi?
4. **Web:** il port in corso usa già `wasm-bindgen`. Per caricare i pacchetti serve anche `web-sys` (fetch), che è già tra le dipendenze di wgpu e winit. Va bene come dipendenza diretta del solo adapter web?
5. **Pose di atterraggio:** proviamo a ottenerle schiacciando lo sprite di base invece di disegnarle? Si risparmia il 30% delle tessere e un terzo del lavoro di generazione, ma si perde il dettaglio dei petali che si chiudono.
6. **Giardino del giorno:** vuoi un suggerimento in base al calendario vero (per esempio a dicembre un giardino dell'emisfero australe in piena estate)?
7. **Multiplayer:** ogni giocatore vede il proprio giardino, o tutti quello di chi ospita?
8. **Revisione culturale:** hai contatti per le regioni della prima ondata, o mettiamo a budget una revisione esterna?
