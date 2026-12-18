# 22. The arenas, and the season the game starts with

## Status

Accepted. Completes ADR 0011 and modifies ADRs 0007, 0012, 0013, 0014 and 0017.

## Context

An arena is a place in the world with its seasons, from 2 to 6, and its blossoms (plan `seasonal-blossoms.md`, section 4). Until today the core had `Season`, with the four temperate seasons, and the game always started in spring. The renderer knew the four paintings by name, the colours of the scroll season by season, and the audio knew the four seasons.

To add an arena three things are needed:

- that an arena with a number of seasons other than four touches neither the core nor the reference game;
- that a new arena is only data: catalogue and paintings, without changing renderer and audio;
- that the game starts in the real season of the place, on the day it is played. On 15 December Kyoto is in winter and Cape Town in summer.

## Decision

### `Season` leaves the core

- The core only counts the seasons that have passed, `Game::seasons_passed()`. `Event::SeasonChanged` no longer says which season begins.
- The presentation chooses the season that is shown: `hirahira_garden::Season`, an arena and one of its seasons. The one shown is `start.after(passed)`, that is `arena.seasons[(initial + passed) % count]`.
- The session receives the starting season from whoever creates it. Neither the arena nor the starting season enters the rules or the inputs: a game stays "rules + seed + buttons" (ADR 0011), and the reference game is identical: 1840 points, 455 pairs and 20 seasons passed.

### The arena in the catalogue

- `Arena` has a key that does not change (`japanese-garden`), the name the menu shows (`Japan`), the point on the atlas (longitude and latitude, approximate) and its seasons, from 2 to 6.
- Every `SeasonSet` carries, besides the name, the 6 blossoms and the light:
  - `begins`, the month in which it begins at the arena's place;
  - `backdrop`: the name of the painting, without extension, and its average colour;
  - `dress`: silk, light, cord, veil and pattern of the scroll (ADR 0016), which used to be in the renderer;
  - `sound`: the sound profile of the season (ADR 0014), which the audio used to choose from the core's `Season`.
- The particles are the petals of the season's blossoms, as today: there is no separate field. Snow, leaves or monsoon rain will come with the arenas that need them.
- `ARENAS` is the list of arenas. `Season::all()` goes through all of them, arena after arena, and `Season::slot()` gives the position of a season in this list: that is where the renderer keeps its painting and its tint.

### The starting season

- Every season declares the month in which it begins. On a date, the season in progress is the one that began most recently, even the year before. It is a pure function: `Arena::season_on(date)`, and `Season::on(arena, date)`.
- The alternative was a fixed rule per hemisphere: four meteorological seasons, shifted by six months in the south. It is not enough:
  - a tropical arena has two seasons of different length, for example dry from November and rainy from May;
  - the 6 Indian *ṛtu* last two months each;
  - a monsoon has three seasons.

  With the declared month all of these are data. A southern arena simply declares other months, so the hemisphere is not needed as a separate field.
- The date comes from the platform clock, in an app adapter: `SystemTime` on macOS, `web_time::SystemTime` in the browser. `Date::from_unix_seconds` converts it, without dependencies, with Howard Hinnant's `civil_from_days` algorithm.
- The date is in universal time: in the hours around a month boundary the season may be that of the day before or after. For a game this is fine, and no time zone is needed.
- The new game that starts on leaving the menu also starts from today's real season.

### The paintings of each arena

- macOS (ADR 0007): a renderer build script, `build.rs`, includes every `assets/build/*.qoi` in the program. A painting is looked up by the name the catalogue gives it. A test checks that for every season of every arena there are the QOI and the WebP.
- The `hirahira-assets` tool prepares the paintings of the catalogue's seasons, and `scripts/build-web-backgrounds.sh` all those in `assets/art/backgrounds`.
- Browser (ADR 0017): `scripts/build-web.sh` publishes all the WebP files in `assets/build/web`. The game downloads the paintings of the arena it starts in, in the order in which the player meets them. When a new arena is chosen in the menu, it downloads its paintings.

### The menu

- The menu has a **Garden** row between Pace and Ambience, with the name of the arena as its value. Below it there is a dot atlas: the continents are a pattern of faint ink dots, in hand-drawn 5-degree cells, without flags or borders. Every arena is an ink dot, and the chosen one becomes a small blossom in the colour of the cord, like the mark of the chosen row (ADR 0016).
- The left and right arrows go to the nearest arena to the west or the east, without wrapping around the world. Tapping or clicking a dot chooses its arena. Enter does nothing. Changing arena, like changing the rules, makes a new game start on leaving the menu.
- The row and the atlas are there only with more than one arena. With just one the menu is identical to before, pixel for pixel. `Sheet` says which rows there are and where they are.
- The arena is saved in the settings (ADR 0013) with its key: `arena = "japanese-garden"`. An unknown key brings back the Japanese garden.

## Consequences

- A new arena is added like this: its seasons and the entry in `ARENAS` in the catalogue, and one painting per season in `assets/art/backgrounds`, in QOI and in WebP with the usual tools. Renderer, audio and app do not change. The catalogue tests check the legibility rules, the months, the scroll colours and the paintings.
- The sound profiles remain four, the temperate ones of ADR 0014. An arena with different seasons chooses the closest one for each, until it has its own.
- With the real season, the winter bells ring in the real December too, if the game is played in the Japanese garden: ADR 0014 wanted them tied to the game's season, not to the calendar. Now the two coincide at the start of the game.
- The menu and the Garden row are tested with a test catalogue of two arenas, in the tests and in the `menu` example. The real catalogue still has one.
