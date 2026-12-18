# HiraHira — Brief for the paintings of the Mediterranean arena

This brief is for generating with Nano Banana the four backgrounds of the Mediterranean arena: winter, spring, summer, autumn. It is the sibling of `assets/art/nano-banana-brief.md`, which produced the paintings of the Japanese garden (images 07–10).

- **What stays the same.** Watercolour technique, soft light, framing, functional composition, proportions and resolution: these are the rules of the Japanese brief, taken over and made more precise with the game's real measurements (section 1).
- **What changes.** Only the place, the flora, the architecture and the light.
- **Language.** The explanations are in English. The prompts in section 7 are in English and are pasted as they are.
- **Sources.** Every botanical and climatic claim has a number in square brackets, for example [3], which points to the "Sources" section at the end. The research is from 15 December 2026.

## 1. Where the game sits on top of the painting

The painting covers the whole window. The field, the scroll and the tablet sit on top of it. The measurements come from `crates/hirahira_render/src/layout.rs` and from a snapshot at 1280 × 720 (ADR 0016 and 0017).

| Zone | Width | Height | What goes there in the painting |
| --- | --- | --- | --- |
| Field, with the silk of the scroll | from 27% to 57% | all | only calm things: sky, haze, distant sea, path, low walls |
| Tablet (ema) | from 57% to 72% | from 0% to 40% | only sky and haze, no branches or dark trunks |
| Below the tablet | from 57% to 72% | from 40% to 100% | medium, subdued details: path, steps, a low wall |
| Left band | from 0% to 25% | all | the interesting details |
| Right band | from 75% to 100% | all | the interesting details |

The field and the tablet form a centred group, so the field sits a little left of centre. The "calm zone" goes from 27% to 72% of the width: it is wider than the central third of the Japanese brief.

The painting is cropped to fill the window:

- in a window narrower than 16:9 the sides are lost;
- on a phone in portrait only the central strip is visible, roughly from 37% to 63%.

That strip must therefore hold up on its own as a place: path, low walls, sea, sky.

The painting reaches the game at 1280 × 720, in QOI on macOS and in WebP in the browser (ADR 0007 and 0017). Details smaller than a few pixels at that size are lost: this is another reason fine details are not needed.

## 2. The place: two settings

### A. A terraced olive grove-garden above the sea (recommended)

A hilly coast in terraces, with:

- terraces held up by dry-stone walls;
- old olive trees, an almond tree, a few orange trees;
- a vine pergola;
- a terracotta storage jar;
- a stone water basin;
- in the distance, the far-off sea.

It exists like this, almost identical, in Liguria, on the Amalfi Coast, in Sicily, in Greece, in Croatia, in Majorca.

### B. The courtyard of a rural house with a citrus grove

A garden enclosed by walls, with:

- a well in the centre and the citrus trees;
- a pergola;
- the basins;
- the arches of the house on one side.

It is intimate and has clear seasons, but it has three flaws:

- walls and arches bring architecture right into the field zone;
- the pale limewashed walls give a strong contrast;
- the walled courtyard recalls precise, recognisable places: the Andalusian patio, Islamic gardens, the picture-postcard masseria.

Citrus trees, moreover, are evergreen: without the almond tree and the vine the seasons are hard to read.

### Why A

- **It has the same grammar as the Japanese garden.**

  | Japanese garden | Terraced olive grove |
  | --- | --- |
  | trees framing from the two top corners | olive tree and pergola |
  | stone lantern | storage jar |
  | bamboo fence | dry-stone wall |
  | pond | water basin |
  | path heading into the haze | path descending towards the sea |

- **Every season has a real sign in the same place.**
  - The almond tree blooms at the end of winter on bare branches [1][2].
  - The vine is bare in winter, puts out leaves in March and colours them in autumn [10].
  - The orange trees are laden in winter [3].
  - The pomegranate ripens in autumn [9].
  - The olive trees stay silvery all year round [8].
  - Olive trees, vines and fruit trees really do live together on the same terraces [8][13][14].
- **It is Mediterranean without belonging to a single country.** The art of dry-stone walling is UNESCO intangible heritage of thirteen countries, including Italy, France, Spain, Greece, Croatia, Slovenia and Cyprus [13].
- **The centre is empty by nature.** The path, the terraces stepping down, the sea and the sky are already a calm zone.

The reference climate is that of the low coasts of the central Mediterranean. The Palermo averages for 1991–2020 are used [5]:

- rain from September to April, peaking in November;
- summer almost without rain: 5 mm in July;
- snow very rare.

## 3. The map of the place, the same in all four seasons

These elements always stay in the same place. Only leaves, flowers, fruit, grass, light and sky change.

| Where | Element | Role |
| --- | --- | --- |
| left band, from the edge | a large old olive tree, twisted silver-grey trunk, canopy filling the top-left corner | frame, like the cherry tree on the left |
| left, mid-depth (15–25%) | a young almond tree on the terrace below | the sign of winter |
| left, bottom | a low dry-stone wall leaving the corner diagonally; on it, a rough terracotta storage jar, without decorations | like the fence and the lantern |
| right band, from the edge | the corner of a pergola: two rough stone pillars, weathered wooden beams, the vine entering from the top-right corner | frame, like the branch on the right |
| right, at the foot of the pergola | a pomegranate shrub | the sign of autumn |
| right, mid-depth | a few orange trees on the terrace below, round dark-green canopies | the sign of winter |
| right, bottom | a square stone basin with still water reflecting the sky, two or three stone steps | like the pond |
| centre | a beaten-earth path with grassy edges, starting at the bottom centre and descending between two low walls | the calm emptiness |
| centre, far away | terraces of small olive trees stepping down into the haze, a thin strip of calm sea, a low headland, all very pale | the depth |
| top, centre | open sky | the place of the scroll and the tablet |

## 4. The colours of the game's blossoms

The slots have fixed colours: yellow, blue, crimson, white, pink, violet (plan `docs/plans/seasonal-blossoms.md`, section 2). Behind the field and the tablet there must be no large patches of these saturated colours.

| Game colour | In the painting | How to handle it |
| --- | --- | --- |
| yellow | broom, dry grass, warm light | broom only far away and on the sides, veiled; dry grass a light straw colour, not bright gold |
| blue | sea, sky | sea in a thin strip, pale grey-blue; sky light, almost white towards the horizon |
| crimson | poppies, pomegranates | a few small dots, only in the bottom corners or on the right edge |
| white | almond blossoms | only on the left, soft, with the veil of haze |
| pink | almond blossoms, cyclamens | as above; the cyclamens are small and in the shade, bottom left |
| violet | lavender | dull grey-lilac bushes, only bottom left |

Oranges are orange, and orange is not a game colour: they are the safest fruit to show. Lemons, being yellow, stay out.

## 5. The seasons

### Winter: late winter, January–February

- **Flowers.**
  - The almond tree is in bloom on branches still without leaves: white or faintly pinkish flowers [1][2].
  - At the foot of the wall are the marbled leaves of the cyclamen, which last until spring [6].
- **Fruit.** The orange trees are laden with ripe fruit; in Sicily the blood orange ripens from December to April [3].
- **Vegetation.**
  - The olive trees are evergreen, with the underside of the leaves silvery [8].
  - The vine on the pergola is bare [10].
  - The pomegranate is bare: it loses its leaves between late autumn and early winter [9].
  - The grass is full green, because it is the rainy season [5].
- **Light and sky.** A clear, cool morning after the rain, low sun from the left, long soft shadows. Washed blue sky, a few high clouds breaking up.
- **Weather.** It has just rained: dark, damp earth, a puddle on the path. No snow: on the coast it is very rare [5][4].
- **Sea.** Calm, pale steel-grey.

### Spring: April–May

- **Flowers.**
  - Red poppies, from April to mid-July, in fields and along roadsides [11]: few, small, in the bottom corners.
  - Broom in bloom, yellow, typical of the maquis, in May–June [12]: on the slope to the right and in the distance, veiled.
- **Vegetation.**
  - The vine puts out new leaves, light green; in Italy budburst starts in March [10].
  - The almond tree has its leaves [1].
  - The olive trees are silvery [8].
  - The grass is tall and green [5].
  - The last fruit remains on the orange trees [3].
- **Light and sky.** Soft morning light, a light haze, pale blue sky with soft white clouds.
- **Weather.** Mild; the rain decreases (44 mm in April, 26 in May) [5].
- **Sea.** Soft blue-grey.

### Summer: July–August

- **Flowers.** Lavender in bloom, in summer [15][16]: a few round, grey-lilac bushes next to the storage jar.
- **Vegetation.**
  - The grass is dry, straw-coloured. This is a choice of the painting, inferred from the climate: in July it hardly rains [5] and Mediterranean vegetation has to survive long dry summers [4].
  - The path is dusty and pale.
  - The pergola is dense, with cool shade beneath and bunches of grapes still green: the grape harvest runs from July to October [10][17].
  - The olive trees finished flowering in June [8].
- **Light and sky.** Warm late afternoon, heat haze softening the distances. Pale sky, almost white at the horizon, cloudless.
- **Weather.** Dry and still, no rain [5].
- **Sound, not painting.** Cicadas sing from mid-June to the end of August [18]. They are already in the summer ambience (ADR 0014); there are no animals in the painting.
- **Sea.** A silvery strip in the haze.

### Autumn: October–November

- **The first rains.** After the dry summer the rain returns in September and grows in October and November [5]. The painting shows a shower that has just passed:
  - grey and golden clouds breaking up;
  - darker wet stones;
  - a puddle on the path;
  - a hint of new green in the straw-coloured grass.
- **Fruit.**
  - The pomegranates are ripe, in October–November [9]; some are split. They are few and muted, on the right edge.
  - The olives change colour and are harvested from October to December [8]: the nets rolled up at the foot of the olive tree.
  - The grape harvest is over or down to the last bunches [17]: an empty wicker basket next to the pillar.
- **Vegetation.** The vine leaves turn yellow and red-orange, and some fall [10].
- **Flowers.** Pale pink wild cyclamens in the shade of the left wall: *Cyclamen hederifolium* flowers from late summer into autumn, before the leaves [6][7].
- **Light and sky.** Warm, low afternoon light passing through the clouds.
- **Sea.** Grey-blue, with patches of light.

## 6. How to generate the four images

**Model and format.**

- The most recent Nano Banana model you have, in reasoning mode if there is one.
- 16:9 format, the highest resolution available: at least 2K, 4K if there is one. The Japanese paintings are 2720 × 1530.
- Google's guides recommend:
  - asking for the format in the prompt or with the selector [19][20];
  - writing the scene as a narrative and not as a list of words [20];
  - describing what you want rather than what you do not want, keeping the "no"s for clean exclusions, such as "no text, no logos" [20].

  This is why each prompt describes the scene in positive terms and ends with a short "Keep out" line.

**The reference images.** The Nano Banana models accept several reference images [19]. Google's guide asks to give each one a role and to say what not to copy [20].

- **Image 1, the style.** A painting of the Japanese garden: `assets/art/backgrounds/garden-spring.jpeg`. Only the technique is copied, not the content.
- **Image 2, the place.** From the second generation onwards, the spring painting already chosen.

The Japanese brief did not use reference images: each background was a generation of its own, after the blossom sheet. This is why the lantern and the pond move from one season to the next. Here we want the same place, so spring is used as the mother image.

**The order.**

1. **Spring.** Attach image 1 and paste the spring prompt. Generate 4–6 attempts and choose with the checklist in section 8. In spring everything is visible: trees in leaf, light pergola, walls, sea.
2. **Summer, autumn, winter.** In a new conversation for each, attach image 1 and the chosen spring as image 2. Then paste the season's prompt: it asks to keep framing, walls, trunks, pergola, storage jar and basin identical.
3. **Corrections.** These are made with short edits on the best attempt, one at a time, with the sentence saying what stays the same. This is the method Google recommends [20]. For example: "Make the poppies in the bottom-left corner smaller and fewer. Keep everything else unchanged."

**The files.** Save the chosen paintings as `assets/art/backgrounds/mediterranean-<season>.jpeg`, with the season in English (`winter`, `spring`, `summer`, `autumn`), like those of the garden. Hooking them into the game is a separate step of the arena roadmap (plan `seasonal-blossoms.md`, section 7).

## 7. The prompts

Each prompt is complete: it is pasted on its own. The first paragraph, the technique, is the same in all four.

### Spring — to be generated first

Attachments: image 1, the style.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no cherry trees.

Paint a 16:9 landscape background for a calm puzzle game: a terraced olive garden on a
Mediterranean hillside above the sea, in spring. Soft watercolour and gouache illustration with
delicate thin brownish outlines, gentle gradients and a light paper grain, in the spirit of a
high-quality casual game. Dreamy, slightly soft focus, low contrast, muted natural colours,
misty atmospheric perspective. Eye-level view, as if standing at the top of the garden. Soft
light from the upper left.

Composition, which matters most: the band from about a quarter to three quarters of the width
is calm, simple and light, because a game board and a small wooden tablet will cover it. In that
band there are only open sky, soft haze, a thin pale band of distant sea and a low headland,
terraces of small olive trees stepping down into the haze, and a quiet beaten-earth path with
grassy edges that starts at the bottom centre and descends gently between two low dry-stone
walls. The upper part of that band, especially just right of centre, is open pale sky only.
All the interesting details stay in the outer left quarter and the outer right quarter.

Left quarter: a large old olive tree rooted at the far left edge, with a twisted silver-grey
trunk, its silvery-green canopy filling the top-left corner. Below it, on top of a low
dry-stone wall that leaves the bottom-left corner diagonally, a plain unglazed terracotta
storage jar. Further back on a lower terrace, a young almond tree.
Right quarter: the corner of a rustic vine pergola at the far right edge, two rough stone pillars
with weathered wooden beams, the vine entering the top-right corner. A pomegranate shrub at the
foot of the pillar. A few round dark-green orange trees on a lower terrace. In the bottom-right
corner, a small square stone water basin with still water reflecting the sky, and three stone
steps.

Spring: the grass is tall and fresh green. The vine has light-green young leaves just
unfurling. The almond tree is in fresh green leaf. A few small red wild poppies only in the two
bottom corners. Yellow Spanish broom shrubs on the far right slope and far away on the hills,
soft and veiled by haze. A few last oranges on the orange trees. Soft morning light with a gentle
haze, pale blue sky with soft white clouds, the sea a soft pale grey-blue.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**To avoid** (check by eye, because the model may add them anyway):

- whole fields of poppies;
- bright yellow broom behind the field;
- saturated blue sea;
- white limewashed houses with blue domes;
- bougainvillea;
- checked tablecloths, Vespas;
- photorealism, 3D rendering, harsh midday light, dramatic backlighting, glare, vignetting.

### Summer

Attachments: image 1, the style; image 2, the chosen spring.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no cherry trees.
Image 2 is the SAME PLACE in spring: keep its exact framing, camera, horizon line, path, dry-stone
walls, olive tree trunk, almond tree, pergola pillars and beams, terracotta jar, stone basin,
steps and orange trees exactly where they are. Change only the season, the light and the sky.

Paint the same 16:9 terraced olive garden above the Mediterranean sea in high summer. Soft
watercolour and gouache illustration with delicate thin brownish outlines, gentle gradients and
a light paper grain. Dreamy, slightly soft focus, low contrast, muted natural colours, misty
atmospheric perspective. Soft light from the upper left.

The band from about a quarter to three quarters of the width stays calm, simple and light: open
pale sky, heat haze, the thin silvery band of the distant sea, olive terraces fading into the
haze, and the quiet path between the low walls. The upper part of that band is open pale sky
only. Details stay in the outer left and right quarters.

Summer: the grass has dried to a pale straw colour, the path is pale and dusty. The pergola is
covered in dense green vine leaves, with deep cool shade beneath and a few bunches of small green
grapes. The olive trees are silvery and full, the almond and pomegranate in full green leaf.
Two or three rounded lavender bushes beside the terracotta jar, in soft greyish lilac. Warm late
afternoon light, a heat haze softening the distance, a cloudless sky that turns almost white
towards the horizon. Still, quiet and warm.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**To avoid:**

- saturated violet lavender fields;
- bright gold grass and light;
- sun or sunset in the sky behind the field;
- mirages or strong shimmering;
- beach umbrellas, deckchairs, beaches;
- photorealism, harsh midday light, glare.

### Autumn

Attachments: image 1, the style; image 2, the chosen spring.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no maple trees.
Image 2 is the SAME PLACE in spring: keep its exact framing, camera, horizon line, path, dry-stone
walls, olive tree trunk, almond tree, pergola pillars and beams, terracotta jar, stone basin,
steps and orange trees exactly where they are. Change only the season, the light and the sky.

Paint the same 16:9 terraced olive garden above the Mediterranean sea in mid autumn, just after
the first rain shower of the season. Soft watercolour and gouache illustration with delicate thin
brownish outlines, gentle gradients and a light paper grain. Dreamy, slightly soft focus, low
contrast, muted natural colours, misty atmospheric perspective. Soft light from the upper left.

The band from about a quarter to three quarters of the width stays calm, simple and light: soft
clearing clouds, haze, the thin pale grey-blue band of the distant sea with a few patches of
light, olive terraces fading into the haze, and the quiet path between the low walls with one
small puddle reflecting the sky. The upper part of that band is soft pale cloud and sky only.
Details stay in the outer left and right quarters.

Autumn: the vine leaves on the pergola are turning yellow and soft orange-red, a few falling. Two
or three ripe pomegranates on the shrub at the right edge, one split open, in muted red. An
empty wicker basket at the foot of the pergola pillar. Olives darkening from green to purple on
the old olive tree, a rolled harvest net at its foot. A few small pale-pink wild cyclamens in the
shade at the foot of the left wall. Damp, darker stones; straw-coloured grass with a faint hint
of new green. Warm low afternoon light breaking through soft grey and golden clouds that are
clearing after the rain.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**To avoid:**

- bright red and orange sunset;
- storm or lightning;
- heaps of pomegranates or grapes;
- red leaves scattered behind the field;
- pumpkins, Halloween decorations;
- photorealism, glare.

### Winter

Attachments: image 1, the style; image 2, the chosen spring.

```text
Image 1 is a STYLE reference only: copy its painting technique, softness, palette and level of
detail. Do not copy its content: no Japanese garden, no lantern, no bamboo, no snow.
Image 2 is the SAME PLACE in spring: keep its exact framing, camera, horizon line, path, dry-stone
walls, olive tree trunk, almond tree, pergola pillars and beams, terracotta jar, stone basin,
steps and orange trees exactly where they are. Change only the season, the light and the sky.

Paint the same 16:9 terraced olive garden above the Mediterranean sea in late winter, on a clear
morning after rain. Soft watercolour and gouache illustration with delicate thin brownish
outlines, gentle gradients and a light paper grain. Dreamy, slightly soft focus, low contrast,
muted natural colours, misty atmospheric perspective. Soft light from the upper left.

The band from about a quarter to three quarters of the width stays calm, simple and light: a
washed pale blue sky with a few high clouds clearing, the thin pale steel-grey band of the calm
distant sea, olive terraces fading into a light haze, and the quiet path between the low walls,
damp and darker, with one small puddle reflecting the sky. The upper part of that band is open
pale sky only. Details stay in the outer left and right quarters.

Late winter: the almond tree is in full bloom on bare branches, soft white blossoms with a faint
pink blush, airy and delicate, with a few petals drifting on the left side only. The orange trees
on the right are heavy with ripe orange fruit among dark-green leaves. The vine on the pergola is
bare, with twisted brown canes and no leaves. The pomegranate is bare. The olive trees stay
silvery green. The grass is lush and fresh green, the dry-stone walls have soft green moss, and
marbled cyclamen leaves grow at the foot of the left wall. Clear, cool, low morning sunlight
from the left with long soft shadows.

Keep out: people, animals, birds, boats, houses, churches, chapels, crosses, shrines, flags,
recognisable landmarks or volcanoes, signs, text, logos, watermark, frame, border, UI.
```

**To avoid:**

- snow or frost;
- Christmas decorations or nativity scenes;
- yellow lemons;
- almond trees in bloom filling the centre;
- heavy grey clouds;
- blue night light;
- photorealism, glare.

## 8. How to choose between the attempts

Check each attempt at 1280 × 720, that is as large as in the game, and also shrunk down.

- [ ] **Field zone.** From 27% to 57% of the width, at full height, there is nothing more contrasted than a low wall: no trunks, branches, saturated flowers or dark patches.
- [ ] **Tablet zone.** From 57% to 72% of the width, in the top 40%, there is only sky or haze.
- [ ] **Game colours.** No large patch of saturated yellow, blue, crimson, white, pink or violet behind the field. Test: squint; if a coloured patch jumps out in the calm zone, discard.
- [ ] **Phone strip.** From 37% to 63% it reads on its own as a place, and not as an empty hole.
- [ ] **Same place.** Overlay the attempt on the spring at 50% transparency: horizon, walls, olive trunk, pillars, storage jar and basin coincide.
- [ ] **Same hand.** Placed next to a painting of the Japanese garden, it looks like part of the same series: same thin outlines, same softness, same light from the left.
- [ ] **Right season.** It is recognisable without a caption. There are no signs of another season, such as snow, ripe grapes in spring or almond blossom in summer.
- [ ] **Nothing forbidden.** No person, animal, boat, house, religious symbol, flag, recognisable monument, text, signature or frame.
- [ ] **No postcard.** If it looks like an advert for a holiday resort, discard.

To see the painting in a game:

1. Copy it, locally and without committing, in place of `assets/art/backgrounds/garden-<season>.jpeg`.
2. Regenerate with `cargo run --release -p hirahira_assets -- assets/art assets/build`.
3. Save a few frames with `cargo run --release -p hirahira_render --example snapshot -- <folder> 1280 720`.
4. Restore the original files with `git checkout -- assets`.

## 9. Open points

| Topic | Note |
| --- | --- |
| Cyclamen | The starting examples placed it in winter. The most widespread wild cyclamen, *C. hederifolium*, instead flowers from late summer into autumn [6][7]; *C. repandum* in spring [22]. In the painting it is in autumn; in winter only the leaves remain. This must also be kept in mind for the arena's flower catalogue |
| Broom | It flowers in May–June [12], that is at the end of spring. American sources say April–June, the RHS summer and early autumn [21] |
| Lavender | *L. angustifolia* flowers in summer [15][16]; *L. stoechas*, wild on the coasts, in spring [16]. The summer painting uses the former, cultivated next to the storage jar |
| Dry grass in summer | It is inferred from the climate [4][5], not from a botanical source on the colour |
| The reference climate | The averages are from Palermo [5]; the blood orange dates are Sicilian [3]. On coasts further north, such as Liguria, the seasons shift a little later |
| Cultural review | The plan calls for a review by someone from the region before release (`seasonal-blossoms.md`, section 4) |

## Sources

Research from 15 December 2026, in the same format as `docs/flower-sources.md`: for each source, the sentence that supports the claim.

**[1] Almond, *Prunus dulcis*: flowering and leaves**

- https://it.wikipedia.org/wiki/Prunus_dulcis
  - flowers "white or slightly pinkish";
  - in mild climates it flowers "even between January and February", early varieties in "January–March";
  - "deciduous" tree;
  - widespread in "almost all the countries of the Mediterranean".

**[2] Almond: flowers before leaves**

- https://herbarivirtual.uib.cat/en/general/754/especie/ametler (Herbari virtual del Mediterrani Occidental, Universitat de les Illes Balears)
  - "The almond tree always flowers before leaf growth";
  - "Flowering in January and February";
  - "the flowers can be white or pink".

**[3] Oranges: ripening in winter**

- https://www.italia.it/it/sicilia/cosa-fare/arance-rosse-di-sicilia (official Italian tourism portal)
  - Moro "is found from December to February";
  - Sanguinello "until March";
  - Tarocco "until April and even beyond".

**[4] Mediterranean climate**

- https://en.wikipedia.org/wiki/Mediterranean_climate
  - "dry summers and wet winters";
  - plants "must be adapted to survive long, hot summer droughts";
  - "snow is generally seldom seen";
  - among the fruit crops "olive, figs, walnuts and grapes".

**[5] Palermo: 1991–2020 averages and snow**

- https://en.wikipedia.org/wiki/Palermo, section Climate, table for Palermo-Boccadifalco, source Servizio Meteorologico.

  | Month | Rain | Rainy days |
  | --- | --- | --- |
  | January | 71.4 mm | 9.3 |
  | April | 44.2 mm | 6.4 |
  | May | 25.6 mm | 3.7 |
  | July | 5.1 mm | 0.7 |
  | August | 13.4 mm | 1.8 |
  | September | 41.6 mm | 4.7 |
  | October | 77.2 mm | 7.8 |
  | November | 94.3 mm | 9.4 |
  | December | 81.3 mm | 10.1 |

  On snow: "Snow is rare, having occurred about a dozen times since 1945".

**[6] Sowbread, *Cyclamen hederifolium***

- https://it.wikipedia.org/wiki/Cyclamen_hederifolium
  - "pale pink" flowers that open "at the end of August or in September";
  - the leaves come afterwards and "persist until spring";
  - range "from southern Europe to Anatolia".

**[7] *Cyclamen hederifolium*, second source**

- https://rhs.org.uk/plants/cyclamen/growing-guide (Royal Horticultural Society): "Large flowers in shades of pink appear before the leaves in early autumn".
- https://www.botanic.cam.ac.uk/the-garden/plant-list/cyclamen-hederifolium/ (Cambridge University Botanic Garden): lists it among the "autumn-flowering" cyclamens.

**[8] Olive, *Olea europaea***

- https://it.wikipedia.org/wiki/Olea_europaea
  - "evergreen tree";
  - the lower surface of the leaf "silvery white in colour";
  - flowering "from May to the first half of June";
  - "October–December is the harvest period";
  - "the trunk is cylindrical and twisted".

**[9] Pomegranate, *Punica granatum***

- https://it.wikipedia.org/wiki/Punica_granatum
  - "Flowering takes place in May", flowers "of a bright red colour";
  - "The fruit ripens in October–November, depending on the variety";
  - "it is deciduous", leaf fall "takes place at the end of autumn or the beginning of winter";
  - present "since prehistoric times in the coastal area of the Mediterranean".

**[10] Grapevine, *Vitis vinifera***

- https://it.wikipedia.org/wiki/Vitis_vinifera
  - "deciduous plant that enters vegetative rest during the cold season";
  - in Italy budburst starts "from the beginning of March";
  - in autumn the leaves take on "a yellow or red colouring";
  - "pergola" training.

**[11] Poppy, *Papaver rhoeas***

- https://it.wikipedia.org/wiki/Papaver_rhoeas
  - "It flowers in spring from April until mid-July";
  - "it normally grows in fields and along the edges of roads and railways".
- Caution from the plan (`seasonal-blossoms.md`, section 4): it is drawn as a field flower, never as the remembrance poppy pin.

**[12] Spanish broom, *Spartium junceum***

- https://it.wikipedia.org/wiki/Spartium_junceum
  - "It flowers in the period between May and June", flowers "of an intense yellow colour";
  - "typical of garrigue and Mediterranean maquis habitats";
  - "Species native to the Mediterranean area".

**[13] Dry-stone walls, UNESCO heritage**

- https://ich.unesco.org/en/RL/art-of-dry-stone-walling-knowledge-and-techniques-01393
  - "Art of dry stone walling, knowledge and techniques", on the list of intangible cultural heritage;
  - the current inscription (2024) covers Andorra, Austria, Belgium, Cyprus, Croatia, France, Greece, Ireland, Italy, Luxembourg, Slovenia, Spain and Switzerland.

**[14] Terracing**

- https://it.wikipedia.org/wiki/Terrazzamento
  - walls "built dry and resting on the bedrock";
  - crops "especially of the olive and the vine", with the examples of the Amalfi Coast and the Cinque Terre;
  - "olive groves bounded by dry-stone walls in Liguria".

**[15] True lavender, *Lavandula angustifolia***

- https://www.rhs.org.uk/plants/91398/lavandula-angustifolia/details (Royal Horticultural Society): "mid to late summer it produces long, unbranched stalks carrying short, dense spikes of fragrant, pale to deep purple flowers".

**[16] Lavenders, flowering compared**

- https://www.botanic.cam.ac.uk/lavandula/ (Cambridge University Botanic Garden)
  - *L. angustifolia* "native to the mountains of southern Europe", "flowering in June";
  - the lavenders of the *L. stoechas* group "flower in spring".

**[17] Grape harvest**

- https://it.wikipedia.org/wiki/Vendemmia: "The harvest period varies between July and October (in the northern hemisphere)".

**[18] Cicadas**

- https://comptes-rendus.academie-sciences.fr/biologies/articles/10.1016/j.crvi.2014.10.008/
  - Mehdipour, Jalali Sendi and Zamanian, "External morphology and calling song characteristics in *Tibicen plebejus*", *Comptes Rendus Biologies* 338 (2015);
  - the adults appear "starting in warm places in mid-June and extending about 40 days".

**[19] Nano Banana: models and reference images**

- https://aistudio.google.com/docs/image-generation (Gemini API documentation)
  - the Nano Banana models go up to 4K and beyond;
  - "Mix up to 14 reference images to produce the final image".

**[20] Nano Banana: how to write prompts**

- https://cloud.google.com/blog/products/ai-machine-learning/ultimate-prompting-guide-for-nano-banana (Google Cloud, 9 December 2026)
  - "Write a narrative scene, not keywords";
  - "Favor positive framing — with targeted exceptions: Describe 'empty cobblestone street' rather than 'no cars,' saving negatives for clean exclusions ('no logos, no watermarks')";
  - "Label reference images by role, and what not to copy";
  - "End every edit with a keep clause";
  - "Make one change per turn";
  - formats including 16:9.
- https://deepmind.google/models/nano-banana/prompt-guide/ (Google DeepMind)
  - ask for the format in the prompt, for example a "widescreen backdrop";
  - name the technique early: "a watercolor painting".

**[21] Broom: sources outside the Mediterranean**

- https://calflora.net/bloomingplants/spanishbroom.html (California): April–June.
- https://www.rhs.org.uk/plants/68455/spartium-junceum/details: flowers "in summer and early autumn", in British gardens.

**[22] *Cyclamen repandum***

- https://www.rhs.org.uk/plants/5155/cyclamen-repandum/details: fragrant pink-red flowers "from mid-spring".
