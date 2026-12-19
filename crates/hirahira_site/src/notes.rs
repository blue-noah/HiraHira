//! The site's own words about the catalogue: what the game does not need but a visitor does. The
//! names, species, silhouettes and colours come from the catalogue (`hirahira_garden`); here are
//! the kanji, the flowering months, a few lines about each plant and the description of its
//! picture, keyed by the catalogue's names. The tests check that the notes cover the catalogue
//! exactly, so a new blossom cannot reach the site without its words, nor an old one linger.

/// What the site says about a blossom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlowerNote {
    /// The catalogue's name of the blossom, the key.
    pub name: &'static str,
    /// The name in Japanese script.
    pub kanji: &'static str,
    /// When it flowers around Tokyo and Kyoto.
    pub months: &'static str,
    /// A few lines about the plant, in HTML.
    pub about: &'static str,
    /// What its picture shows, for the `alt` text.
    pub picture: &'static str,
}

/// What the site says about a season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeasonNote {
    /// The catalogue's name of the season, the key.
    pub name: &'static str,
    /// The season in Japanese script.
    pub kanji: &'static str,
    /// Its reading.
    pub reading: &'static str,
    /// The line under its name in the list of blossoms.
    pub span: &'static str,
    /// The caption of its painting.
    pub caption: &'static str,
    /// What its painting shows, for the `alt` text.
    pub picture: &'static str,
}

/// The note about the blossom, if there is one.
#[must_use]
pub fn flower(name: &str) -> Option<&'static FlowerNote> {
    FLOWERS.iter().find(|note| note.name == name)
}

/// The note about the season, if there is one.
#[must_use]
pub fn season(name: &str) -> Option<&'static SeasonNote> {
    SEASONS.iter().find(|note| note.name == name)
}

/// The seasons of the Japanese garden.
pub const SEASONS: &[SeasonNote] = &[
    SeasonNote {
        name: "Spring",
        kanji: "春",
        reading: "haru",
        span: "From the first forsythia of March to the long wisteria of May.",
        caption: "Cherry blossom, wisteria and birdsong.",
        picture: "HiraHira in spring, with cherry trees and a stone lantern.",
    },
    SeasonNote {
        name: "Summer",
        kanji: "夏",
        reading: "natsu",
        span: "From the rainy season of June to the heat of August.",
        caption: "Lotus, hydrangea and the hum of cicadas.",
        picture: "HiraHira in summer, with green trees and a pond.",
    },
    SeasonNote {
        name: "Autumn",
        kanji: "秋",
        reading: "aki",
        span: "From the bush clover and spider lilies of September to the late blooms of November.",
        caption: "Chrysanthemum, cosmos and crickets at dusk.",
        picture: "HiraHira in autumn, with red maples.",
    },
    SeasonNote {
        name: "Winter",
        kanji: "冬",
        reading: "fuyu",
        span: "Few flowers open between December and February, so winter mixes late-winter blooms with \
               two seasonal treasures of the garden.",
        caption: "Plum, narcissus and wind over the snow.",
        picture: "HiraHira in winter, with snow on the garden.",
    },
];

/// The blossoms of the Japanese garden.
pub const FLOWERS: &[FlowerNote] = &[
    // Spring
    FlowerNote {
        name: "rengyō",
        kanji: "連翹",
        months: "March – April",
        about: "Bright yellow, four-lobed flowers that cover the bare branches before the leaves appear: \
                one of the first signals that spring has arrived. It came to Japan from China long ago, \
                prized both as a garden shrub and in traditional medicine.",
        picture: "Yellow four-lobed forsythia flower.",
    },
    FlowerNote {
        name: "nemofira",
        kanji: "ネモフィラ",
        months: "April – May",
        about: "A small wildflower from California and western North America, with sky-blue petals and a \
                white, speckled eye. In Japan it is best known from Hitachi Seaside Park in Ibaraki, where \
                it turns Miharashi Hill entirely blue in mid to late April.",
        picture: "Sky-blue nemophila flower with a white, speckled eye.",
    },
    FlowerNote {
        name: "botan",
        kanji: "牡丹",
        months: "April – May",
        about: "Known in China as the “king of flowers”, the tree peony arrived from China more than a \
                thousand years ago and became a classic motif of kimono and painted sliding doors. Temples \
                such as Hase-dera in Nara Prefecture are famous for their peony gardens.",
        picture: "Full, crimson double tree peony.",
    },
    FlowerNote {
        name: "asebi",
        kanji: "馬酔木",
        months: "March – May",
        about: "A native shrub with drooping strings of tiny white bells. Its name is written “horse-drunk \
                tree”: the plant is toxic, and a horse that eats its leaves is said to stagger as if drunk. \
                The deer of Nara leave it alone, so it is plentiful in Nara Park, and it already appears in \
                the Man’yōshū, an 8th-century poetry anthology.",
        picture: "Hanging white bell-shaped flowers of Japanese andromeda.",
    },
    FlowerNote {
        name: "sakura",
        kanji: "桜",
        months: "Late March – April",
        about: "Often called the national flower of Japan, though none is official. Somei-yoshino, the most \
                planted cherry, is traditionally credited to the gardeners of Somei village, now part of \
                Tokyo, around the end of the Edo period. Its peak lasts only about a week, and the whole \
                country follows the “cherry blossom front” on the news to plan <i>hanami</i>, picnics under \
                the trees.",
        picture: "Pale pink five-petalled cherry blossom with a rosy centre.",
    },
    FlowerNote {
        name: "fuji",
        kanji: "藤",
        months: "April – May",
        about: "A native climbing vine with fragrant clusters that, in some varieties, hang longer than a \
                metre. It is trained over wooden trellises, <i>fujidana</i>, to form shady canopies of \
                hanging flowers; the great wisteria of Ashikaga Flower Park, dating back to the 1860s, \
                draws crowds every spring.",
        picture: "Long hanging cluster of purple wisteria.",
    },
    // Summer
    FlowerNote {
        name: "himawari",
        kanji: "向日葵",
        months: "July – September",
        about: "Its Japanese name means “turning with the sun”, though only young plants really follow it. \
                Native to North America, it is now a classic sight of the Japanese summer, with vast fields \
                in Hokkaido and across the countryside.",
        picture: "Sunflower with yellow rays and a brown centre.",
    },
    FlowerNote {
        name: "ajisai",
        kanji: "紫陽花",
        months: "June – July",
        about: "Native to Japan and the flower of <i>tsuyu</i>, the rainy season. In acidic soil it takes up \
                aluminium and turns blue; in neutral or alkaline soil it leans pink. Buddhist temples in \
                Kamakura and Kyoto draw crowds to their hydrangea paths in June. In the game it is always \
                blue.",
        picture: "Round blue hydrangea flower head.",
    },
    FlowerNote {
        name: "sarusuberi",
        kanji: "百日紅",
        months: "July – September",
        about: "Its kanji mean “a hundred days of red”, for its very long bloom of frilly, crinkled flowers. \
                The Japanese name means “monkey slips”: the bark is so smooth that even a monkey would slip \
                off it.",
        picture: "Upright crimson cluster of crape myrtle flowers.",
    },
    FlowerNote {
        name: "kuchinashi",
        kanji: "梔子",
        months: "June – July",
        about: "White flowers that fade to cream, with a heavy, sweet scent that fills the air in early \
                summer. Its orange fruit never splits open, which may explain the name “no mouth”, and has \
                long been used as a yellow food dye.",
        picture: "Creamy white double gardenia.",
    },
    FlowerNote {
        name: "hasu",
        kanji: "蓮",
        months: "July – August",
        about: "Rising spotless from muddy ponds, the lotus is a symbol of purity in Buddhism. Each flower \
                lasts about four days, opening at dawn and closing again by midday, so lotus ponds are best \
                visited early in the morning.",
        picture: "Pink lotus flower seen from the side.",
    },
    FlowerNote {
        name: "hanashōbu",
        kanji: "花菖蒲",
        months: "June",
        about: "Bred into hundreds of varieties since the Edo period, with broad, flat petals in purple, \
                white and pink. Iris gardens are planted in wet fields, like the one in the Inner Garden of \
                Meiji Jingū in Tokyo.",
        picture: "Purple Japanese iris with yellow markings.",
    },
    // Autumn
    FlowerNote {
        name: "kiku",
        kanji: "菊",
        months: "October – November",
        about: "The flower of autumn and of the imperial house, whose crest is a sixteen-petalled double \
                chrysanthemum. Growers still compete at autumn chrysanthemum shows with blooms grown and \
                trained for a whole year.",
        picture: "Round golden chrysanthemum.",
    },
    FlowerNote {
        name: "rindō",
        kanji: "竜胆",
        months: "September – November",
        about: "Blue-violet bells that open in the sun and close again when the sky turns grey. The name, \
                “dragon’s gall”, comes from the Chinese name of its bitter root, used in traditional \
                medicine: one explanation is that its bitterness was likened to a dragon’s gall rather than \
                a bear’s.",
        picture: "Three upright blue gentian bells.",
    },
    FlowerNote {
        name: "higanbana",
        kanji: "彼岸花",
        months: "Mid to late September",
        about: "It seems to appear all at once around the autumn equinox, <i>higan</i>, lining the edges of \
                rice fields in red. The flowers and the leaves never meet: the leaves only grow after the \
                flowers have gone.",
        picture: "Red spider lily with long curling stamens.",
    },
    FlowerNote {
        name: "shūmeigiku",
        kanji: "秋明菊",
        months: "September – October",
        about: "Despite its name, “autumn-bright chrysanthemum”, it is no chrysanthemum but a Japanese \
                anemone, of the buttercup family. Long ago it came from China and ran wild; it was common \
                around Kibune, north of Kyoto, and is also called <i>kibunegiku</i>. The original is rosy \
                purple and double, with many petal-like sepals; the white form with few sepals drawn here \
                is one of the garden hybrids sold under its name.",
        picture: "White Japanese anemone with a yellow centre.",
    },
    FlowerNote {
        name: "kosumosu",
        kanji: "コスモス",
        months: "September – October",
        about: "A Mexican flower that reached Japan in the late 19th century and is also called \
                <i>akizakura</i>, “autumn cherry blossom”. Whole hillsides of swaying cosmos are a \
                favourite autumn outing.",
        picture: "Pink cosmos flower with a golden centre.",
    },
    FlowerNote {
        name: "hagi",
        kanji: "萩",
        months: "July – October",
        about: "Arching branches covered in small reddish-purple flowers. One of the Seven Flowers of \
                Autumn, it is the plant most often sung in the Man’yōshū, Japan’s oldest surviving \
                anthology of <i>waka</i> poetry.",
        picture: "Arching branch of small purple bush clover flowers, with leaves of three leaflets.",
    },
    // Winter
    FlowerNote {
        name: "fukujusō",
        kanji: "福寿草",
        months: "January – March",
        about: "Its name means “fortune and long life”, and since the Edo period it has been a classic \
                flower for the New Year. The glossy golden cups open only in sunshine and turn to follow it, \
                warming their centre and drawing the first insects of the year.",
        picture: "Cup-shaped yellow adonis flower.",
    },
    FlowerNote {
        name: "ryū no tama",
        kanji: "竜の玉",
        months: "November – February",
        about: "“Dragon’s jewels”: deep blue berries hidden in the low tufts of mondo grass, <i>ryū no \
                hige</i> or “dragon’s beard”, a common ground cover in Japanese gardens. Strictly they are \
                bare seeds, and thrown hard at the ground they bounce: children have long played with them.",
        picture: "Cluster of deep blue mondo grass berries among thin leaves.",
    },
    FlowerNote {
        name: "kantsubaki",
        kanji: "寒椿",
        months: "December – February",
        about: "A low camellia that blooms in the coldest months, deep pink to red against the snow. Unlike \
                the spring camellia, it lets its petals fall one by one, like the sasanqua.",
        picture: "Full red winter camellia.",
    },
    FlowerNote {
        name: "suisen",
        kanji: "水仙",
        months: "Late December – February",
        about: "Fragrant white stars with a golden cup. Brought from China long ago, it now grows wild on \
                coasts such as Echizen in Fukui and Awaji Island, where whole steep slopes bloom in \
                midwinter.",
        picture: "White narcissus with a deep yellow cup.",
    },
    FlowerNote {
        name: "ume",
        kanji: "梅",
        months: "January – March",
        about: "One of the first trees to blossom, opening in the cold weeks before spring. In the \
                Man’yōshū poems of the Nara period it appears about three times as often as the cherry; \
                Kitano Tenmangū in Kyoto holds a plum festival every 25 February.",
        picture: "Pink plum blossom with fine stamens.",
    },
    FlowerNote {
        name: "habotan",
        kanji: "葉牡丹",
        months: "December – February",
        about: "“Leaf peony”: a leafy cabbage that reached Japan in the Edo period and was bred there for its \
                rosette, whose centre turns white, pink or purple as the nights grow colder. It brightens \
                gardens and flower arrangements for the New Year.",
        picture: "Ornamental cabbage rosette, purple in the centre and green outside.",
    },
];

#[cfg(test)]
mod tests {
    use hirahira_garden::{ARENAS, Date, Season};

    use super::*;

    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];

    /// The words a flowering period may use besides the months: "Late March – April", "Mid to late
    /// September".
    const QUALIFIERS: [&str; 7] = ["Early", "Mid", "Late", "early", "mid", "late", "to"];

    /// The months named in a flowering period, from 1, January, in the order they are written.
    fn named_months(period: &str) -> Vec<u8> {
        period
            .split(|character: char| !character.is_alphabetic())
            .filter_map(|word| MONTHS.iter().position(|month| *month == word))
            .map(|index| u8::try_from(index + 1).expect("twelve months"))
            .collect()
    }

    /// Every month of the flowering period, from the first named to the last, across the new year if
    /// the period runs through it: "November – February" is 11, 12, 1 and 2.
    fn flowering_months(period: &str) -> Vec<u8> {
        let named = named_months(period);
        let (first, last) = (named[0], named[named.len() - 1]);
        let length = (last + 12 - first) % 12 + 1;
        (0..length).map(|step| (first - 1 + step) % 12 + 1).collect()
    }

    /// The months in which the season is the one in progress in its arena.
    fn season_months(season: Season) -> Vec<u8> {
        (1..=12)
            .filter(|&month| Season::on(season.arena_index(), Date { year: 2026, month, day: 1 }) == season)
            .collect()
    }

    #[test]
    fn a_flowering_period_runs_from_its_first_month_to_its_last_across_the_new_year() {
        assert_eq!(flowering_months("Late March – April"), [3, 4]);
        assert_eq!(flowering_months("Mid to late September"), [9]);
        assert_eq!(flowering_months("November – February"), [11, 12, 1, 2]);
        assert_eq!(season_months(Season::new(0, 3).expect("winter")), [1, 2, 12]);
    }

    #[test]
    fn every_flowering_period_is_written_with_months_and_a_few_qualifiers() {
        for note in FLOWERS {
            assert!(!named_months(note.months).is_empty(), "{}: {}", note.name, note.months);
            for word in note.months.split(|character: char| !character.is_alphabetic()) {
                assert!(
                    word.is_empty() || MONTHS.contains(&word) || QUALIFIERS.contains(&word),
                    "{}: {word} in {}",
                    note.name,
                    note.months
                );
            }
        }
    }

    #[test]
    fn every_blossom_is_at_its_best_in_at_least_one_month_of_its_season() {
        for season in Season::all() {
            let (set, months) = (season.set(), season_months(season));
            for blossom in &set.flowers {
                let (name, period) = (blossom.name, flower(blossom.name).expect("its note").months);
                let shared =
                    flowering_months(period).into_iter().filter(|month| months.contains(month)).count();
                assert!(shared > 0, "{name} ({period}) is not in {}: {months:?}", set.name);
            }
        }
    }

    #[test]
    fn every_blossom_of_the_catalogue_has_its_note_and_every_note_its_blossom() {
        let catalogue: Vec<&str> =
            Season::all().flat_map(|season| season.set().flowers.iter().map(|flower| flower.name)).collect();
        let notes: Vec<&str> = FLOWERS.iter().map(|note| note.name).collect();
        assert_eq!(notes, catalogue, "the same blossoms, in the catalogue's order");
        for name in catalogue {
            assert!(flower(name).is_some(), "{name}");
        }
        assert!(flower("tulip").is_none());
    }

    #[test]
    fn every_season_of_the_catalogue_has_its_note_and_every_note_its_season() {
        let catalogue: Vec<&str> =
            ARENAS.iter().flat_map(|arena| arena.seasons.iter().map(|season| season.name)).collect();
        let notes: Vec<&str> = SEASONS.iter().map(|note| note.name).collect();
        assert_eq!(notes, catalogue);
        assert!(season("Monsoon").is_none());
    }

    #[test]
    fn notes_are_complete_sentences_and_their_html_is_balanced() {
        for note in FLOWERS {
            assert!(!note.kanji.is_empty() && !note.months.is_empty(), "{}", note.name);
            for text in [note.about, note.picture] {
                assert!(text.ends_with('.'), "{}: {text}", note.name);
                assert!(!text.contains("  "), "{}: a double space in {text}", note.name);
                assert_eq!(text.matches("<i>").count(), text.matches("</i>").count(), "{}", note.name);
            }
        }
        for note in SEASONS {
            for text in [note.span, note.caption, note.picture] {
                assert!(text.ends_with('.') && !text.contains("  "), "{}: {text}", note.name);
            }
        }
    }
}
