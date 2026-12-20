# Check of the blossom catalogue: names, months, descriptions and pictures

On 19 December 2026 the 24 blossoms of the Japanese garden were checked again, field by field, now that the website is written from the catalogue (`crates/hirahira_garden/src/japan.rs`) and from the site's notes (`crates/hirahira_site/src/notes.rs`). The first check, of 11 December, is in `docs/flower-sources.md`, with a source for every claim of the descriptions; this one adds the current accepted names, the flowering periods against the game's seasons and a look at every picture.

The writing of the site from the catalogue had brought back five scientific names that the first check had corrected on the hand-written page. They are corrected again, in the catalogue, so the game's data and the site agree.

## How the fields were checked

- **Scientific names.** Against the two global checklists, in their June 2026 editions:
  - the **WCVP**, on which POWO is built, through GBIF (dataset `f382f0ce-323a-4091-bb9f-add557f3a9a2`, published 4 June 2026), for example `https://api.gbif.org/v1/species/search?datasetKey=f382f0ce-323a-4091-bb9f-add557f3a9a2&q=Eriocapitella%20japonica`. POWO itself answers scripts with a 403 error;
  - the **WFO Plant List 2026-06**, through ChecklistBank (dataset 2004), for example `https://api.checklistbank.org/dataset/2004/match/nameusage?q=Eriocapitella%20japonica`. The WFO site sits behind a challenge page that scripts cannot pass.

  The match between the Japanese name and the plant was checked in **YList** (米倉・梶田, BG Plants 和名−学名インデックス), on the detail page of each name (`http://ylist.info/ylist_detail_display.php?pass=<FOJ number>`).
- **English names.** Correct and attested is enough; the style is not judged. A name of the genus, "forsythia" for *Forsythia suspensa*, counts as correct.
- **Japanese names.** Hepburn with macrons, against the kana of the YList and Japanese Wikipedia entries. The game draws no Japanese text: the kanji appear only on the site.
- **Flowering.** In the open, around Tokyo and Kyoto. Where the JMA observes the plant, its 1991–2020 normal is given (生物季節観測, `https://www.data.jma.go.jp/sakura/data/`). The game's seasons are the meteorological ones: spring March–May, summer June–August, autumn September–November, winter December–February. A new test checks that every period shares at least one month with its season.
- **Descriptions.** Every claim already has its sources in `docs/flower-sources.md`; this check reread them against the new names and the pictures.
- **Pictures.** The 24 rigs drawn by `cargo run --release -p hirahira_render --example gallery -- <file.png> <season>` and as the site's SVGs in `web/site/img/flowers`, compared with the plant: number and shape of the petals, arrangement, colour and centre.

## The table

"ok" means checked and right; "corrected" means changed in this check. The sources of the corrections are listed below the table.

| Japanese | Kanji | English | Scientific name | Months | Names | Months | Description | Picture |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| rengyō | 連翹 | forsythia | *Forsythia suspensa* | March – April | ok: WCVP, WFO, YList | ok | ok | ok: four lobes, yellow |
| nemofira | ネモフィラ | nemophila | *Nemophila menziesii* | April – May | ok: WCVP, WFO; YList's standard name is ルリカラクサ | ok | ok | ok: five petals, white eye with dark dots |
| botan | 牡丹 | tree peony | *Paeonia* × *suffruticosa* | April – May | **corrected** (×): WCVP | ok | ok | ok: crimson double |
| asebi | 馬酔木 | Japanese andromeda | *Pieris japonica* | March – May | ok | ok: ja.wikipedia 3–5月 | ok | ok: white urns on a hanging cluster |
| sakura | 桜 | Somei-yoshino cherry | *Prunus* × *yedoensis* ‘Somei-yoshino’ | late March – April | **corrected** (cultivar added): WCVP, WFO, YList | ok: JMA 24 March Tokyo, 26 March Kyoto | ok | **redrawn**: paler petals, rosy centre and stamens, see the pictures |
| fuji | 藤 | wisteria | *Wisteria floribunda* | April – May | ok | ok: JMA のだふじ 19 April Tokyo, 18 April Kyoto | ok | **redrawn**: pea-shaped florets, see the pictures |
| himawari | 向日葵 | sunflower | *Helianthus annuus* | July – September | ok | ok | ok | ok |
| ajisai | 紫陽花 | hydrangea | *Hydrangea macrophylla* | June – July | ok | ok: JMA, 2026 Tokyo 1 June, Kyoto 28 May | ok | ok: florets of four sepals, blue |
| sarusuberi | 百日紅 | crape myrtle | *Lagerstroemia indica* | July – September | ok | ok | ok | ok: upright panicle of crinkled flowers |
| kuchinashi | 梔子 | gardenia | *Gardenia jasminoides* | June – July | ok | ok | ok | ok: the double form, as the alt text says |
| hasu | 蓮 | lotus | *Nelumbo nucifera* | July – August | ok | ok | ok | ok: pink cup from the side |
| hanashōbu | 花菖蒲 | Japanese iris | *Iris ensata* | June | ok: the WCVP does not keep var. *ensata* apart | ok | ok | ok: three falls with the yellow signal, small standards, styles |
| kiku | 菊 | chrysanthemum | *Chrysanthemum* × *morifolium* | October – November | ok: WCVP; WFO without the × | ok | ok | ok: pompon |
| rindō | 竜胆 | gentian | *Gentiana scabra* var. *buergeri* | September – November | **corrected** (variety): WCVP, WFO, YList | ok | ok | ok: upright blue bells |
| higanbana | 彼岸花 | red spider lily | *Lycoris radiata* | mid to late September | ok | ok | ok | ok: narrow tepals, long red stamens |
| shūmeigiku | 秋明菊 | Japanese anemone | *Eriocapitella japonica* | September – October | **corrected** (genus): WCVP, WFO | ok | **corrected** | ok after the description's correction, see below |
| kosumosu | コスモス | cosmos | *Cosmos bipinnatus* | September – October | ok | ok | ok | ok: eight toothed rays |
| hagi | 萩 | bush clover | *Lespedeza* (genus) | July – October | ok | ok: overlaps September–October; JMA ヤマハギ 11 August Tokyo, 26 August Kyoto | ok | **redrawn**: trifoliate leaves, see the pictures |
| fukujusō | 福寿草 | pheasant's eye | *Adonis ramosa* | January – March | ok: WCVP, WFO, YList | ok | ok | ok: glossy yellow cup |
| ryū no tama | 竜の玉 | mondo grass berries | *Ophiopogon japonicus* | November – February | ok | **corrected** (was "Winter") | ok | ok: deep blue seeds among the leaves |
| kantsubaki | 寒椿 | winter camellia | *Camellia hiemalis* | December – February | **corrected**: WCVP, WFO | ok | ok | ok: semi-double red |
| suisen | 水仙 | Chinese sacred lily | *Narcissus tazetta* subsp. *chinensis* | late December – February | **corrected** (rank): WCVP, WFO | ok | ok | **redrawn**: deep yellow cup, see the pictures |
| ume | 梅 | Japanese apricot | *Prunus mume* | January – March | ok | ok: JMA 22 January Tokyo, 22 February Kyoto | ok | ok: five round petals, many stamens |
| habotan | 葉牡丹 | ornamental kale | *Brassica oleracea* (Acephala Group) | December – February | **corrected**: WCVP | ok, the months of the coloured leaves | ok | ok: rosette of leaves, green outside, purple inside |

The autumn line of the site, under the season's name, is also **corrected**: see below.

## The corrections and their sources

### Scientific names

| Blossom | Was | Now | Sources |
| --- | --- | --- | --- |
| botan | *Paeonia suffruticosa* | *Paeonia* × *suffruticosa* | WCVP: *Paeonia* ×*suffruticosa* Andrews, accepted. The WFO writes it without the ×, the YList as *P. suffruticosa* (FOJ 5842): the WCVP, which POWO shows, has the hybrid sign. |
| sakura | *Prunus* × *yedoensis* | *Prunus* × *yedoensis* ‘Somei-yoshino’ | WCVP and WFO: *Prunus* ×*yedoensis* Matsum., accepted. YList: ソメイヨシノ is *Cerasus* × *yedoensis* ‘Somei-yoshino’ (FOJ 34981), with *Prunus* × *yedoensis* as its synonym under *Prunus*. The cultivar says which cherry the picture is. |
| rindō | *Gentiana scabra* | *Gentiana scabra* var. *buergeri* | WCVP and WFO: var. *buergeri* (Miq.) Maxim. ex Franch. & Sav., accepted. YList: standard name of リンドウ (FOJ 7003); *G. scabra* in the broad sense is FOJ 32830. The Japanese plant is the variety. |
| shūmeigiku | *Anemone hupehensis* var. *japonica* | *Eriocapitella japonica* | WCVP and WFO: *Eriocapitella japonica* (Thunb.) Nakai, accepted; *A. hupehensis* var. *japonica* (Thunb.) Bowles & Stearn is a synonym in both. The YList still uses the *Anemone* name as standard (FOJ 8559) and lists *Eriocapitella japonica* as a synonym (FOJ 39035). The old name is not clearly more recognisable outside gardening, so the accepted name stands alone. |
| kantsubaki | *Camellia sasanqua* × *japonica* | *Camellia hiemalis* | WCVP and WFO: *Camellia hiemalis* Nakai, accepted, without the hybrid sign. "*C. sasanqua* × *japonica*" is a formula, not a name, and the cross is only a hypothesis. The YList treats カンツバキ as *Camellia sasanqua* ‘Shishigashira’ (FOJ 23664) and *C. hiemalis* as a synonym (FOJ 25179). |
| suisen | *Narcissus tazetta* var. *chinensis* | *Narcissus tazetta* subsp. *chinensis* | WCVP and WFO: subsp. *chinensis* (M.Roem.) Masam. & Yanagita, accepted; var. *chinensis* M.Roem. is its synonym. The YList keeps var. *chinensis* (FOJ 26401). |
| habotan | *Brassica oleracea* var. *acephala* | *Brassica oleracea* (Acephala Group) | WCVP: var. *acephala* DC. is a synonym of *Brassica oleracea* L.; the WFO puts it under var. *viridis*. A cultivated form is named by its cultivar group. The YList has var. *acephala* f. *tricolor* (FOJ 10505). |

Names questioned and kept:

- **fukujusō, *Adonis ramosa* or *A. amurensis*.** *Adonis ramosa* Franch. is accepted by the WCVP and the WFO and is the YList's standard name for フクジュソウ (FOJ 15496); *A. amurensis* is a separate species, キタミフクジュソウ (YList), and "*A. amurensis* auct. non Regel et Radde" is the name once misapplied to the Japanese plant. In the broad sense fukujusō also covered ミチノクフクジュソウ (*A. multiflora*, YList), now a species of its own; the plant the name フクジュソウ refers to is *A. ramosa*. Kept.
- **fukujusō, "pheasant's eye".** It is the English name of the genus, and the National Diet Library writes "pheasant's eye (Amur adonis)" for the plant (`https://www.ndl.go.jp/en/nature/21`). Kept.
- **kiku, *Chrysanthemum* × *morifolium*.** Accepted by the WCVP with the ×; the WFO and the YList (FOJ 10513) write *C. morifolium*. Kept, as POWO writes it.
- **hanashōbu, *Iris ensata*.** The YList uses var. *ensata* for the garden plant (FOJ 14197), but the WCVP and the WFO do not keep varieties of *I. ensata* apart. Kept.

### Months

- **ryū no tama: "Winter" became "November – February".** The seeds are ripe in November (Shōgakukan Zukan NEO on Kotobank: 「果実の時期 / 11月」, `https://kotobank.jp/word/%E3%81%98%E3%82%84%E3%81%AE%E3%81%B2%E3%81%92-3155499`), and 竜の玉 is a winter kigo (`https://ja.wikipedia.org/wiki/ジャノヒゲ`). That they stay blue through February rests on gardeners' sites only.
- **The autumn line: "From the autumn equinox to the late blooms of November" became "From the bush clover and spider lilies of September to the late blooms of November".** The game's autumn begins on 1 September (ADR 0022), three weeks before the equinox. Bush clover is already in flower then (JMA, ヤマハギ first flowers, normal 11 August in Tokyo and 26 August in Kyoto: `https://www.data.jma.go.jp/sakura/data/pdf/008.pdf`), and the spider lilies follow in mid-September (`docs/flower-sources.md`).

The winter flowers fit the game's winter as follows; all were checked against the sources of `docs/flower-sources.md` and, where it observes them, the JMA:

- **ume**, January – March: JMA normal of the first flowers 22 January in Tokyo, 22 February in Kyoto (`https://www.data.jma.go.jp/sakura/data/pdf/001.pdf`). It overlaps January and February.
- **suisen**, late December – February: wild colonies of Echizen and Awaji flower in midwinter.
- **kantsubaki**, December – February: the FFPRI's tree garden.
- **fukujusō**, January – March: its flowers begin in the coldest weeks; the New Year pots are forced.
- **habotan** is not a flower in the game, nor on the site: it is drawn as a rosette of leaves and described as "a leafy cabbage". Its months are those of the coloured leaves; it flowers, yellow, in spring.
- **ryū no tama** is drawn as seeds among leaves and described as "strictly bare seeds".

### Descriptions

- **shūmeigiku.**
  - "it is an anemone" became "it is no chrysanthemum but a Japanese anemone, of the buttercup family": the accepted genus is now *Eriocapitella*.
  - "The original is rosy purple; the white form drawn here is a garden variety" became "The original is rosy purple and double, with many petal-like sepals; the white form with few sepals drawn here is one of the garden hybrids sold under its name". The sources:
    - ja.wikipedia: 「多数の赤紫色の花弁状の萼片」 and 「他種との交配品種が市販されるようになり、弁数が少ない品種や白色の品種が多く栽培されて名称の混乱が見られる」 (`https://ja.wikipedia.org/wiki/シュウメイギク`);
    - Nihon Kokugo Daijiten on Kotobank: 「淡紅紫色で、径約五センチメートルの八重咲きの花」 (`https://kotobank.jp/word/%E7%A7%8B%E6%98%8E%E8%8F%8A-527721`).

  The picture of five broad white sepals is therefore right for the plant the description now names, and the white of the slot stays.

Every other claim of the descriptions was reread against the sources in `docs/flower-sources.md` and still holds with the new names.

## The pictures

No rig had a clear factual error. What a closer look found was first written down as proposals; on 19 December 2026 the ones on sakura, suisen, hagi and fuji were carried out on the rigs, as botanical corrections that keep the brush strokes, the outline and the proportions. The site's pictures (`make site`) and the Amiga sheets, banks and sway frames (`make assets`) were made again from the new rigs.

- **sakura: done.** Somei-yoshino opens pale pink and turns almost white at full bloom (ja.wikipedia: 「咲き始めは淡紅色で、満開になると白色に近づく」 and 「萼筒は紅色」, `https://ja.wikipedia.org/wiki/ソメイヨシノ`); before the petals fall, their base, the stamens and the pistil redden (Weathernews, after 勝木俊雄『桜の科学』: 「開花後のソメイヨシノの花弁の色は白に近く淡紅色です。ところが、散る間際になると、花弁や雄しべ、雌しべの基部(花の中心部)が赤くなってきます」, `https://weathernews.jp/news/202504/020135/`). The rig was a clear pink, with the stamens in the petals' colour.
  - The petals now fade from a rosy base to an almost white tip (`[255, 244, 247]` instead of `[255, 206, 226]`), and their body is a little lighter and less saturated (`[230, 162, 188]` instead of `[232, 152, 186]`).
  - The filaments and the centre are a deeper rose red, the anthers pale yellow.
  - The body could not go lighter: it is the colour the readability rules compare (plan `seasonal-blossoms.md`, section 2), and a lighter pink would come too close to the yellow slot, forsythia, in greyscale and for tritanopia. The paleness is in the outer half of the petals, which is most of what is seen; the pink stays clearly apart from the asebi's white.
- **suisen: done.** The corona of the Japanese suisen is a deep yellow cup (Britannica on Kotobank: 「濃黄色の杯形の副花冠」, `https://kotobank.jp/word/スイセン-753248`); the rig had an orange dot inside a yellow-orange corona. The corona is now deep yellow (`[248, 200, 24]` in its body) and its inside a darker golden yellow instead of orange. The six white tepals were already right (「白色の花被片は6枚」) and are unchanged.
- **shūmeigiku.** If one day the white slot takes another autumn flower, the true shūmeigiku could be drawn: double, with 20 or more narrow rosy purple sepals. Today it would leave the white family.
- **hagi: done.** The leaves were drawn single and round and mostly hidden behind the flowers; the hagi has leaves of three leaflets (ja.wikipedia: 「葉は3出複葉」, `https://ja.wikipedia.org/wiki/ハギ`), broadly elliptic (botanic.jp on ヤマハギ: 「小葉は広楕円形から広卵形」, `https://botanic.jp/plants-ya/yahagi.htm`). The five round leaves became three trifoliate leaves, each with a larger terminal leaflet between two lateral ones, on stalks that reach into the space under the arch, so that they show at the size of a cell too. The Amiga's simplified hagi (`small` in the `amiga` example of `hirahira_render`) has a trifoliate leaf instead of its two round ones.
- **fuji: done.** The florets were drawn as small fans; the real ones are the pea flowers of the legume family: a nearly round standard, heart-shaped at its base and with a slightly projecting tip, above the wings and the keel, which are about as long as each other (ja.wikipedia: 「旗弁（上側の立っている花弁）はほぼ円形をしており、径10 - 13 mm、先端がわずかに突き出しており、基部は心形となっていて」 and 「翼弁(側面にある花弁)は竜骨弁(下面のボート状で中に雄蕊や雌蘂を納める花弁)とほぼ長さが同じ」, `https://ja.wikipedia.org/wiki/フジ_(植物)`). The raceme hangs and opens from its base towards the tip (「開花はその花序のつけ根側から先端に向かって咲いていく」).
  - A new petal shape, `Shape::Pea`, draws the floret from the front: the keel between the wings at the base, the waist of the standard's heart-shaped base, the round standard with its slight point at the tip.
  - The florets stand upright on the hanging raceme, standard above and keel below, so the petal's gradient puts the darker violet on the keel and wings and the lighter one on the standard; the side florets lean their keels outwards. The raceme keeps its seven knots of three florets, its taper and its colours; the small floret at its tip is now a closed bud.
  - The Amiga's simplified wisteria has the same florets, in its five larger knots.
  - In its own commit, so that it can be dropped if the florets do not read well at the small sizes.
- **The title screen** (ADR 0028) puts a lotus bud on a lily pad: in nature the lotus raises its own round leaves above the water, and the floating pads are those of the water lily. It is not part of the catalogue.

## Not verified

- POWO and the WFO through their own pages: both refuse scripts. The names were checked on the same checklists through GBIF and ChecklistBank, June 2026 editions.
- The end of the ryū no tama period, February: only gardeners' sites say the seeds stay blue through the winter.
- The English names of the catalogue were not compared with an authority on common names: they were checked to be attested and to name the right plant.
- The pictures were compared with the botanical descriptions of the sources, not with photographs side by side.
- The title-screen remark is general botany, written without a source: it changes nothing.
