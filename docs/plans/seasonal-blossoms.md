# Plan: seasonal blossoms, difficulty and arenas

The user's goal: "the falling blossoms must be seasonal. Each season has its set of 2, 3, 4, 5, 6, 7 blossoms, depending on the difficulty level. Then we will also make arenas in different places of the world, where blossoms and seasons depend on the place in the world." The maximum later came down to 6.

This plan replaces "flowers of the world", which kept a fixed garden for the whole game. It builds on the vector blossoms of ADR 0010 and of the plan `vector-animations.md`: a blossom is a set of rig data, not a painted sheet.

**In short.**

- The core sees only 6 abstract **slots**. Which blossom fills a slot is decided by the catalogue, based on the arena and the season shown.
- Every slot has a **fixed colour** in all seasons and in all arenas. The colour tells the player which blossoms join together; the shape tells the season.
- At the **season change** every blossom in the field becomes the blossom of the same slot in the new season, with a wave of wind.
- The **difficulty** has two separate settings: how many blossoms are in play (from 2 to 6) and the falling speed (5 levels).
- The **arenas** are places in the world with their seasons, from 2 to 6, and their blossoms. The first is today's Japanese garden.

## 1. Decisions taken

All from 11 December 2026.

| Topic | Decision |
| --- | --- |
| Blossoms per season | from 2 to 6, chosen by the player; the maximum is 6, not 7 |
| Slot colours | pink, crimson, violet, yellow, blue, white. Blue replaces the mint of the jade: real mint flowers are few and get confused with the green of the backgrounds. Lavender shifts towards violet to stay distinct from blue. Orange is removed |
| Seasonal pieces | pieces that are not flowers, such as leaves and berries, are also allowed, for winter and the dry season |
| Flowers tied to mourning | higanbana and chrysanthemum stay in the Japanese catalogue, drawn as botany and without funeral context |
| Difficulty | two independent settings in the menu: number of blossoms and speed |
| Order of entry | yellow, blue, crimson, white, pink, violet (section 2) |

## 2. The concept

### Slots, colours and order of entry

The core already chooses the blossoms of each pair among the first N varieties of the list (`Varieties::active`). With N blossoms the game is played with the first N slots. Every prefix of the list, from 2 to 6, must therefore be legible on its own.

The order of entry:

| Slot | Colour | Why in this position |
| --- | --- | --- |
| 1 | yellow | light and warm |
| 2 | blue | opposite to yellow in hue and lightness; yellow and blue stay distinct even for people who cannot tell red from green |
| 3 | crimson | dark and warm, far from both |
| 4 | white | the lightest, neutral |
| 5 | pink | between white and crimson: it stands out by hue and lightness, it enters when the player is already experienced |
| 6 | violet | the closest to the others, to blue and pink: it enters last, only at the hardest level |

Today the game starts with sakura, camellia, wisteria and forsythia and adds the jade. With this order the 4-blossom game becomes yellow, blue, crimson and white.

### The season change

If the landed blossoms stayed those of the old season, two sets would live together in the field, up to 12 varieties. To avoid this:

- **In the core** nothing changes: a slot stays the same slot.
- **On screen** a wave of wind crosses the field from left to right in about 40 ticks. Every blossom closes into a bud (opening and scale go down), changes shape, and reopens as a blossom of the new season, with a delay per column.
- **The slot colour does not change**, so the groups that are already nearly complete stay recognisable throughout the wave.
- **The previews and the falling pair** change with the same wave.

The transformation uses the petal opening and the scale of the plan `vector-animations.md`. The scene only needs to know, for every blossom and for the previews, whether to draw the new season or the previous one (ADR 0018).

### The difficulty

| Setting | Values | In the rules |
| --- | --- | --- |
| Blossoms in play | from 2 to 6 | `Varieties { initial: N, max: N, add_one_every_seasons: 0 }`. The number stays fixed for the whole game |
| Speed | 5 levels, from "breeze" to "storm" | a preset of `Speed`: initial speed, maximum speed, step and pace of the acceleration. Level 3 is today's speed (48 ticks per row at the start, 12 at most) |

The two settings are independent: 25 combinations, all valid for `Rules::validate`. For now the score does not depend on the difficulty; if one day scores are compared between players a multiplier will be needed.

### The legibility rules of every set

They apply to every season of every arena. The catalogue checks them in its tests (section 5).

1. **6 different silhouettes per season**, taken from a fixed taxonomy:

   | Silhouette | Examples |
   | --- | --- |
   | round star: 5 broad petals, flat | cherry, Japanese apricot |
   | full rosette: layered petals | camellia, peony |
   | cluster or spike | wisteria, lavender |
   | pointed star: narrow petals | forsythia |
   | hanging bell | lily of the valley |
   | trumpet: corona in the centre of a star | narcissus |
   | cup: from 4 to 6 gathered petals | lotus, tulip |
   | rayed disc: large heart and rays | sunflower, cosmos |
   | pompon: sphere of florets | hydrangea, pompon chrysanthemum |
   | unique shape: at most one per season | higanbana, iris, cyclamen |
   | seasonal piece: leaf or berries | maple, nanten |

2. **Colours distinct even without colour.** The slot colour is a family, not a single value: every blossom has its own shade, but stays in the family. In greyscale and in the simulations of protanopia, deuteranopia and tritanopia ([Machado, Oliveira and Fernandes, 2009](https://www.inf.ufrgs.br/~oliveira/pubs_files/CVD_Simulation/CVD_Simulation.html)) every pair of slots stays above a minimum distance.
3. **Every prefix is legible:** the first 2, 3, 4, 5 and 6 slots of every season follow rules 1 and 2 on their own.
4. **A single style:** vector shapes with the shader's brush strokes (ADR 0010). The botany changes, not the art direction.
5. **Originality:** real flowers drawn in the HiraHira style, without references to characters or shapes from other games of the genre.

## 3. The Japanese garden catalogue

The first arena is today's Japanese garden, with its 4 seasons. The reference climate is that of Kyoto and Tokyo.

Research of 11 December 2026. Every season lists the slots in order of entry. The "kigo" are the season words of Japanese poetry: they say which season tradition associates a flower with.

#### Spring

| Slot | Flower | Species | Flowering | Silhouette | Notes |
| --- | --- | --- | --- | --- | --- |
| yellow | [rengyō](https://ja.wikipedia.org/wiki/レンギョウ), forsythia | *Forsythia suspensa* | March–April | pointed star, 4 deep lobes | today's blossom |
| blue | [nemophila](https://ja.wikipedia.org/wiki/ネモフィラ) | *Nemophila menziesii* | April | cup | native to California, but by now an image of the Japanese spring |
| crimson | [botan](https://ja.wikipedia.org/wiki/ボタン_(植物)), tree peony | *Paeonia* × *suffruticosa* | April–May | full rosette | the double form is drawn; as a kigo it belongs to summer |
| white | [asebi](https://ja.wikipedia.org/wiki/アセビ) | *Pieris japonica* | March–May | hanging bell | native, spring kigo, tied to Nara. A few large bells, so as not to confuse it with the wisteria's cluster |
| pink | [sakura](https://ja.wikipedia.org/wiki/ソメイヨシノ) Somei-yoshino | *Prunus × yedoensis* | late March–April | round star | today's blossom |
| violet | [fuji](https://ja.wikipedia.org/wiki/フジ_(植物)), wisteria | *Wisteria floribunda* | April–May | cluster | today's blossom, with the colour shifted towards violet |

#### Summer

| Slot | Flower | Species | Flowering | Silhouette | Notes |
| --- | --- | --- | --- | --- | --- |
| yellow | [himawari](https://ja.wikipedia.org/wiki/ヒマワリ), sunflower | *Helianthus annuus* | summer–early autumn | rayed disc | native to North America |
| blue | [ajisai](https://ja.wikipedia.org/wiki/アジサイ), hydrangea | *Hydrangea macrophylla* | June–July | pompon | it is blue in acid soils and pink in the others: it is drawn blue |
| crimson | [sarusuberi](https://ja.wikipedia.org/wiki/サルスベリ), crape myrtle | *Lagerstroemia indica* | July–October | cluster, as a panicle | — |
| white | [kuchinashi](https://ja.wikipedia.org/wiki/クチナシ), gardenia | *Gardenia jasminoides* | June–July | full rosette | in nature it has 6 lobes: the double form (yae) is drawn |
| pink | [hasu](https://ja.wikipedia.org/wiki/ハス), lotus | *Nelumbo nucifera* | July–August | cup | — |
| violet | [hanashōbu](https://ja.wikipedia.org/wiki/ハナショウブ), Japanese iris | *Iris ensata* | June | unique shape | — |

#### Autumn

| Slot | Flower | Species | Flowering | Silhouette | Notes |
| --- | --- | --- | --- | --- | --- |
| yellow | [kiku](https://ja.wikipedia.org/wiki/キク), chrysanthemum | *Chrysanthemum × morifolium* | autumn | pompon | botany, without funeral context |
| blue | [rindō](https://ja.wikipedia.org/wiki/リンドウ), gentian | *Gentiana scabra* var. *buergeri* | September–November | upward-facing bell | — |
| crimson | [higanbana](https://ja.wikipedia.org/wiki/ヒガンバナ), red spider lily | *Lycoris radiata* | mid-September | unique shape | botany, without funeral context |
| white | [shūmeigiku](https://ja.wikipedia.org/wiki/シュウメイギク), Japanese anemone | *Eriocapitella japonica* | autumn | round star | the basic form is red-violet and double; the white one with few sepals is a garden hybrid sold under its name |
| pink | [kosumosu](https://ja.wikipedia.org/wiki/コスモス), cosmos | *Cosmos bipinnatus* | autumn | rayed disc | native to the Americas |
| violet | [hagi](https://ja.wikipedia.org/wiki/ハギ), bush clover | *Lespedeza* | July–October | cluster | — |

#### Winter

Few flowers really open between December and February: two slots are seasonal pieces and some flowers belong to late winter.

| Slot | Flower | Species | Flowering | Silhouette | Notes |
| --- | --- | --- | --- | --- | --- |
| yellow | [fukujusō](https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html) | *Adonis ramosa* | January–March | cup | New Year flower |
| blue | [ryū no tama](https://ja.wikipedia.org/wiki/ジャノヒゲ): the berries of the ryū no hige | *Ophiopogon japonicus* | November–February | seasonal piece: cluster of berries | winter kigo, a common ground cover in gardens; ripe in November |
| crimson | [kantsubaki](https://ja.wikipedia.org/wiki/サザンカ), winter camellia, for example 'Shishigashira' | *Camellia hiemalis* | December–February ([calendar](https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html)) | full rosette | winter kigo; *Camellia japonica* flowers from February to April and is a spring kigo |
| white | [suisen](https://www.nishi.or.jp/kotsu/kankyo/hanatomidori/shokubutsuen/hanadayori/2018hanadayori/hanagoyomi-winter.html), narcissus | *Narcissus tazetta* subsp. *chinensis* | late December–February | trumpet | — |
| pink | [ume](https://ja.wikipedia.org/wiki/ウメ), Japanese apricot | *Prunus mume* | January–March; in Tokyo the first flowers between late January and early February | round star | — |
| violet | [habotan](https://ja.wikipedia.org/wiki/ハボタン), ornamental cabbage | *Brassica oleracea* (Acephala Group) | the leaves colour with the cold | seasonal piece: rosette of leaves, unique shape | winter kigo, bred in Japan in the Edo period, used for the New Year |

#### Discarded after checking

| Flower | Reason |
| --- | --- |
| suzuran, Japanese lily of the valley | it flowers in May–June and is not typical of the gardens of Kyoto and Tokyo ([Convallaria majalis](https://en.wikipedia.org/wiki/Convallaria_majalis)) |
| cyclamen | Mediterranean, arrived in Japan in the Meiji era; as a kigo it belongs to spring ([シクラメン](https://ja.wikipedia.org/wiki/シクラメン)) |
| yukiwarisō | it flowers in late March–April and is almost always white on the Pacific side ([ミスミソウ](https://ja.wikipedia.org/wiki/ミスミソウ)) |
| tsubaki, *Camellia japonica* | it flowers from February to April and is a spring kigo ([ヤブツバキ](https://ja.wikipedia.org/wiki/ヤブツバキ)): winter uses the kantsubaki |

In every season the 6 silhouettes are different, and they stay so in every prefix.

The names and the flowering periods of these tables were checked again on 19 December 2026 (`blossom-catalogue-check.md`).

The sources hold for the flowering season and the colour. The drawings stay stylised, but season, colour and petal shape must be right.

Drawing notes, from the previous plan:

- in Japan a camellia (the kantsubaki too) that falls whole recalls a severed head ([Camellia japonica](https://en.wikipedia.org/wiki/Camellia_japonica)): in the wind it scatters into petals, it does not fall whole;
- the cherry blossom was used by militarist propaganda in the Second World War ([Cherry blossom](https://en.wikipedia.org/wiki/Cherry_blossom)): no war imagery;
- higanbana and chrysanthemum stay botany: no graves, incense or funeral context.

## 4. The arenas

An arena is a place in the world. It brings with it:

- its seasons, from 2 to 6: 4 in temperate climates, dry and rainy in the tropics, the 6 *ṛtu* of the Indian tradition; in the southern hemisphere they are shifted by six months;
- for every season: 6 flowers or seasonal pieces, one per colour, with the rules of section 2;
- for every season: the background, the tint of the light, the particles (petals, leaves, snow, monsoon rain) and the key of the music. The audio already changes key with the season (ADR 0008);
- the starting season: the real one of the place on the day the game is played. On 11 December Kyoto is in winter and Cape Town in summer.

The arena is chosen from a dot atlas: stylised continents, no flags or borders.

### Starting material

The previous plan had already researched, with sources, one emblematic flower per season in 7 regions. They are not enough for 6 slots per season, but they are the starting point of every arena:

| Arena | Flowers already researched |
| --- | --- |
| Mediterranean | almond, poppy, lavender, cyclamen, broom |
| Northern and Central Europe | snowdrop, narcissus, cornflower, heather, tulip |
| Southern Africa | king protea, Cape daisy, agapanthus, kniphofia, strelitzia |
| South and South-East Asia | sampaguita, cassia fistula, lotus, blue water lily, hibiscus |
| Australia and Polynesia | golden wattle, waratah, royal bluebell, epacris, tiare |
| North America | Texas bluebonnet, white trillium, sunflower, dahlia, poinsettia |
| South America | yellow ipê, cattleya, Victoria amazonica, copihue, passion flower |

Every arena is completed in its own PR, with research and sources, and goes through a review by someone from the region before release.

For the Mediterranean there is already the brief of the four paintings, with sources: `assets/art/mediterranean-brief.md`. It is a terraced olive grove by the sea. The research corrected an initial idea: the most widespread wild cyclamen, *Cyclamen hederifolium*, flowers from late summer into autumn, not in winter.

### Flowers to handle with care in the other arenas

The decision on mourning concerns the Japanese garden. For the other arenas the cautions already researched remain:

| Flower | Caution |
| --- | --- |
| Flame lily *Gloriosa superba* | poisonous, protected in Zimbabwe, symbol of the Tamil Tigers ([Gloriosa superba](https://en.wikipedia.org/wiki/Gloriosa_superba)): excluded |
| Patujú *Heliconia rostrata* | its flag is a political symbol in Bolivia ([patujú flag](https://en.wikipedia.org/wiki/Flag_of_the_patujú_flower)): excluded, for Bolivia the cantuta |
| Egyptian blue lotus *Nymphaea caerulea* | psychoactive, illegal in some countries ([Nymphaea caerulea](https://en.wikipedia.org/wiki/Nymphaea_caerulea)): excluded |
| Calla *Zantedeschia aethiopica* | Irish republican badge ([Easter Lily](https://en.wikipedia.org/wiki/Easter_Lily_(badge))): excluded |
| Poppy | symbol of the fallen in the Commonwealth: drawn as a field flower, never as the pin |
| Cornflower | pan-German symbol in Austria: associated only with Estonia |
| Red tulip | symbol of the martyrs in Iran: never associated with Iran |
| Lotus | symbol of a party in India: no "national flower of India" label |
| Sunflower | symbol of the Ukrainian resistance since 2022: presented as a flower native to North America |
| Red rose | socialist and labour symbol ([Fist and rose](https://en.wikipedia.org/wiki/Fist_and_rose)) |
| Frangipani, cempasúchil | flowers of cemeteries and of the dead in South-East Asia and in Mexico |

## 5. Architecture

### Principle: the rule does not know the skin

| Layer | What it knows | What it does not know |
| --- | --- | --- |
| `hirahira_core` | 6 abstract slots, how many are in play, how many seasons have passed | which blossoms, which arena, which season is shown |
| `hirahira_garden` (new) | the catalogue: arenas, seasons, flowers, colours, silhouettes, rig data, sources | how a blossom is drawn |
| `hirahira_game` | the arena of the session, the season shown, which blossom to draw for every slot, the season change, the settings | the GPU, the files |
| `hirahira_render`, `hirahira_audio` | how a rig is drawn and how a season sounds | the rules |
| `hirahira` (composition root) | where the settings are saved on every platform, the menu | — |

Arena and season shown never enter the core: games stay "rules + seed + buttons", and determinism is intact.

### Changes per crate

**`hirahira_core`**

- `Blossom` becomes `Variety`, with 6 ordinal values; `Cell::Blossom(Variety)` stays. `Rules::validate` accepts up to 6 varieties.
- The language of the field tests moves from `s c w f j` to neutral letters.
- With today's rules the reference game stays identical.
- With the arenas `Season` has left the core (step 6, ADR 0022): the core counts the seasons that have passed, and the presentation shows `arena.seasons[(initial + passed) % count]`.

**`hirahira_garden` (new crate)**

- `no_std`, without allocations, `const` data; it depends only on `hirahira_core`.
- `Arena`, `SeasonSet` (6 blossoms in slot order, background, tint, particles), `Flower` (name, species, silhouette, colours, rig data, source), `Silhouette`.
- The rig data (petal shapes, number, layers, centre) lives here; the tessellator and the shader stay in the renderer. Step 3 of the plan `vector-animations.md` therefore puts today's 5 blossoms into the catalogue format.
- The tests check the legibility rules: different silhouettes, colour distance in the colour-blindness simulations too, legible prefixes, slot colours in the right family.

**`hirahira_game`**

- `Session::new(rules, seed, arena, start_season)`.
- The presenter translates every slot into the blossom of the season shown and animates the season change.
- The settings (`Settings`: blossoms, speed, arena) produce the `Rules` of the game.
- New port `SettingsStore`, with `load` and `save`, to remember the choices.

**`hirahira` (composition root)**

- The menu screen before the game.
- The `SettingsStore` adapters: a file in the application folder on macOS, `localStorage` in the browser. The browser requires `web-sys` as a direct dependency: it is already among the dependencies of wgpu and winit, but it must be added to ADR 0006.

### New ADRs

| ADR | Decision |
| --- | --- |
| 0011 Abstract slots in the core | the core knows 6 nameless varieties; blossoms, colours and arenas stay outside, and never enter the rules or the inputs |
| 0012 Catalogue in code | `hirahira_garden` is the single source of truth for blossoms, seasons and arenas, with the legibility rules as tests |
| 0013 Settings and saving | difficulty in two settings; `SettingsStore` port with one adapter per platform |

## 6. The menu

At first the game drew no text, so the menu spoke only through pictures. Now every row has its name and value written in English, with the letters of EB Garamond (ADR 0021), and the pictures stay below, as an illustration. It is used with the keyboard, with the mouse or by touch.

| Row | What it shows | How it is chosen |
| --- | --- | --- |
| Blossoms | the line of the season's 6 blossoms; those in play are open and lit, the others closed into buds | left and right arrows, from 2 to 6 |
| Speed | a petal falling down a column, more or less quickly, and from 1 to 5 leaves | left and right arrows |
| Arena (Garden) | the dot atlas, only with more than one arena | left and right arrows, or a dot of the atlas |
| Ambient sounds | a little bird on the branch, which falls asleep when they are off (ADR 0014) | left and right arrows, or Enter |
| Sound | only the value, On or Off: like M | left and right arrows, or Enter |
| Play | a pair of blossoms coming down | Enter |

The choices are saved immediately and come back in the next game.

**How it is made (step 5).**

- The menu is a second scroll hung in front of the paused game, in the style of ADR 0016: silk, rod, roller and cord of the field, and washi paper in place of the field. It unrolls from the top when it opens and rolls up when it closes.
- At the top the title, HiraHira, faint. The rows, from the top: Blossoms, Pace, Ambience, Sound, Play. With more than one arena there is also Garden, between Pace and Ambience (step 6).
- The chosen row has solid words, while those of the other rows are faded, the ‹ › signs around the value, a glaze faintly tinted in the colour of the cord and, on the left, the divider's small blossom of the season, which slides from one row to the next. The blossoms of the chosen row shiver and catch a thread of light; the leaves sway.
- The blossoms in play open and those out of play slowly close into buds, with the blossom rig.
- The petal falls down its column as a pair of that level would fall for two and a half rows: at the usual speed in 2 seconds.
- The little bird is a mejiro. It falls asleep in a couple of seconds: it becomes a greyer ball of feathers, with its head turned under the wing, no song, and a crescent moon rises behind it.
- The paper is tight around the pictures; while the menu is open the tablet almost entirely fades away. On a phone in portrait the scroll grows to almost the full width.
- The pair of "play" enters from the top of its column and lands; each time it is two different blossoms among those in play.
- The menu appears at startup, on the "play" row: a single Enter is enough to play. Esc opens it during the game, always on the "play" row, and closes it again.
- By touch you tap the choice directly, a ‹ › sign or a value, and a long press opens the menu during the game. With the mouse, hovering chooses the row and a click does what a tap does (ADR 0020).
- The state lives in `hirahira_game::Menu`, pure and tested, with touch; the drawing in the renderer's `menu` module.

## 7. Roadmap

Every step is a PR that passes the quality gate of ADR 0005. The steps interweave with those of the plan `vector-animations.md` (marked as "AV").

| # | PR | Depends on | Content | Acceptance criteria |
| --- | --- | --- | --- | --- |
| 1 | Abstract slots | — | `Blossom` → `Variety` with 6 values, test DSL, ADR 0011 | identical reference game; identical snapshot |
| 2 | Catalogue | AV 3 | `hirahira_garden` with the Japanese garden, 4 seasons × 6 blossoms, legibility rules as tests; ADR 0012 | rule tests on the catalogue; snapshot of the 4 seasons approved by the user |
| 3 | Season change | 2, AV 4 | the presenter draws the season's blossoms and animates the transformation | presenter tests; snapshot of the change approved |
| 4 | Settings | 1 | `Settings` → `Rules`, 5 speed presets, `SettingsStore` port and adapters; ADR 0013 | 25 valid combinations; settings that survive a restart on macOS and in the browser |
| 5 | Menu | 4, AV 3 | the choice screen without text | menu tests in the application layer; manual test on macOS and in the browser |
| 6 | Arenas | 3 | `Season` out of the core, arena in the catalogue, real starting season, atlas | starting-season tests per hemisphere; identical reference game |
| then | One arena per PR | 6 | 6 blossoms per season, backgrounds, tints, particles, music, sources | legibility rules passed; cultural review; snapshot approved |

**Status.** Step 1 is in #13, step 4 in #15, step 2 in the "Catalogue" PR, step 5 in the "Menu" PR. In step 2:

- `hirahira_garden` contains the Japanese garden of section 3, with a rig drawn for each of the 24 blossoms, and the rig data moved from the renderer (ADR 0012);
- the thresholds of the legibility rules are: at least 14 in Oklab × 100 with normal colour vision, at least 7 in the three Machado simulations and at least 6 in lightness, for every pair of slots of every prefix;
- the renderer draws the blossom of the season shown;
- the light of the season and the colour of the flying petals come from the catalogue; the backgrounds stay in the renderer as long as there is only one arena.

Step 3 is in the "Season change" PR (ADR 0018):

- the wave starts with the background and music fade and crosses the field in 40 ticks, then the tablet;
- every blossom closes into a bud in 14 ticks, changes shape and reopens in 24, and never goes back to the old season, not even if the pair runs faster than the wind or a blossom falls;
- about one blossom in three drops a petal of the ending season; what is flying at the change stays in the old season;
- in pause the wave stops; the `season` example saves the frames of every change.

Step 6 is in the "Arenas" PR (ADR 0022):

- `Season` has left the core, which only counts the seasons that have passed: the reference game is identical, with 20 seasons passed;
- `hirahira_garden::Season` is an arena and one of its seasons. Every season of the catalogue carries the month in which it begins, the painting with its average colour, the scroll colours and the sound profile: renderer and audio no longer have per-season tables;
- the game starts in today's real season: every season declares its starting month, instead of a rule per hemisphere, so 2, 3 or 6 seasons of different length also work. The date is in UTC, from the platform clock;
- the paintings are found by their catalogue name: on macOS a build script includes every QOI in `assets/build`, in the browser all the WebP files are published and those of the chosen arena are downloaded;
- the menu has the Garden row with the dot atlas only with more than one arena: with one the menu is identical to before. The arena is saved with its key, and an unknown key brings back the Japanese garden;
- the particles are still the petals of the season's blossoms; the sound profiles remain the four of ADR 0014.

## 8. Risks and open points

| Topic | Note |
| --- | --- |
| Relearning the shapes every season | the slot colour never changes; the transformation wave shows which new blossom each slot corresponds to |
| Blue winter | blue flowers in winter are rare: the Japanese garden uses the berries of the ryū no tama, a seasonal piece (section 3) |
| Amount of content | about 180 blossoms for 8 arenas: feasible only because a blossom is a set of data |
| Score and difficulty | no multiplier for now; to be decided before comparing scores between players |
| Cultural review | for every arena, someone from the region before release |
