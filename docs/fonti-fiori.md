# Fonti della home page: i fiori e le frasi generali

Questo documento raccoglie le fonti dei fatti scritti in `web/site/index.html`, la home page in inglese. Il testo era stato scritto da un modello senza fonti. Ogni affermazione è stata cercata sul web l'11 dicembre 2026 e ha avuto uno di tre esiti:

- **tenuta**, perché le fonti la confermano;
- **corretta**, perché era imprecisa;
- **tolta**, perché nessuna fonte affidabile la conferma.

Alcune affermazioni sono state tenute come **tradizione**: le fonti le riportano come spiegazione popolare o come una fra più ipotesi. Sulla pagina sono scritte di conseguenza ("is said to", "traditionally credited", "one explanation is", "may explain").

## Come leggere le fonti

- **Nomi scientifici.** POWO (Kew) non risponde alle richieste automatiche, perché dà un errore 403. I nomi accettati sono quindi controllati sul **WCVP**, la checklist su cui si basa POWO, tramite l'API di GBIF (dataset `f382f0ce-323a-4091-bb9f-add557f3a9a2`). Un nome si controlla, per esempio, con `https://api.gbif.org/v1/species/search?datasetKey=f382f0ce-323a-4091-bb9f-add557f3a9a2&q=Camellia%20hiemalis`. Gli URL di POWO elencati sotto sono le schede delle specie e si aprono da un browser.
- **Fioriture.** I periodi si riferiscono a Honshū, di solito alla zona di Tokyo o di Kyoto, salvo dove è indicato un luogo preciso.
- **Fonti principali.** Kotobank (コトバンク: Nipponica, Heibonsha Sekai Daihyakka, Daijisen, Nihon Kokugo Daijiten, Britannica Japan), enti pubblici giapponesi, orti botanici, università, templi e santuari, JNTO. Alcuni URL di Kotobank non si aprono da script, ma il testo citato compare nei risultati di ricerca.
- **Regola del progetto.** Non sono stati aggiunti contenuti funebri o bellici, anche dove le fonti li riportano: le tombe per l'higanbana, la caduta della camelia, l'anniversario di Michizane per il 25 febbraio.

## Frasi generali

**Tenute**

- *Hira hira* indica il movimento di cose leggere e sottili: petali che cadono, una farfalla, un fazzoletto agitato. È un mimetico (擬態語).
  - https://kotobank.jp/word/%E3%81%B2%E3%82%89%E3%81%B2%E3%82%89-613943 (Daijisen: 「薄くて軽いものが揺れ動くさま」, esempi 「花びらがひらひら舞い落ちる」 e 「ハンカチをひらひらさせる」; Nihon Kokugo Daijiten: 「鳥や蝶など、また紙・布・葉など薄いものが空中にひるがえるさま」)
  - https://www.sakigake.jp/special/2020/haiku/article_31.jsp (Kishimoto Naoki, Akita Sakigake Shimpō: 「散る花や蝶に用いる『ひらひら』は代表的な擬態語」)
- La stagione delle piogge comincia a giugno. Nel Kantō–Kōshin il 梅雨入り cade in media intorno al 7 giugno (media 1991–2020).
  - https://www.data.jma.go.jp/cpd/baiu/kako_baiu09.html
- Primavera, da marzo (forsizia) a maggio (glicine): vedi le schede di Rengyō e Fuji.

**Corrette**

- "the Japanese word for the way petals flutter as they fall" è diventato "a Japanese word for the way light, thin things flutter, like petals drifting down". La parola non riguarda solo i petali.
- Domande frequenti: "onomatopoeia … like petals, butterflies or a ribbon" è diventato "mimetic word … like falling petals, a butterfly or a waved handkerchief". Il nastro non compare nei dizionari, il fazzoletto sì (esempio del Daijisen).
- "24 real Japanese flowers … each blooming at the time it blooms in Kyoto and Tokyo" è diventato "24 real plants seen in Japan … each placed in the season it is at its best around Tokyo and Kyoto". Alcune piante non sono giapponesi (nemofila, girasole, cosmos). Due non sono fiori: ryū no tama sono semi, habotan sono foglie.
- Introduzione dei fiori: "a real plant of the Japanese garden, drawn in the season it actually blooms" è diventato "a real plant grown in Japan, drawn in the season it is at its best", per lo stesso motivo.
- Testi alternativi:
  - forsizia "four-petalled" è diventato "four-lobed", perché la corolla è unita e divisa in quattro lobi;
  - i semi di ryū no tama da "cobalt-blue" sono diventati "deep blue";
  - la camelia invernale da "crimson" è diventata "red";
  - la descrizione dell'immagine di primavera dice ora "filling the board" invece di "stacked in a column", che non corrispondeva all'immagine.

**Tolte**

- Autunno, "to the first frosts of November": non ho trovato una fonte sulla data della prima brina a Tokyo o a Kyoto. Ora la frase è "to the late blooms of November", che rimanda alle fioriture di novembre delle schede (crisantemo, genziana).

**Dati strutturati e altri testi**

Il JSON-LD (`VideoGame`) descrive solo il gioco e non contiene fatti botanici o storici. Lo stesso vale per i titoli e le meta description: non c'era niente da verificare.

## Primavera

### Rengyō 連翹 · *Forsythia suspensa* · marzo–aprile

**Tenute**

- Kanji 連翹, fioritura a marzo–aprile (inizio primavera), fiori gialli a quattro lobi che compaiono sui rami prima delle foglie.
  - https://ja.wikipedia.org/wiki/レンギョウ
  - https://kotobank.jp/word/%E3%82%8C%E3%82%93%E3%81%8E%E3%82%88%E3%81%86-3176099
  - https://www.rhs.org.uk/plants/7260/forsythia-suspensa/details
- *Forsythia suspensa* (Thunb.) Vahl è il nome accettato. La specie è originaria della Cina.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:608900-1
  - https://plants.ces.ncsu.edu/plants/forsythia-suspensa/
- È arrivata dalla Cina in tempi antichi ("日本への渡来は古く").
  - ja.wikipedia
  - Kotobank (Sekai Daihyakka)
- Si pianta nei giardini e i suoi frutti si usano nella medicina tradizionale; sono nella Farmacopea giapponese.
  - Kotobank
  - https://www.pmda.go.jp/PmdaSearch/iyakuDetail/GeneralList/5100185

**Corrette**

- Il nome inglese "Forsythia" è diventato "Weeping forsythia", il nome della specie. "Forsythia" indica il genere.

### Nemofira ネモフィラ · *Nemophila menziesii* · aprile–maggio

**Tenute**

- *N. menziesii* è il nome accettato. È chiamata "baby blue eyes", ha petali azzurri e un centro bianco punteggiato.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:432472-1
  - https://en.wikipedia.org/wiki/Nemophila_menziesii
- All'Hitachi Seaside Park (Ibaraki) la collina Miharashi diventa tutta azzurra.
  - https://www.pref.ibaraki.jp/soshiki/eigyo/promo/20260522.html
- La fioritura va da metà aprile a inizio maggio.
  - https://www.timeout.com/tokyo/things-to-do/nemophila-at-hitachi-seaside-park

**Corrette**

- "Californian wildflower" è diventato "from California and western North America". L'areale comprende anche Oregon, Nevada e Baja California.
  - https://calflora.org/app/taxon?crn=5836
- "the hills" è diventato "Miharashi Hill", perché la collina è una sola.
- "in late April" è diventato "in mid to late April". Il picco varia da metà a fine aprile.
  - https://weathernews.jp/news/202404/260185/

**Tolte**

- "has become a symbol of spring": nessuna fonte lo dice.

### Botan 牡丹 · *Paeonia × suffruticosa* · aprile–maggio

**Tenute**

- Kanji 牡丹, fioritura ad aprile–maggio.
  - https://kotobank.jp/word/%E3%83%9C%E3%82%BF%E3%83%B3-1993737
- In Cina è chiamata "re dei fiori" (花王).
  - https://www.ndl.go.jp/imagebank/column/botan
  - Kotobank (Sekai Daihyakka)
- È arrivata dalla Cina più di mille anni fa: nel periodo Nara secondo la NDL, nel periodo Heian secondo il Sekai Daihyakka.
  - NDL
  - Kotobank
- È un motivo classico del kimono e dei fusuma dipinti, come il "Botan-zu" di Kanō Sanraku al Daikaku-ji.
  - NDL
  - https://bijutsutecho.com/magazine/news/report/30128?page=4
  - https://www.fashion-press.net/news/121158
- L'Hase-dera è famoso per le peonie.
  - Kotobank (Nipponica)
  - https://rurubu.jp/andmore/spot/20001610

**Corrette**

- Il nome scientifico *Paeonia suffruticosa* è diventato *Paeonia × suffruticosa*. Il WCVP lo accetta come ibrido.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:711877-1
- "Called the king of flowers" è diventato "Known in China as…", perché l'appellativo è cinese.
- "screens" è diventato "painted sliding doors", l'esempio documentato.
- "Hase-dera in Nara" è diventato "in Nara Prefecture". Il tempio è a Sakurai, non nella città di Nara.

**Tolte**

- "tattoos": nessuna fonte affidabile.

### Asebi 馬酔木 · *Pieris japonica* · marzo–maggio

**Tenute**

- Kanji 馬酔木, specie autoctona, fioritura a marzo–maggio, grappoli pendenti di piccoli fiori bianchi a campanella.
  - https://ja.wikipedia.org/wiki/アセビ
  - https://kotobank.jp/word/%E3%82%A2%E3%82%BB%E3%83%93-3141019
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:331662-1
- La pianta è tossica (graianotossine).
  - Kotobank
  - ja.wikipedia
- I cervi di Nara la evitano, perciò al parco di Nara è abbondante.
  - ja.wikipedia (cita Tsujii 2006)
  - https://kikorin.jp/contents/library/environment/000172.html
- Compare nel Man'yōshū (10 poesie), antologia dell'VIII secolo.
  - Kotobank (Nipponica)
- **Tradizione:** si dice che il cavallo che ne mangia le foglie barcolli come ubriaco.
  - ja.wikipedia: 「…ふらつくようになる木というところからついたとされる」

**Corrette**

- "a horse that eats them staggers" è diventato "is said to stagger as if drunk": è una spiegazione del nome, non un fatto osservato.
- "the 8th-century poems" è diventato "an 8th-century poetry anthology". Alcune poesie sono del VII secolo.
- "thrives in the city's parks" è diventato "is plentiful in Nara Park".

### Sakura 桜 · *Prunus × yedoensis* 'Somei-yoshino' · fine marzo–aprile

**Tenute**

- *Prunus × yedoensis* Matsum. è il nome accettato. *Cerasus × yedoensis* è un sinonimo, usato spesso in Giappone.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:30119904-2
- Il Giappone non ha un fiore nazionale ufficiale; il ciliegio è spesso chiamato fiore nazionale.
  - https://www.nippon.com/en/articles/-/19451
- La Somei-yoshino è il ciliegio più piantato.
  - https://www.japan.travel/en/see-and-do/cherry-blossom-forecast/
  - https://www.bepal.net/archives/408289
- La piena fioritura dura circa una settimana.
  - https://tenki.jp/sakura/english/160.html
  - https://www.japan-guide.com/e/e2011_when.html
- Il paese segue il "fronte dei ciliegi" per l'hanami, il picnic sotto gli alberi.
  - japan.travel
  - https://weathernews.jp/news/202503/270195/
  - https://www.nippon.com/en/features/jg00010/hanami-flower-viewing.html
- **Tradizione:** la creazione è attribuita ai giardinieri del villaggio di Somei, oggi a Toshima (Tokyo), tra la fine del periodo Edo e l'inizio del Meiji. Il DNA conferma l'incrocio Edohigan × Ōshima-zakura, ma non prova che sia stato voluto.
  - https://adeac.jp/viewitem/toshima-history/viewer/viewer/pressH160321/data/pressH160321.pdf
  - https://scienceportal.jst.go.jp/newsflash/20190402_01/index.html

**Corrette**

- "The flower of Japan" è diventato "Often called the national flower of Japan, though none is official".
- "was bred in the village of Somei in Edo-period Tokyo" è diventato "is traditionally credited to the gardeners of Somei village … around the end of the Edo period".
- "Its bloom lasts barely a week" è diventato "Its peak lasts only about a week".
- Nella riga della specie è stata aggiunta la cultivar ('Somei-yoshino').

### Fuji 藤 · *Wisteria floribunda* · aprile–maggio

**Tenute**

- Specie endemica del Giappone e nome accettato.
  - https://ja.wikipedia.org/wiki/フジ_(植物)
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:525791-1
  - https://hosho.ees.hokudai.ac.jp/tsuyu/top/plt/pea/wisteria/flo.html
- Grappoli profumati.
  - https://plants.ces.ncsu.edu/plants/wisteria-floribunda/
- Si coltiva su pergolati di legno, i 藤棚.
  - ja.wikipedia
- Fioritura ad aprile–maggio.
  - https://www.visit-tochigi.com/plan-your-trip/things-to-do/24461/
- Il grande glicine dell'Ashikaga Flower Park risale agli anni Sessanta dell'Ottocento e attira molti visitatori ogni anno.
  - https://www.japan.travel/en/experiences-in-japan/2014/
  - https://ashikaga-kankou.jp/en/spot/flower_park

**Corrette**

- "clusters can hang longer than a metre" è diventato "in some varieties". Di solito i grappoli misurano 20–50 cm e superano il metro solo in cultivar come Kyūshaku-fuji.
  - https://www.rhs.org.uk/plants/99666/wisteria-floribunda-multijuga/details
- "purple tunnels" è diventato "shady canopies of hanging flowers". Il 藤棚 è un pergolato, e il tunnel documentato ad Ashikaga è di glicine bianco.

**Tolte**

- "among the most visited in Japan": non ci sono dati sui visitatori.

## Estate

### Himawari 向日葵 · *Helianthus annuus* · luglio–settembre

**Tenute**

- Il nome indica il girare con il sole; esiste anche la grafia 日回り. È originario del Nord America.
  - https://kotobank.jp/word/%E3%81%B2%E3%81%BE%E3%82%8F%E3%82%8A-169018
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:119003-2
- Solo le piante giovani seguono il sole.
  - https://www.pref.hokkaido.lg.jp/kn/tkn/hana/flower/hh006.html
  - Kotobank
- In Hokkaidō ci sono grandi campi, come a Hokuryū; altri sono in campagna, come a Kiyose (Tokyo).
  - Prefettura di Hokkaidō
  - https://kumanichi.com/articles/2024492
  - https://www.gotokyo.org/en/spot/ev096/index.html
- Fioritura a luglio–settembre.
  - Prefettura di Hokkaidō
  - https://allabout.co.jp/gm/gc/475032

**Corrette**

- "turning towards the sun" è diventato "turning with the sun, though only young plants really follow it".
- "the picture of a Japanese summer holiday" è diventato "a classic sight of the Japanese summer". La frase originale era un giudizio, non un fatto.

### Ajisai 紫陽花 · *Hydrangea macrophylla* · giugno–luglio

**Tenute**

- È originaria del Giappone: la forma a palla è stata selezionata dalla ガクアジサイ selvatica.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:791637-1
  - https://kotobank.jp/word/%E7%B4%AB%E9%99%BD%E8%8A%B1-424488
- È il fiore dello tsuyu.
  - https://www.mlit.go.jp/tagengo-db/common/001552568.pdf
  - https://www.japan.travel/en/sg/story/flower-Itinerary-kamakura
- I templi buddhisti di Kamakura (Meigetsu-in, Hase-dera) e di Kyoto (Mimuroto-ji, a Uji) sono meta di visite a giugno.
  - JNTO
  - https://www.japan.travel/th/th/newsletter/hydrangea-japan-five-spots/

**Corrette**

- "blue in acidic soil and pink in alkaline soil" è diventato "In acidic soil it takes up aluminium and turns blue; in neutral or alkaline soil it leans pink". Il blu dipende dall'alluminio, che diventa solubile nel suolo acido.
  - https://kotobank.jp/word/%E3%81%82%E3%81%98%E3%81%95%E3%81%84-1715901
  - https://www.nagoya-u.ac.jp/about-nu/public-relations/researchinfo/upload_images/20190402_i.pdf
- "temples" è diventato "Buddhist temples".

### Sarusuberi 百日紅 · *Lagerstroemia indica* · luglio–settembre

**Tenute**

- 百日紅 si riferisce alla fioritura lunga, quasi cento giorni.
  - https://www.pref.kyoto.jp/plant/migoro/20220729.html
  - https://www.env.go.jp/garden/kokyogaien/news/2012/08/140.html
- I petali sono increspati.
  - https://botanic.jp/plants-sa/sarusu.htm
  - Kotobank
- "Sarusuberi" viene dalla corteccia così liscia che una scimmia vi scivolerebbe.
  - https://kotobank.jp/word/%E7%99%BE%E6%97%A5%E7%B4%85-612679
  - env.go.jp
- *Lagerstroemia indica* è il nome accettato.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:553576-1

**Corrette**

- Fioritura: "July – October" è diventato "July – September", come indica l'orto botanico della Prefettura di Kyoto.
- "the trunk is so smooth that even a monkey could not climb it" è diventato "the bark is so smooth that even a monkey would slip off it", come dicono le fonti.

### Kuchinashi 梔子 · *Gardenia jasminoides* · giugno–luglio

**Tenute**

- Fiori bianchi che virano al crema, molto profumati, fioritura a giugno–luglio.
  - https://kotobank.jp/word/%E3%81%8F%E3%81%A1%E3%81%AA%E3%81%97
  - https://www.env.go.jp/garden/kokyogaien/news/2022/06/post_486_00112.html
- Il frutto, giallo-arancio, non si apre. Si usa da secoli come colorante giallo per cibi e tessuti.
  - Kotobank
- *Gardenia jasminoides* è il nome accettato.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:751073-1
- **Tradizione:** il frutto che non si apre "potrebbe" spiegare il nome 口無し, "senza bocca". Kotobank la riporta come una di due ipotesi; sulla pagina c'è "may explain".

**Corrette**

- "Creamy white" è diventato "White flowers that fade to cream".

**Tolte**

- "fills the early summer evenings": nessuna fonte dice che il profumo sia più forte di sera. Ora il profumo "fills the air in early summer".

### Hasu 蓮 · *Nelumbo nucifera* · luglio–agosto

**Tenute**

- Nel buddhismo il loto, che nasce dal fango senza macchiarsi, è simbolo di purezza.
  - https://kotobank.jp/word/%E8%93%AE%E8%8F%AF-152066
  - https://kotobank.jp/word/%E6%B3%A5%E4%B8%AD%E3%81%AE%E8%93%AE-574545
- Conviene vederlo di primo mattino.
  - https://okayama-korakuen.jp/material/files/group/3/korakuen_lotus.pdf
  - https://www.enjoytokyo.jp/article/110638/
- Fioritura a luglio–agosto; allo stagno Shinobazu, da metà luglio a metà agosto.
  - enjoytokyo
- *Nelumbo nucifera* è il nome accettato.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:605422-1

**Corrette**

- "opens at dawn and closes by early afternoon" è diventato "lasts about four days, opening at dawn and closing again by midday". Il fiore si apre all'alba, si richiude prima di mezzogiorno e dura circa quattro giorni.
  - Kōrakuen
  - https://ryukyushimpo.jp/movie/prentry-226161.html

### Hanashōbu 花菖蒲 · *Iris ensata* · giugno

**Tenute**

- È stata selezionata dal periodo Edo (Matsudaira Sadatomo, 菖翁) in centinaia di varietà, oltre 500.
  - https://kotobank.jp/word/%E3%81%AF%E3%81%AA%E3%81%97%E3%82%88%E3%81%86%E3%81%B6-3163509
  - https://www.ndl.go.jp/en/imagebank/column/hanashobu
- I fiori a petali larghi e piatti sono tipici dell'Edo-kei.
  - https://www.city.kitakyushu.lg.jp/tobata/file_0080.html
- Si coltiva in campi allagati.
  - Kotobank
  - https://www.mlit.go.jp/tagengo-db/en/H30-00520.html
- Il campo di iris del Gyoen di Meiji Jingū è al meglio a inizio e metà giugno.
  - https://www.meijijingu.or.jp/midokoro/hanasyoubu/

**Corrette**

- "purple, blue and white" è diventato "purple, white and pink". Kotobank indica il viola come colore base, poi bianco e rosa; il blu non è citato.
- "the one inside Meiji Jingū" è diventato "the one in the Inner Garden of Meiji Jingū".

## Autunno

### Kiku 菊 · *Chrysanthemum × morifolium* · ottobre–novembre

**Tenute**

- È il fiore dell'autunno ed è un kigo autunnale.
  - https://kotobank.jp/word/%E8%8F%8A-472900
- *Chrysanthemum × morifolium* (Ramat.) Hemsl. è il nome accettato.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:77111328-1
- Nelle mostre autunnali le piante sono giudicate e premiate; a Tokyo e Chiba si tengono da fine ottobre a novembre.
  - https://www.metro.tokyo.lg.jp/information/press/2024/09/2024092512
  - https://maruchiba.jp/event/detail_13346.html

**Corrette**

- "the imperial family, whose seal is a sixteen-petalled chrysanthemum" è diventato "the imperial house, whose crest is a sixteen-petalled double chrysanthemum". Il 十六葉八重表菊 è lo stemma della casa imperiale; i singoli membri usano un altro stemma.
  - https://kotobank.jp/word/%E8%8F%8A%E8%8A%B1%E7%B4%8B-472955
- "trained over a whole season" è diventato "grown and trained for a whole year", come dicono le fonti ("一年かけて").

### Rindō 竜胆 · *Gentiana scabra* · settembre–novembre

**Tenute**

- Kanji 竜胆, fioritura a settembre–novembre. La forma selvatica giapponese è *G. scabra* var. *buergeri*.
  - https://kotobank.jp/word/%E3%82%8A%E3%82%93%E3%81%A9%E3%81%86-746899
  - https://kotobank.jp/word/%E7%AB%9C%E8%83%86-149717
- I fiori si aprono al sole e restano chiusi con il cielo coperto.
  - https://www.shigei.or.jp/herbgarden/album/rinndou/album_rinndou.html
  - https://jspp.org/hiroba/q_and_a/detail.html?id=4681
- Il nome viene dal cinese 竜胆; la radice amara si usa nella medicina kampō.
  - Kotobank
  - Shigei
- **Tradizione:** una spiegazione è che il suo amaro fosse paragonato alla bile del drago invece che a quella dell'orso. Lo Shigei Herbal Garden la cita dal Shokubutsu no kanji gogen jiten (2008), insieme ad altre ipotesi.

**Corrette**

- "Deep blue" è diventato "Blue-violet" (青紫色).
- "close when clouds pass" è diventato "close again when the sky turns grey".
- "bitterer than bear's gall, as the saying went" è diventato "one explanation is…". Non è un detto documentato.

### Higanbana 彼岸花 · *Lycoris radiata* · metà–fine settembre

**Tenute**

- Fiorisce intorno all'equinozio d'autunno, sugli argini delle risaie. Foglie e fiori non si incontrano: le foglie spuntano dopo la fioritura (葉見ず花見ず).
  - https://kotobank.jp/word/%E5%BD%BC%E5%B2%B8%E8%8A%B1-608919
  - https://www.kahaku.go.jp/research/db/botany/wild_p100/autumn/23_higanbana.html
  - https://cutting-edge-research.toyaku.ac.jp/series/4255/
- Fioritura da metà a fine settembre.
  - https://weathernews.jp/news/202609/130151/
  - https://www.bepal.net/archives/590672
- Il nome inglese è "red spider lily".
  - https://www.rhs.org.uk/plants/58864/lycoris-radiata/details
  - https://plants.ces.ncsu.edu/plants/lycoris-radiata/common-name/red-spider-lily/

**Corrette**

- "It appears almost overnight" è diventato "It seems to appear all at once". Tra l'uscita dello stelo e il fiore passano circa 7–10 giorni.
  - Toyaku

### Shūmeigiku 秋明菊 · *Eriocapitella japonica* · settembre–ottobre

**Tenute**

- È un'anemone (Ranunculaceae), non un crisantemo. È abbondante a Kurama e Kibune, a nord di Kyoto, ed è detta anche キブネギク.
  - https://kotobank.jp/word/%E3%81%97%E3%82%86%E3%81%86%E3%82%81%E3%81%84%E3%81%8E%E3%81%8F-3154409
  - https://kotobank.jp/word/%E7%A7%8B%E6%98%8E%E8%8F%8A-527721
- La forma tipica è rosso-violacea; le forme bianche sono varietà da giardino. Fioritura a settembre–ottobre.
  - Kotobank

**Corrette**

- Nome scientifico: *Anemone hupehensis* var. *japonica* è un sinonimo. Il nome accettato è *Eriocapitella japonica* (Thunb.) Nakai; sulla pagina il vecchio nome resta tra parentesi.
  - https://list.worldfloraonline.org/wfo-0000535595
  - https://en.wikipedia.org/wiki/Eriocapitella_japonica
  - WCVP via GBIF
- "It grew wild around Kibune" è diventato "Long ago it came from China and ran wild; it was common around Kibune". È una pianta arrivata dalla Cina e inselvatichita, non autoctona.
- "a popular garden variety" è diventato "a garden variety": "popular" non è verificato.

### Kosumosu コスモス · *Cosmos bipinnatus* · settembre–ottobre

**Tenute**

- È originaria del Messico.
  - https://kotobank.jp/word/%E3%81%93%E3%81%99%E3%82%82%E3%81%99-1716792
- Le colline di cosmos sono una gita autunnale classica. Lo Showa Kinen Park fa un festival a settembre–ottobre; il governo giapponese la chiama "the star among Japan's autumn flowers".
  - https://www.japan.go.jp/tomodachi/2015/autumn_2015/colors_of_autumn.html
  - https://www.gotokyo.org/jp/kanko/tachikawa/event/kosumosumaturi.html

**Corrette**

- Il titolo "Kosumosu 秋桜" è diventato "Kosumosu コスモス". 秋桜 si legge アキザクラ ed è un nome alternativo; la grafia normale è in katakana.
  - https://kotobank.jp/word/%E7%A7%8B%E6%A1%9C-423039
- "arrived in the Meiji era" è diventato "reached Japan in the late 19th century". Le fonti non concordano: alla fine del periodo Edo secondo Nipponica, verso il 1887 secondo Nihon Kokugo Daijiten. La diffusione vera è del 1909.
- "is now written with the kanji for autumn cherry blossom" è diventato "is also called akizakura, autumn cherry blossom".

**Tolte**

- "pink" in "swaying pink cosmos": le colline non sono sempre rosa. Nel 2026, per esempio, il prato dello Showa Kinen aveva cosmos gialle.

### Hagi 萩 · *Lespedeza* · luglio–ottobre

**Tenute**

- Il nome indica il genere, con più specie (ヤマハギ, ミヤギノハギ…). La fioritura va da luglio a ottobre a seconda della specie.
  - https://kotobank.jp/word/%E3%81%AF%E3%81%8E-1828247
- I rami sono arcuati.
  - https://kotobank.jp/word/%E5%AE%AE%E5%9F%8E%E9%87%8E%E8%90%A9-639815
- È uno dei sette fiori d'autunno (Yamanoue no Okura, Man'yōshū).
  - Kotobank
  - https://kotobank.jp/word/%E7%A7%8B%E3%81%AE%E4%B8%83%E8%8D%89-24593
- È la pianta più cantata del Man'yōshū: 141 poesie secondo Nipponica, 142 secondo altre fonti, contro le circa 120 dell'ume.
  - Kotobank
  - https://www.city.sakura.lg.jp/material/files/group/61/aki-syokubutu.pdf

**Corrette**

- "tiny purple-pink flowers" è diventato "small reddish-purple flowers" (紅紫色).
- "Japan's oldest anthology of poetry" è diventato "Japan's oldest surviving anthology of waka poetry". Il Kaifūsō (751), poesia in cinese, è più antico.
  - https://kotobank.jp/word/%E4%B8%87%E8%91%89%E9%9B%86-138169
  - https://en.wikipedia.org/wiki/Kaif%C5%ABs%C5%8D

## Inverno

### Fukujusō 福寿草 · *Adonis ramosa* · gennaio–marzo

**Tenute**

- *A. ramosa* Franch. è il nome accettato della fukujusō giapponese; *A. amurensis* era un nome applicato per errore. Il nome inglese "Amur adonis" è usato per questa pianta anche dalla NDL.
  - https://hosho.ees.hokudai.ac.jp/tsuyu/top/plt/buttercup/adonis/ram.html
  - https://www.ndl.go.jp/en/nature/21
- Il nome significa "fortuna e lunga vita". Dall'inizio del periodo Edo è un fiore di Capodanno (altro nome: 元日草).
  - https://www.kensetsu.metro.tokyo.lg.jp/documents/d/kensetsu/flower20250127
  - https://kotobank.jp/word/福寿草-125367
  - NDL
- Si apre solo al sole e lo segue. I petali lucidi scaldano il centro del fiore e attirano i primi insetti.
  - https://www.yamakei-online.com/yama-ya/detail.php?id=79
  - Kudo 1995, Oikos 72:14–20: https://data.zhenzhi.com/details/1/991109023
- Fioritura a gennaio–marzo.
  - Parco Inokashira
  - https://www.pref.kyoto.jp/plant/migoro/20220218.html

**Corrette**

- "a welcome refuge for the first insects" è diventato "drawing the first insects of the year". Il "rifugio" non è documentato.
- "it is a classic decoration" è diventato "since the Edo period it has been a classic flower for the New Year".

### Ryū no tama 竜の玉 · *Ophiopogon japonicus* · inverno

**Tenute**

- ジャノヒゲ è detta anche リュウノヒゲ ("barba di drago"). È una copertura del suolo comune nei giardini.
  - https://ja.wikipedia.org/wiki/ジャノヒゲ
  - https://kotobank.jp/word/%E3%81%98%E3%82%84%E3%81%AE%E3%81%B2%E3%81%92-3155499
- Le "bacche" sono in realtà semi nudi: il pericarpo non si sviluppa.
  - Kotobank (Nipponica)
  - ja.wikipedia
- Lanciati a terra rimbalzano, tanto che in alcune zone si chiamavano はずみ玉. I bambini ci giocano. Queste sono fonti divulgative e orticole, concordi tra loro.
  - https://www.uekipedia.jp/%E5%B1%B1%E9%87%8E%E8%8D%89/%E3%82%B8%E3%83%A3%E3%83%8E%E3%83%92%E3%82%B2/?mobile=1
  - https://hanamokusanpo.jp/other_book/78966
  - https://www.tajima.or.jp/nature/plant/185100/
  - Kotobank (Heibonsha: 「丸い種子は子どもが遊びに使う」)

**Corrette**

- "cobalt-blue" è diventato "deep blue" (濃青紫色, るり色).
- "a winter game for children" è diventato "children have long played with them". Che sia un gioco invernale non è documentato.

### Kantsubaki 寒椿 · *Camellia hiemalis* · dicembre–febbraio

**Tenute**

- È un arbusto basso, spesso a portamento orizzontale, che fiorisce nei mesi più freddi.
  - https://www.ffpri.go.jp/kys/business/jumokuen/jumoku/zukan/kantubaki.html
  - https://www.midorimachi.jp/flower/detail.php?id=76
  - https://gkzplant.sakura.ne.jp/mokuhon/syousai/kagyou/ka/kanntubaki.html
- Perde i petali uno a uno, come la sasanqua. La camelia di primavera (*C. japonica*) invece cade a fiore intero.
  - GKZ
  - https://www.ffpri.go.jp/skk/kenkyushokai/sikokudoshokubutu/sazanka.html

**Corrette**

- Il nome scientifico "*Camellia sasanqua* × *japonica*" non è un nome valido. Il WCVP accetta *Camellia hiemalis* Nakai; l'FFPRI la tratta come cultivar di sasanqua.
- "bright crimson" è diventato "deep pink to red" (濃桃色ないし紅色).

**Tolte**

- L'origine ibrida sasanqua × japonica, implicita nel vecchio nome: è solo un'ipotesi.
  - https://www.sekisuihouse.co.jp/planting/kantsubaki_book.pdf
  - https://gardenstory.jp/plants/33372

### Suisen 水仙 · *Narcissus tazetta* subsp. *chinensis* · fine dicembre–febbraio

**Tenute**

- I fiori sono bianchi, profumati e con una coppa gialla.
  - https://kotobank.jp/word/スイセン-753248
- Il nome inglese è "Chinese sacred narcissus".
  - https://www.mq.edu.au/__data/assets/pdf_file/0017/1271114/Plant-of-the-week-Chinese-Sacred-Lily-Narcissus-tazetta-subsp.-chinensis.pdf
- Fu portata dalla Cina in tempi antichi e oggi cresce allo stato selvatico sulle coste calde.
  - https://www.mhlw.go.jp/stf/seisakunitsuite/bunya/0000075843.html
  - Kotobank
- Le colonie della costa di Echizen (Fukui) e di Awaji (Nada Kuroiwa) coprono pendii ripidi.
  - https://fuku-iro.jp/blog/detail_29.html
  - https://www.city.minamiawaji.hyogo.jp/site/suisenkyou/

**Corrette**

- Nome scientifico: var. *chinensis* è un sinonimo; il nome accettato è subsp. *chinensis* (M.Roem.) Masam. & Yanagita.
- Fioritura: "Late December – March" è diventato "Late December – February" (MHLW: dicembre–febbraio; Awaji: fino al 1° marzo).
- "whole cliffs" è diventato "whole steep slopes".

**Tolte**

- "windswept": nessuna fonte.

### Ume 梅 · *Prunus mume* · gennaio–marzo

**Tenute**

- *Prunus mume* è il nome accettato; *Armeniaca mume* è un sinonimo. È originario della Cina ed è arrivato in Giappone entro il periodo Nara.
  - https://www.ndl.go.jp/en/gallery/exhibitions/202501
- Fiorisce nelle settimane fredde prima della primavera, a febbraio–marzo; le varietà precoci da gennaio.
  - https://www.digital-museum.hiroshima-u.ac.jp/~main/index.php/Armeniaca_mume
- Nel Man'yōshū compare in circa 120 poesie, il ciliegio in circa un terzo.
  - NDL
  - https://www.dwc.doshisha.ac.jp/research/faculty_column/14228
  - https://faculty.seitoku.ac.jp/arts-sciences/2024/04/09/%E3%80%90%E3%82%B3%E3%83%A9%E3%83%A0%E3%80%91%E3%80%8E%E4%B8%87%E8%91%89%E9%9B%86%E3%80%8F%E3%81%AE%E6%A1%9C/
- Il Kitano Tenmangū di Kyoto celebra il 梅花祭 ogni 25 febbraio.
  - https://kitanotenmangu.or.jp/event/
  - https://ja.kyoto.travel/event/single.php?event_id=2595

**Corrette**

- "The first blossom of the year" è diventato "One of the first trees to blossom". Fukujusō, suisen e kantsubaki fioriscono prima o insieme.
- "Before the cherry, it was the flower poets loved most" è diventato "In the Man'yōshū poems of the Nara period it appears about three times as often as the cherry". Il fiore più cantato del Man'yōshū è lo hagi.

### Habotan 葉牡丹 · *Brassica oleracea* (Acephala Group) · dicembre–febbraio

**Tenute**

- Il nome significa "peonia di foglie".
  - https://www.yamakei-online.com/yama-ya/detail.php?id=1319
- È arrivato in Giappone nel periodo Edo ed è stato selezionato lì.
  - https://kotobank.jp/word/%E3%81%AF%E3%81%BC%E3%81%9F%E3%82%93-3163586
  - https://kotobank.jp/word/%E8%91%89%E7%89%A1%E4%B8%B9-604321
- Con il freddo il centro della rosetta diventa bianco o rosa-viola.
  - Kotobank (Nipponica)
  - https://www.pref.mie.lg.jp/fukyuc/hp/31272029995.htm
- Decora giardini e composizioni floreali a Capodanno.
  - Kotobank (Heibonsha, Britannica)
  - Prefettura di Mie

**Corrette**

- Nome scientifico: var. *acephala* è un sinonimo di *B. oleracea* nel WCVP. Ora c'è "*Brassica oleracea* (Acephala Group)".
- "a cabbage bred in Edo-period Japan" è diventato "reached Japan in the Edo period and was bred there".
- "rosette of leaves, which turn…" è diventato "whose centre turns…": si colora solo il centro.
- "decorates gates and doorsteps" è diventato "brightens gardens and flower arrangements". Cancelli e soglie compaiono solo su siti commerciali.
