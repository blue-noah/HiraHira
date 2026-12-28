# Sources for the home page: the flowers and the general sentences

This document collects the sources for the facts written in `web/site/index.html`, the English home page. The text had been written by a model without sources. Every claim was searched on the web on 11 December 2026 and had one of three outcomes:

- **kept**, because the sources confirm it;
- **corrected**, because it was inaccurate;
- **removed**, because no reliable source confirms it.

Since the site is generated, the names and species come from the catalogue in `crates/hirahira_garden/src/japan.rs` and the kanji, months and descriptions from `site/data/flowers.toml`. Both were checked again on 19 December 2026: the table and the corrections of that check are in `docs/plans/blossom-catalogue-check.md`, and the entries below carry its corrections. The English common names on the generated site are the catalogue's, which are sometimes the name of the genus where the hand-written page had the species ("Forsythia" for "Weeping forsythia", "Pheasant's eye" for "Amur adonis"): both are attested, and the entries below keep the names this check found.

Some claims were kept as **tradition**: the sources report them as a popular explanation or as one among several hypotheses. On the page they are worded accordingly ("is said to", "traditionally credited", "one explanation is", "may explain").

## How to read the sources

- **Scientific names.** POWO (Kew) does not answer automated requests, because it returns a 403 error. The accepted names are therefore checked against the **WCVP**, the checklist POWO is based on, through the GBIF API (dataset `f382f0ce-323a-4091-bb9f-add557f3a9a2`). A name is checked, for example, with `https://api.gbif.org/v1/species/search?datasetKey=f382f0ce-323a-4091-bb9f-add557f3a9a2&q=Camellia%20hiemalis`. The POWO URLs listed below are the species pages and open in a browser.
- **Flowering.** The periods refer to Honshū, usually the Tokyo or Kyoto area, except where a precise place is given.
- **Main sources.** Kotobank (コトバンク: Nipponica, Heibonsha Sekai Daihyakka, Daijisen, Nihon Kokugo Daijiten, Britannica Japan), Japanese public bodies, botanical gardens, universities, temples and shrines, JNTO. Some Kotobank URLs do not open from scripts, but the quoted text appears in the search results.
- **Project rule.** No funerary or war-related content has been added, even where the sources report it: the graves for the higanbana, the falling of the camellia, Michizane's anniversary for 25 February.

## General sentences

**Kept**

- *Hira hira* describes the movement of light, thin things: falling petals, a butterfly, a waved handkerchief. It is a mimetic word (擬態語).
  - https://kotobank.jp/word/%E3%81%B2%E3%82%89%E3%81%B2%E3%82%89-613943 (Daijisen: 「薄くて軽いものが揺れ動くさま」, examples 「花びらがひらひら舞い落ちる」 and 「ハンカチをひらひらさせる」; Nihon Kokugo Daijiten: 「鳥や蝶など、また紙・布・葉など薄いものが空中にひるがえるさま」)
  - https://www.sakigake.jp/special/2020/haiku/article_31.jsp (Kishimoto Naoki, Akita Sakigake Shimpō: 「散る花や蝶に用いる『ひらひら』は代表的な擬態語」)
- The rainy season starts in June. In Kantō–Kōshin the 梅雨入り falls on average around 7 June (1991–2020 average).
  - https://www.data.jma.go.jp/cpd/baiu/kako_baiu09.html
- Spring, from March (forsythia) to May (wisteria): see the entries for Rengyō and Fuji.
- Autumn, from the bush clover and spider lilies of September: the game's autumn begins on 1 September. The JMA normal (1991–2020) for the first flowers of ヤマハギ is 11 August in Tokyo and 26 August in Kyoto; for the higanbana see its entry.
  - https://www.data.jma.go.jp/sakura/data/pdf/008.pdf

**Corrected**

- "the Japanese word for the way petals flutter as they fall" became "a Japanese word for the way light, thin things flutter, like petals drifting down". The word is not only about petals.
- Frequently asked questions: "onomatopoeia … like petals, butterflies or a ribbon" became "mimetic word … like falling petals, a butterfly or a waved handkerchief". The ribbon does not appear in the dictionaries, the handkerchief does (Daijisen example).
- "24 real Japanese flowers … each blooming at the time it blooms in Kyoto and Tokyo" became "24 real plants seen in Japan … each placed in the season it is at its best around Tokyo and Kyoto". Some plants are not Japanese (nemophila, sunflower, cosmos). Two are not flowers: ryū no tama are seeds, habotan are leaves.
- Introduction to the flowers: "a real plant of the Japanese garden, drawn in the season it actually blooms" became "a real plant grown in Japan, drawn in the season it is at its best", for the same reason.
- Alternative texts:
  - forsythia "four-petalled" became "four-lobed", because the corolla is joined and divided into four lobes;
  - the ryū no tama seeds went from "cobalt-blue" to "deep blue";
  - the winter camellia went from "crimson" to "red";
  - the description of the spring image now says "filling the board" instead of "stacked in a column", which did not match the image.

- Autumn: "From the autumn equinox" became "From the bush clover and spider lilies of September" (19 December 2026). The game's autumn begins on 1 September, three weeks before the equinox.

**Removed**

- Autumn, "to the first frosts of November": I found no source on the date of the first frost in Tokyo or Kyoto. The sentence is now "to the late blooms of November", which refers to the November flowering in the entries (chrysanthemum, gentian).

**Structured data and other texts**

The JSON-LD (`VideoGame`) describes only the game and contains no botanical or historical facts. The same goes for the titles and the meta descriptions: there was nothing to verify.

## Spring

### Rengyō 連翹 · *Forsythia suspensa* · March–April

**Kept**

- Kanji 連翹, flowering in March–April (early spring), yellow four-lobed flowers that appear on the branches before the leaves.
  - https://ja.wikipedia.org/wiki/レンギョウ
  - https://kotobank.jp/word/%E3%82%8C%E3%82%93%E3%81%8E%E3%82%88%E3%81%86-3176099
  - https://www.rhs.org.uk/plants/7260/forsythia-suspensa/details
- *Forsythia suspensa* (Thunb.) Vahl is the accepted name. The species is native to China.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:608900-1
  - https://plants.ces.ncsu.edu/plants/forsythia-suspensa/
- It arrived from China in ancient times ("日本への渡来は古く").
  - ja.wikipedia
  - Kotobank (Sekai Daihyakka)
- It is planted in gardens and its fruits are used in traditional medicine; they are in the Japanese Pharmacopoeia.
  - Kotobank
  - https://www.pmda.go.jp/PmdaSearch/iyakuDetail/GeneralList/5100185

**Corrected**

- The English name "Forsythia" became "Weeping forsythia", the name of the species. "Forsythia" denotes the genus.

### Nemofira ネモフィラ · *Nemophila menziesii* · April–May

**Kept**

- *N. menziesii* is the accepted name. It is called "baby blue eyes", has sky-blue petals and a white, speckled centre.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:432472-1
  - https://en.wikipedia.org/wiki/Nemophila_menziesii
- At Hitachi Seaside Park (Ibaraki) Miharashi Hill turns entirely sky blue.
  - https://www.pref.ibaraki.jp/soshiki/eigyo/promo/20260522.html
- Flowering runs from mid-April to early May.
  - https://www.timeout.com/tokyo/things-to-do/nemophila-at-hitachi-seaside-park

**Corrected**

- "Californian wildflower" became "from California and western North America". The range also includes Oregon, Nevada and Baja California.
  - https://calflora.org/app/taxon?crn=5836
- "the hills" became "Miharashi Hill", because there is only one hill.
- "in late April" became "in mid to late April". The peak varies from mid to late April.
  - https://weathernews.jp/news/202404/260185/

**Removed**

- "has become a symbol of spring": no source says so.

### Botan 牡丹 · *Paeonia × suffruticosa* · April–May

**Kept**

- Kanji 牡丹, flowering in April–May.
  - https://kotobank.jp/word/%E3%83%9C%E3%82%BF%E3%83%B3-1993737
- In China it is called the "king of flowers" (花王).
  - https://www.ndl.go.jp/imagebank/column/botan
  - Kotobank (Sekai Daihyakka)
- It arrived from China more than a thousand years ago: in the Nara period according to the NDL, in the Heian period according to the Sekai Daihyakka.
  - NDL
  - Kotobank
- It is a classic motif of kimono and of painted fusuma, such as Kanō Sanraku's "Botan-zu" at Daikaku-ji.
  - NDL
  - https://bijutsutecho.com/magazine/news/report/30128?page=4
  - https://www.fashion-press.net/news/121158
- Hase-dera is famous for its peonies.
  - Kotobank (Nipponica)
  - https://rurubu.jp/andmore/spot/20001610

**Corrected**

- The scientific name *Paeonia suffruticosa* became *Paeonia × suffruticosa*. The WCVP accepts it as a hybrid.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:711877-1
- "Called the king of flowers" became "Known in China as…", because the epithet is Chinese.
- "screens" became "painted sliding doors", the documented example.
- "Hase-dera in Nara" became "in Nara Prefecture". The temple is in Sakurai, not in the city of Nara.

**Removed**

- "tattoos": no reliable source.

### Asebi 馬酔木 · *Pieris japonica* · March–May

**Kept**

- Kanji 馬酔木, native species, flowering in March–May, drooping clusters of small white bell-shaped flowers.
  - https://ja.wikipedia.org/wiki/アセビ
  - https://kotobank.jp/word/%E3%82%A2%E3%82%BB%E3%83%93-3141019
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:331662-1
- The plant is toxic (grayanotoxins).
  - Kotobank
  - ja.wikipedia
- The deer of Nara avoid it, which is why it is plentiful in Nara Park.
  - ja.wikipedia (cites Tsujii 2006)
  - https://kikorin.jp/contents/library/environment/000172.html
- It appears in the Man'yōshū (10 poems), an 8th-century anthology.
  - Kotobank (Nipponica)
- **Tradition:** it is said that a horse that eats its leaves staggers as if drunk.
  - ja.wikipedia: 「…ふらつくようになる木というところからついたとされる」

**Corrected**

- "a horse that eats them staggers" became "is said to stagger as if drunk": it is an explanation of the name, not an observed fact.
- "the 8th-century poems" became "an 8th-century poetry anthology". Some of the poems are from the 7th century.
- "thrives in the city's parks" became "is plentiful in Nara Park".

### Sakura 桜 · *Prunus × yedoensis* 'Somei-yoshino' · late March–April

**Kept**

- *Prunus × yedoensis* Matsum. is the accepted name. *Cerasus × yedoensis* is a synonym, often used in Japan.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:30119904-2
- Japan has no official national flower; the cherry is often called the national flower.
  - https://www.nippon.com/en/articles/-/19451
- Somei-yoshino is the most widely planted cherry.
  - https://www.japan.travel/en/see-and-do/cherry-blossom-forecast/
  - https://www.bepal.net/archives/408289
- Full bloom lasts about a week.
  - https://tenki.jp/sakura/english/160.html
  - https://www.japan-guide.com/e/e2011_when.html
- The country follows the "cherry blossom front" for hanami, the picnic under the trees.
  - japan.travel
  - https://weathernews.jp/news/202503/270195/
  - https://www.nippon.com/en/features/jg00010/hanami-flower-viewing.html
- **Tradition:** its creation is credited to the gardeners of the village of Somei, today in Toshima (Tokyo), between the late Edo period and the early Meiji period. DNA confirms the Edohigan × Ōshima-zakura cross, but does not prove it was intentional.
  - https://adeac.jp/viewitem/toshima-history/viewer/viewer/pressH160321/data/pressH160321.pdf
  - https://scienceportal.jst.go.jp/newsflash/20190402_01/index.html

**Added on 28 December 2026, for the first plate of the atlas (ADR 0051)**

- The notch at the tip of the petals tells a cherry from a plum, whose petals are round.
  - https://www.nippon.com/en/articles/-/18911
  - https://gardens.duke.edu/cherry-blossoms/cherry-identification/
- It opens pale pink and turns almost white; the base of the petals and the stamens redden before they fall.
  - https://weathernews.jp/news/202504/020135/
- It does not set seed with its own pollen, and its trees are grafts or cuttings of one another: a clone.
  - https://www.biorxiv.org/content/10.1101/573451v1.full-text
  - https://www.ncbi.nlm.nih.gov/pmc/articles/PMC11369696/
  - https://cir.nii.ac.jp/crid/1390282680186299776?lang=en
- Being a clone is why trees in the same conditions flower together.
  - https://scienceportal.jst.go.jp/newsflash/20190402_01/index.html
  - https://news.mynavi.jp/techplus/article/dokodemo_science-72/

**Corrected**

- "The flower of Japan" became "Often called the national flower of Japan, though none is official".
- "was bred in the village of Somei in Edo-period Tokyo" became "is traditionally credited to the gardeners of Somei village … around the end of the Edo period".
- "Its bloom lasts barely a week" became "Its peak lasts only about a week".
- The cultivar ('Somei-yoshino') was added to the species line.

### Fuji 藤 · *Wisteria floribunda* · April–May

**Kept**

- Species endemic to Japan and accepted name.
  - https://ja.wikipedia.org/wiki/フジ_(植物)
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:525791-1
  - https://hosho.ees.hokudai.ac.jp/tsuyu/top/plt/pea/wisteria/flo.html
- Fragrant clusters.
  - https://plants.ces.ncsu.edu/plants/wisteria-floribunda/
- It is grown on wooden trellises, the 藤棚.
  - ja.wikipedia
- Flowering in April–May.
  - https://www.visit-tochigi.com/plan-your-trip/things-to-do/24461/
- The great wisteria of Ashikaga Flower Park dates back to the 1860s and draws many visitors every year.
  - https://www.japan.travel/en/experiences-in-japan/2014/
  - https://ashikaga-kankou.jp/en/spot/flower_park

**Corrected**

- "clusters can hang longer than a metre" became "in some varieties". The clusters usually measure 20–50 cm and exceed a metre only in cultivars such as Kyūshaku-fuji.
  - https://www.rhs.org.uk/plants/99666/wisteria-floribunda-multijuga/details
- "purple tunnels" became "shady canopies of hanging flowers". The 藤棚 is a trellis, and the tunnel documented at Ashikaga is of white wisteria.

**Removed**

- "among the most visited in Japan": there are no visitor figures.

## Summer

### Himawari 向日葵 · *Helianthus annuus* · July–September

**Kept**

- The name refers to turning with the sun; the spelling 日回り also exists. It is native to North America.
  - https://kotobank.jp/word/%E3%81%B2%E3%81%BE%E3%82%8F%E3%82%8A-169018
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:119003-2
- Only young plants follow the sun.
  - https://www.pref.hokkaido.lg.jp/kn/tkn/hana/flower/hh006.html
  - Kotobank
- In Hokkaidō there are large fields, such as at Hokuryū; others are in the countryside, such as at Kiyose (Tokyo).
  - Hokkaidō Prefecture
  - https://kumanichi.com/articles/2024492
  - https://www.gotokyo.org/en/spot/ev096/index.html
- Flowering in July–September.
  - Hokkaidō Prefecture
  - https://allabout.co.jp/gm/gc/475032

**Corrected**

- "turning towards the sun" became "turning with the sun, though only young plants really follow it".
- "the picture of a Japanese summer holiday" became "a classic sight of the Japanese summer". The original sentence was a judgement, not a fact.

### Ajisai 紫陽花 · *Hydrangea macrophylla* · June–July

**Kept**

- It is native to Japan: the mophead form was selected from the wild ガクアジサイ.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:791637-1
  - https://kotobank.jp/word/%E7%B4%AB%E9%99%BD%E8%8A%B1-424488
- It is the flower of tsuyu.
  - https://www.mlit.go.jp/tagengo-db/common/001552568.pdf
  - https://www.japan.travel/en/sg/story/flower-Itinerary-kamakura
- The Buddhist temples of Kamakura (Meigetsu-in, Hase-dera) and of Kyoto (Mimuroto-ji, in Uji) are destinations for visits in June.
  - JNTO
  - https://www.japan.travel/th/th/newsletter/hydrangea-japan-five-spots/

**Corrected**

- "blue in acidic soil and pink in alkaline soil" became "In acidic soil it takes up aluminium and turns blue; in neutral or alkaline soil it leans pink". The blue depends on aluminium, which becomes soluble in acidic soil.
  - https://kotobank.jp/word/%E3%81%82%E3%81%98%E3%81%95%E3%81%84-1715901
  - https://www.nagoya-u.ac.jp/about-nu/public-relations/researchinfo/upload_images/20190402_i.pdf
- "temples" became "Buddhist temples".

### Sarusuberi 百日紅 · *Lagerstroemia indica* · July–September

**Kept**

- 百日紅 refers to the long flowering, almost a hundred days.
  - https://www.pref.kyoto.jp/plant/migoro/20220729.html
  - https://www.env.go.jp/garden/kokyogaien/news/2012/08/140.html
- The petals are crinkled.
  - https://botanic.jp/plants-sa/sarusu.htm
  - Kotobank
- "Sarusuberi" comes from the bark being so smooth that a monkey would slip off it.
  - https://kotobank.jp/word/%E7%99%BE%E6%97%A5%E7%B4%85-612679
  - env.go.jp
- *Lagerstroemia indica* is the accepted name.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:553576-1

**Corrected**

- Flowering: "July – October" became "July – September", as the Kyoto Prefecture botanical garden states.
- "the trunk is so smooth that even a monkey could not climb it" became "the bark is so smooth that even a monkey would slip off it", as the sources say.

### Kuchinashi 梔子 · *Gardenia jasminoides* · June–July

**Kept**

- White flowers that turn cream, very fragrant, flowering in June–July.
  - https://kotobank.jp/word/%E3%81%8F%E3%81%A1%E3%81%AA%E3%81%97
  - https://www.env.go.jp/garden/kokyogaien/news/2022/06/post_486_00112.html
- The fruit, yellow-orange, does not split open. It has been used for centuries as a yellow dye for food and textiles.
  - Kotobank
- *Gardenia jasminoides* is the accepted name.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:751073-1
- **Tradition:** the fruit that does not open "might" explain the name 口無し, "without a mouth". Kotobank reports it as one of two hypotheses; the page says "may explain".

**Corrected**

- "Creamy white" became "White flowers that fade to cream".

**Removed**

- "fills the early summer evenings": no source says the scent is stronger in the evening. The scent now "fills the air in early summer".

### Hasu 蓮 · *Nelumbo nucifera* · July–August

**Kept**

- In Buddhism the lotus, which rises from the mud unstained, is a symbol of purity.
  - https://kotobank.jp/word/%E8%93%AE%E8%8F%AF-152066
  - https://kotobank.jp/word/%E6%B3%A5%E4%B8%AD%E3%81%AE%E8%93%AE-574545
- It is best seen early in the morning.
  - https://okayama-korakuen.jp/material/files/group/3/korakuen_lotus.pdf
  - https://www.enjoytokyo.jp/article/110638/
- Flowering in July–August; at Shinobazu Pond, from mid-July to mid-August.
  - enjoytokyo
- *Nelumbo nucifera* is the accepted name.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:605422-1

**Corrected**

- "opens at dawn and closes by early afternoon" became "lasts about four days, opening at dawn and closing again by midday". The flower opens at dawn, closes again before midday and lasts about four days.
  - Kōrakuen
  - https://ryukyushimpo.jp/movie/prentry-226161.html

### Hanashōbu 花菖蒲 · *Iris ensata* · June

**Kept**

- Since the Edo period (Matsudaira Sadatomo, 菖翁) it has been bred into hundreds of varieties, more than 500.
  - https://kotobank.jp/word/%E3%81%AF%E3%81%AA%E3%81%97%E3%82%88%E3%81%86%E3%81%B6-3163509
  - https://www.ndl.go.jp/en/imagebank/column/hanashobu
- Flowers with broad, flat petals are typical of the Edo-kei.
  - https://www.city.kitakyushu.lg.jp/tobata/file_0080.html
- It is grown in flooded fields.
  - Kotobank
  - https://www.mlit.go.jp/tagengo-db/en/H30-00520.html
- The iris field in the Gyoen of Meiji Jingū is at its best in early and mid-June.
  - https://www.meijijingu.or.jp/midokoro/hanasyoubu/

**Corrected**

- "purple, blue and white" became "purple, white and pink". Kotobank gives purple as the base colour, then white and pink; blue is not mentioned.
- "the one inside Meiji Jingū" became "the one in the Inner Garden of Meiji Jingū".

## Autumn

### Kiku 菊 · *Chrysanthemum × morifolium* · October–November

**Kept**

- It is the flower of autumn and an autumn kigo.
  - https://kotobank.jp/word/%E8%8F%8A-472900
- *Chrysanthemum × morifolium* (Ramat.) Hemsl. is the accepted name.
  - https://powo.science.kew.org/taxon/urn:lsid:ipni.org:names:77111328-1
- At the autumn shows the plants are judged and awarded prizes; in Tokyo and Chiba they are held from late October into November.
  - https://www.metro.tokyo.lg.jp/information/press/2024/09/2024092512
  - https://maruchiba.jp/event/detail_13346.html

**Corrected**

- "the imperial family, whose seal is a sixteen-petalled chrysanthemum" became "the imperial house, whose crest is a sixteen-petalled double chrysanthemum". The 十六葉八重表菊 is the crest of the imperial house; individual members use another crest.
  - https://kotobank.jp/word/%E8%8F%8A%E8%8A%B1%E7%B4%8B-472955
- "trained over a whole season" became "grown and trained for a whole year", as the sources say ("一年かけて").

### Rindō 竜胆 · *Gentiana scabra* var. *buergeri* · September–November

**Kept**

- Kanji 竜胆, flowering in September–November. The wild Japanese form is *G. scabra* var. *buergeri*.
  - https://kotobank.jp/word/%E3%82%8A%E3%82%93%E3%81%A9%E3%81%86-746899
  - https://kotobank.jp/word/%E7%AB%9C%E8%83%86-149717
- The flowers open in the sun and stay closed when the sky is overcast.
  - https://www.shigei.or.jp/herbgarden/album/rinndou/album_rinndou.html
  - https://jspp.org/hiroba/q_and_a/detail.html?id=4681
- The name comes from the Chinese 竜胆; the bitter root is used in kampō medicine.
  - Kotobank
  - Shigei
- **Tradition:** one explanation is that its bitterness was compared to a dragon's gall instead of a bear's. The Shigei Herbal Garden quotes it from the Shokubutsu no kanji gogen jiten (2008), together with other hypotheses.

**Corrected**

- Scientific name (19 December 2026): *Gentiana scabra* became *Gentiana scabra* var. *buergeri*, the Japanese リンドウ. The variety is accepted by the WCVP and by the WFO, and is YList's standard name for リンドウ (FOJ 7003).
  - WCVP via GBIF: https://api.gbif.org/v1/species/search?datasetKey=f382f0ce-323a-4091-bb9f-add557f3a9a2&q=Gentiana%20scabra%20var.%20buergeri
  - WFO Plant List 2026-06 via ChecklistBank: https://api.checklistbank.org/dataset/2004/match/nameusage?q=Gentiana%20scabra%20var.%20buergeri
  - http://ylist.info/ylist_detail_display.php?pass=7003
- "Deep blue" became "Blue-violet" (青紫色).
- "close when clouds pass" became "close again when the sky turns grey".
- "bitterer than bear's gall, as the saying went" became "one explanation is…". It is not a documented saying.

### Higanbana 彼岸花 · *Lycoris radiata* · mid–late September

**Kept**

- It flowers around the autumn equinox, on the banks of rice paddies. Leaves and flowers never meet: the leaves come up after flowering (葉見ず花見ず).
  - https://kotobank.jp/word/%E5%BD%BC%E5%B2%B8%E8%8A%B1-608919
  - https://www.kahaku.go.jp/research/db/botany/wild_p100/autumn/23_higanbana.html
  - https://cutting-edge-research.toyaku.ac.jp/series/4255/
- Flowering from mid to late September.
  - https://weathernews.jp/news/202609/130151/
  - https://www.bepal.net/archives/590672
- The English name is "red spider lily".
  - https://www.rhs.org.uk/plants/58864/lycoris-radiata/details
  - https://plants.ces.ncsu.edu/plants/lycoris-radiata/common-name/red-spider-lily/

**Corrected**

- "It appears almost overnight" became "It seems to appear all at once". About 7–10 days pass between the stem coming up and the flower.
  - Toyaku

### Shūmeigiku 秋明菊 · *Eriocapitella japonica* · September–October

**Kept**

- It is an anemone (Ranunculaceae), not a chrysanthemum. It is plentiful at Kurama and Kibune, north of Kyoto, and is also called キブネギク.
  - https://kotobank.jp/word/%E3%81%97%E3%82%86%E3%81%86%E3%82%81%E3%81%84%E3%81%8E%E3%81%8F-3154409
  - https://kotobank.jp/word/%E7%A7%8B%E6%98%8E%E8%8F%8A-527721
- The typical form is reddish-purple; the white forms are garden varieties. Flowering in September–October.
  - Kotobank

**Corrected**

- Scientific name: *Anemone hupehensis* var. *japonica* is a synonym. The accepted name is *Eriocapitella japonica* (Thunb.) Nakai; on the page the old name stays in brackets.
  - https://list.worldfloraonline.org/wfo-0000535595
  - https://en.wikipedia.org/wiki/Eriocapitella_japonica
  - WCVP via GBIF
- "It grew wild around Kibune" became "Long ago it came from China and ran wild; it was common around Kibune". It is a plant that came from China and went wild, not a native one.
- "a popular garden variety" became "a garden variety": "popular" is not verified.
- 19 December 2026: "it is an anemone" became "it is no chrysanthemum but a Japanese anemone, of the buttercup family", because the accepted genus is now *Eriocapitella*, not *Anemone*. The catalogue had gone back to *Anemone hupehensis* var. *japonica* when the site began to be written from it: it is *Eriocapitella japonica* again, without the synonym.
- 28 December 2026: added that the light of the game's autumn turns the drawing cream: it is about the game, not the plant.
- 19 December 2026: "the white form drawn here is a garden variety" became "the white form with few sepals drawn here is one of the garden hybrids sold under its name". The plant itself is double, with many pale red-purple petal-like sepals; white flowers with few sepals belong to hybrids with other species, which have confused the name.
  - https://ja.wikipedia.org/wiki/シュウメイギク (「多数の赤紫色の花弁状の萼片」, 「他種との交配品種が市販されるようになり、弁数が少ない品種や白色の品種が多く栽培されて名称の混乱が見られる」)
  - https://kotobank.jp/word/%E7%A7%8B%E6%98%8E%E8%8F%8A-527721 (Nihon Kokugo Daijiten: 「淡紅紫色で、径約五センチメートルの八重咲きの花」)

### Kosumosu コスモス · *Cosmos bipinnatus* · September–October

**Kept**

- It is native to Mexico.
  - https://kotobank.jp/word/%E3%81%93%E3%81%99%E3%82%82%E3%81%99-1716792
- Cosmos hills are a classic autumn outing. Showa Kinen Park holds a festival in September–October; the Japanese government calls it "the star among Japan's autumn flowers".
  - https://www.japan.go.jp/tomodachi/2015/autumn_2015/colors_of_autumn.html
  - https://www.gotokyo.org/jp/kanko/tachikawa/event/kosumosumaturi.html

**Corrected**

- The title "Kosumosu 秋桜" became "Kosumosu コスモス". 秋桜 is read アキザクラ and is an alternative name; the normal spelling is in katakana.
  - https://kotobank.jp/word/%E7%A7%8B%E6%A1%9C-423039
- "arrived in the Meiji era" became "reached Japan in the late 19th century". The sources disagree: at the end of the Edo period according to Nipponica, around 1887 according to the Nihon Kokugo Daijiten. The real spread dates from 1909.
- "is now written with the kanji for autumn cherry blossom" became "is also called akizakura, autumn cherry blossom".

**Removed**

- "pink" in "swaying pink cosmos": the hills are not always pink. In 2026, for example, the Showa Kinen meadow had yellow cosmos.

### Hagi 萩 · *Lespedeza* · July–October

**Kept**

- The name denotes the genus, with several species (ヤマハギ, ミヤギノハギ…). Flowering runs from July to October depending on the species.
  - https://kotobank.jp/word/%E3%81%AF%E3%81%8E-1828247
- The branches are arching.
  - https://kotobank.jp/word/%E5%AE%AE%E5%9F%8E%E9%87%8E%E8%90%A9-639815
- It is one of the seven flowers of autumn (Yamanoue no Okura, Man'yōshū).
  - Kotobank
  - https://kotobank.jp/word/%E7%A7%8B%E3%81%AE%E4%B8%83%E8%8D%89-24593
- It is the plant most sung in the Man'yōshū: 141 poems according to Nipponica, 142 according to other sources, against about 120 for the ume.
  - Kotobank
  - https://www.city.sakura.lg.jp/material/files/group/61/aki-syokubutu.pdf

**Corrected**

- "tiny purple-pink flowers" became "small reddish-purple flowers" (紅紫色).
- "Japan's oldest anthology of poetry" became "Japan's oldest surviving anthology of waka poetry". The Kaifūsō (751), poetry in Chinese, is older.
  - https://kotobank.jp/word/%E4%B8%87%E8%91%89%E9%9B%86-138169
  - https://en.wikipedia.org/wiki/Kaif%C5%ABs%C5%8D

## Winter

### Fukujusō 福寿草 · *Adonis ramosa* · January–March

**Kept**

- *A. ramosa* Franch. is the accepted name of the Japanese fukujusō; *A. amurensis* was a name misapplied to it. The NDL calls it "pheasant's eye (Amur adonis)", the catalogue's "pheasant's eye" included.
  - https://hosho.ees.hokudai.ac.jp/tsuyu/top/plt/buttercup/adonis/ram.html
  - https://www.ndl.go.jp/en/nature/21
- The name means "fortune and long life". Since the early Edo period it has been a New Year flower (other name: 元日草).
  - https://www.kensetsu.metro.tokyo.lg.jp/documents/d/kensetsu/flower20250127
  - https://kotobank.jp/word/福寿草-125367
  - NDL
- It opens only in the sun and follows it. The glossy petals warm the centre of the flower and attract the first insects.
  - https://www.yamakei-online.com/yama-ya/detail.php?id=79
  - Kudo 1995, Oikos 72:14–20: https://data.zhenzhi.com/details/1/991109023
- Flowering in January–March.
  - Inokashira Park
  - https://www.pref.kyoto.jp/plant/migoro/20220218.html

**Corrected**

- "a welcome refuge for the first insects" became "drawing the first insects of the year". The "refuge" is not documented.
- "it is a classic decoration" became "since the Edo period it has been a classic flower for the New Year".

### Ryū no tama 竜の玉 · *Ophiopogon japonicus* · November–February

**Kept**

- ジャノヒゲ is also called リュウノヒゲ ("dragon's beard"). It is a common ground cover in gardens.
  - https://ja.wikipedia.org/wiki/ジャノヒゲ
  - https://kotobank.jp/word/%E3%81%98%E3%82%84%E3%81%AE%E3%81%B2%E3%81%92-3155499
- The "berries" are actually naked seeds: the pericarp does not develop.
  - Kotobank (Nipponica)
  - ja.wikipedia
- Thrown on the ground they bounce, so much so that in some areas they were called はずみ玉. Children play with them. These are popular and horticultural sources, which agree with each other.
  - https://www.uekipedia.jp/%E5%B1%B1%E9%87%8E%E8%8D%89/%E3%82%B8%E3%83%A3%E3%83%8E%E3%83%92%E3%82%B2/?mobile=1
  - https://hanamokusanpo.jp/other_book/78966
  - https://www.tajima.or.jp/nature/plant/185100/
  - Kotobank (Heibonsha: 「丸い種子は子どもが遊びに使う」)

**Corrected**

- "cobalt-blue" became "deep blue" (濃青紫色, るり色).
- "a winter game for children" became "children have long played with them". That it is a winter game is not documented.
- 19 December 2026: the period "Winter" became "November – February". The seeds are ripe in November and 竜の玉 is a winter kigo; that they stay blue through February rests on gardeners' sites, not on a reference work.
  - Kotobank (Shōgakukan Zukan NEO: 「果実の時期 / 11月」)
  - https://ja.wikipedia.org/wiki/ジャノヒゲ (「青紫の果実は「龍の玉」と呼ばれ冬の季語」)

### Kantsubaki 寒椿 · *Camellia hiemalis* · December–February

**Kept**

- It is a low shrub, often with a spreading habit, that flowers in the coldest months.
  - https://www.ffpri.go.jp/kys/business/jumokuen/jumoku/zukan/kantubaki.html
  - https://www.midorimachi.jp/flower/detail.php?id=76
  - https://gkzplant.sakura.ne.jp/mokuhon/syousai/kagyou/ka/kanntubaki.html
- It sheds its petals one by one, like the sasanqua. The spring camellia (*C. japonica*) instead drops the whole flower.
  - GKZ
  - https://www.ffpri.go.jp/skk/kenkyushokai/sikokudoshokubutu/sazanka.html

**Corrected**

- The scientific name "*Camellia sasanqua* × *japonica*" is not a valid name. The WCVP accepts *Camellia hiemalis* Nakai; the FFPRI treats it as a sasanqua cultivar, and so does the YList, whose standard name for カンツバキ is *Camellia sasanqua* 'Shishigashira' (FOJ 23664). The WFO accepts *C. hiemalis* too (19 December 2026).
- "bright crimson" became "deep pink to red" (濃桃色ないし紅色).

**Removed**

- The hybrid origin sasanqua × japonica, implied by the old name: it is only a hypothesis.
  - https://www.sekisuihouse.co.jp/planting/kantsubaki_book.pdf
  - https://gardenstory.jp/plants/33372

### Suisen 水仙 · *Narcissus tazetta* subsp. *chinensis* · late December–February

**Kept**

- The flowers are white, fragrant and with a yellow cup.
  - https://kotobank.jp/word/スイセン-753248
- The English name is "Chinese sacred narcissus".
  - https://www.mq.edu.au/__data/assets/pdf_file/0017/1271114/Plant-of-the-week-Chinese-Sacred-Lily-Narcissus-tazetta-subsp.-chinensis.pdf
- It was brought from China in ancient times and today grows wild on warm coasts.
  - https://www.mhlw.go.jp/stf/seisakunitsuite/bunya/0000075843.html
  - Kotobank
- The colonies on the Echizen coast (Fukui) and on Awaji (Nada Kuroiwa) cover steep slopes.
  - https://fuku-iro.jp/blog/detail_29.html
  - https://www.city.minamiawaji.hyogo.jp/site/suisenkyou/

**Corrected**

- Scientific name: var. *chinensis* is a synonym; the accepted name is subsp. *chinensis* (M.Roem.) Masam. & Yanagita.
- Flowering: "Late December – March" became "Late December – February" (MHLW: December–February; Awaji: until 1 March).
- "whole cliffs" became "whole steep slopes".

**Removed**

- "windswept": no source.

### Ume 梅 · *Prunus mume* · January–March

**Kept**

- *Prunus mume* is the accepted name; *Armeniaca mume* is a synonym. It is native to China and reached Japan by the Nara period.
  - https://www.ndl.go.jp/en/gallery/exhibitions/202501
- It flowers in the cold weeks before spring, in February–March; early varieties from January.
  - https://www.digital-museum.hiroshima-u.ac.jp/~main/index.php/Armeniaca_mume
- In the Man'yōshū it appears in about 120 poems, the cherry in about a third as many.
  - NDL
  - https://www.dwc.doshisha.ac.jp/research/faculty_column/14228
  - https://faculty.seitoku.ac.jp/arts-sciences/2024/04/09/%E3%80%90%E3%82%B3%E3%83%A9%E3%83%A0%E3%80%91%E3%80%8E%E4%B8%87%E8%91%89%E9%9B%86%E3%80%8F%E3%81%AE%E6%A1%9C/
- Kitano Tenmangū in Kyoto celebrates the 梅花祭 every 25 February.
  - https://kitanotenmangu.or.jp/event/
  - https://ja.kyoto.travel/event/single.php?event_id=2595

**Corrected**

- "The first blossom of the year" became "One of the first trees to blossom". Fukujusō, suisen and kantsubaki flower earlier or at the same time.
- "Before the cherry, it was the flower poets loved most" became "In the Man'yōshū poems of the Nara period it appears about three times as often as the cherry". The flower most sung in the Man'yōshū is the hagi.

### Habotan 葉牡丹 · *Brassica oleracea* (Acephala Group) · December–February

**Kept**

- The name means "peony of leaves".
  - https://www.yamakei-online.com/yama-ya/detail.php?id=1319
- It reached Japan in the Edo period and was bred there.
  - https://kotobank.jp/word/%E3%81%AF%E3%81%BC%E3%81%9F%E3%82%93-3163586
  - https://kotobank.jp/word/%E8%91%89%E7%89%A1%E4%B8%B9-604321
- With the cold the centre of the rosette turns white or pink-purple.
  - Kotobank (Nipponica)
  - https://www.pref.mie.lg.jp/fukyuc/hp/31272029995.htm
- It decorates gardens and flower arrangements at New Year.
  - Kotobank (Heibonsha, Britannica)
  - Mie Prefecture

**Corrected**

- Scientific name: var. *acephala* is a synonym of *B. oleracea* in the WCVP. It now reads "*Brassica oleracea* (Acephala Group)".
- "a cabbage bred in Edo-period Japan" became "reached Japan in the Edo period and was bred there".
- "rosette of leaves, which turn…" became "whose centre turns…": only the centre changes colour.
- "decorates gates and doorsteps" became "brightens gardens and flower arrangements". Gates and doorsteps appear only on commercial sites.
