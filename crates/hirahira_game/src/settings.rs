//! The player's settings (ADR 0013): how many blossoms are in play, how quickly they come down, in
//! which arena the game is played, the audio and, in the desktop app, whether anonymous statistics
//! are sent (ADR 0034). They produce the game rules and are remembered from one game to the next
//! through the [`SettingsStore`] port.

use hirahira_core::{Rules, Seasons, Speed, Varieties, Variety};
use hirahira_garden::ARENAS;

/// How quickly the pairs come down: five levels, from the breeze to the storm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pace {
    /// The slowest.
    Breeze,
    /// Slow.
    Gentle,
    /// The usual speed.
    #[default]
    Steady,
    /// Fast.
    Brisk,
    /// The fastest.
    Storm,
}

impl Pace {
    /// All the levels, from the slowest.
    pub const ALL: [Self; 5] = [Self::Breeze, Self::Gentle, Self::Steady, Self::Brisk, Self::Storm];

    /// The level, from 1 to 5.
    #[must_use]
    pub const fn level(self) -> u8 {
        self as u8 + 1
    }

    /// The level `level`, from 1 to 5.
    #[must_use]
    pub fn from_level(level: u8) -> Option<Self> {
        Self::ALL.get(usize::from(level.checked_sub(1)?)).copied()
    }

    /// The English name of the level, as the menu writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Breeze => "Breeze",
            Self::Gentle => "Gentle",
            Self::Steady => "Steady",
            Self::Brisk => "Brisk",
            Self::Storm => "Storm",
        }
    }

    /// The level after this one; after the storm it goes back to the breeze.
    #[must_use]
    pub fn next(self) -> Self {
        Self::from_level(self.level() % 5 + 1).unwrap_or_default()
    }

    /// The automatic fall of this level: starting speed, top speed and acceleration.
    #[must_use]
    pub const fn speed(self) -> Speed {
        let (start, fastest, every) = match self {
            Self::Breeze => (64, 20, 25),
            Self::Gentle => (56, 16, 22),
            Self::Steady => (48, 12, 20),
            Self::Brisk => (36, 8, 16),
            Self::Storm => (26, 5, 12),
        };
        Speed {
            start_ticks_per_row: start,
            fastest_ticks_per_row: fastest,
            faster_by_ticks: 2,
            every_pieces: every,
        }
    }
}

/// The player's choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Settings {
    /// How many blossom varieties are in play, from [`Settings::FEWEST`] to [`Settings::MOST`]: the
    /// rules bring it back between the two.
    pub blossoms: u8,
    /// How quickly they come down.
    pub pace: Pace,
    /// The sound is on.
    pub sound: bool,
    /// The season's ambient sounds are on.
    pub ambience: bool,
    /// The arena, as a position in the [`ARENAS`] catalogue: the first is the Japanese garden. It
    /// does not enter the rules: it decides what is seen and heard (ADR 0022).
    pub arena: usize,
    /// The desktop app sends anonymous statistics at the end of a game (ADR 0034). Off until the
    /// player turns it on; it does not enter the rules, and the browser does not use it.
    pub statistics: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { blossoms: 4, pace: Pace::Steady, sound: true, ambience: true, arena: 0, statistics: false }
    }
}

/// How much the garden grows in a season (ADR 0041): about thirty pairs, fewer with long chains and
/// for those who plan the rare blossoms.
const GARDEN: u16 = 100;
/// How much a rare blossom makes it grow (ADR 0042).
const RARE: u16 = 6;

impl Settings {
    /// The minimum number of blossoms in play.
    pub const FEWEST: u8 = 2;
    /// The maximum number of blossoms in play.
    pub const MOST: u8 = Variety::COUNT;

    /// The same settings with `count` blossoms in play, brought between the minimum and the maximum.
    #[must_use]
    pub fn with_blossoms(self, count: u8) -> Self {
        Self { blossoms: count.clamp(Self::FEWEST, Self::MOST), ..self }
    }

    /// The game rules: the blossoms stay the same from start to finish.
    #[must_use]
    pub fn rules(self) -> Rules {
        let blossoms = self.blossoms.clamp(Self::FEWEST, Self::MOST);
        let varieties = Varieties { initial: blossoms, max: blossoms, add_one_every_seasons: 0 };
        let seasons = Seasons { chains_per_season: 0 };
        Rules { varieties, seasons, garden: GARDEN, rare: RARE, speed: self.pace.speed(), ..Rules::default() }
    }

    /// The settings in TOML, to be saved. Without dependencies (ADR 0006): we write and read only
    /// the subset we need, simple keys with numbers, true or false values and the arena name in
    /// quotes. The arena is saved with its name in the catalogue, which does not change even if the
    /// arenas change order. A file written before the statistics has no `statistics` key: it reads
    /// as off, so the version stays the same.
    #[must_use]
    pub fn to_toml(self) -> String {
        let arena = ARENAS.get(self.arena).unwrap_or(&ARENAS[0]).key;
        format!(
            "{HEADER}\nversion = {VERSION}\nblossoms = {}\npace = {}\nsound = {}\nambience = {}\narena = \"{arena}\"\nstatistics = {}\n",
            self.blossoms,
            self.pace.level(),
            self.sound,
            self.ambience,
            self.statistics,
        )
    }

    /// The settings written by [`Settings::to_toml`]. An unknown key or an out-of-range value
    /// leaves the default value: a damaged file does not stop anyone from playing. An arena the
    /// catalogue does not have goes back to the Japanese garden. A file of another version is
    /// ignored.
    #[must_use]
    pub fn from_toml(text: &str) -> Self {
        let mut settings = Self::default();
        let pairs = text
            .lines()
            .map(|line| line.split_once('#').map_or(line, |(before, _)| before))
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()));
        let mut version = None;
        for (key, value) in pairs {
            match (key, value.parse::<u8>(), value.parse::<bool>()) {
                ("version", Ok(number), _) => version = Some(number),
                ("blossoms", Ok(number), _) if (Self::FEWEST..=Self::MOST).contains(&number) => {
                    settings.blossoms = number;
                }
                ("pace", Ok(number), _) => settings.pace = Pace::from_level(number).unwrap_or(settings.pace),
                ("sound", _, Ok(on)) => settings.sound = on,
                ("ambience", _, Ok(on)) => settings.ambience = on,
                ("statistics", _, Ok(on)) => settings.statistics = on,
                ("arena", _, _) => settings.arena = arena(value).unwrap_or(settings.arena),
                _ => {}
            }
        }
        if version == Some(VERSION) { settings } else { Self::default() }
    }
}

/// The catalogue position of the arena written in quotes, if the catalogue knows it.
fn arena(value: &str) -> Option<usize> {
    let key = value.strip_prefix('"')?.strip_suffix('"')?;
    ARENAS.iter().position(|arena| arena.key == key)
}

/// The comment at the top of the settings file.
const HEADER: &str = "# HiraHira settings.";
/// The format version: it changes if the keys change.
const VERSION: u8 = 1;

/// Where the settings are remembered: a file on macOS, the page's storage in the browser.
pub trait SettingsStore {
    /// The saved settings, or the default ones if there are none.
    fn load(&mut self) -> Settings;

    /// Remembers the settings for next time. If it cannot, the game goes on all the same.
    fn save(&mut self, settings: Settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An in-memory store, like the real ones but without a file.
    #[derive(Default)]
    struct Memory(Option<String>);

    impl SettingsStore for Memory {
        fn load(&mut self) -> Settings {
            self.0.as_deref().map_or_else(Settings::default, Settings::from_toml)
        }

        fn save(&mut self, settings: Settings) {
            self.0 = Some(settings.to_toml());
        }
    }

    #[test]
    fn every_combination_of_blossoms_and_pace_makes_valid_rules() {
        let mut combinations = 0;
        for blossoms in Settings::FEWEST..=Settings::MOST {
            for pace in Pace::ALL {
                let rules = Settings { pace, ..Settings::default().with_blossoms(blossoms) }.rules();
                assert_eq!(rules.validate(), Ok(()), "{blossoms} blossoms, {pace:?}");
                assert_eq!(
                    rules.varieties,
                    Varieties { initial: blossoms, max: blossoms, add_one_every_seasons: 0 }
                );
                combinations += 1;
            }
        }
        assert_eq!(combinations, 25);
    }

    #[test]
    fn the_steady_pace_is_todays_speed() {
        assert_eq!(Pace::default().speed(), Rules::default().speed);
        assert_eq!(Settings::default().rules().group_size, Rules::default().group_size);
    }

    #[test]
    fn faster_paces_fall_faster_from_start_to_finish() {
        let speeds = Pace::ALL.map(Pace::speed);
        assert!(speeds.windows(2).all(|pair| pair[1].start_ticks_per_row < pair[0].start_ticks_per_row));
        assert!(speeds.windows(2).all(|pair| pair[1].fastest_ticks_per_row < pair[0].fastest_ticks_per_row));
        assert!(speeds.windows(2).all(|pair| pair[1].every_pieces < pair[0].every_pieces));
    }

    #[test]
    fn each_pace_has_its_english_name_for_the_menu() {
        assert_eq!(Pace::ALL.map(Pace::name), ["Breeze", "Gentle", "Steady", "Brisk", "Storm"]);
    }

    #[test]
    fn paces_count_from_one_to_five_and_wrap_around() {
        assert_eq!(Pace::ALL.map(Pace::level), [1, 2, 3, 4, 5]);
        assert_eq!(Pace::from_level(0), None);
        assert_eq!(Pace::from_level(6), None);
        assert!(Pace::ALL.iter().all(|pace| Pace::from_level(pace.level()) == Some(*pace)));
        assert_eq!(Pace::Brisk.next(), Pace::Storm);
        assert_eq!(Pace::Storm.next(), Pace::Breeze);
    }

    #[test]
    fn the_number_of_blossoms_stays_between_two_and_six() {
        assert_eq!(Settings::default().blossoms, 4);
        assert_eq!(Settings::default().with_blossoms(1).blossoms, 2);
        assert_eq!(Settings::default().with_blossoms(9).blossoms, 6);
        assert_eq!(Settings::default().with_blossoms(5).blossoms, 5);
        let wild = Settings { blossoms: 40, ..Settings::default() };
        assert_eq!(wild.rules().varieties.max, 6, "the rules stay valid even with an absurd value");
    }

    #[test]
    fn settings_survive_a_save_and_a_load() {
        let mut store = Memory::default();
        assert_eq!(store.load(), Settings::default(), "the first time the defaults apply");
        let chosen = Settings {
            pace: Pace::Storm,
            sound: false,
            ambience: false,
            ..Settings::default().with_blossoms(6)
        };
        store.save(chosen);
        assert_eq!(store.load(), chosen);
        assert_eq!(
            chosen.to_toml(),
            "# HiraHira settings.\nversion = 1\nblossoms = 6\npace = 5\nsound = false\nambience = false\narena = \"japanese-garden\"\nstatistics = false\n"
        );
    }

    #[test]
    fn statistics_are_off_until_the_player_turns_them_on() {
        // Given the default settings, and a file written before the statistics existed
        let old = "version = 1\nblossoms = 3\n";
        // Then the statistics are off in both
        assert!(!Settings::default().statistics);
        assert!(!Settings::from_toml(old).statistics);
        // And once turned on they survive a save and a load, without changing the rules
        let on = Settings { statistics: true, ..Settings::default() };
        assert!(on.to_toml().contains("statistics = true\n"));
        assert_eq!(Settings::from_toml(&on.to_toml()), on);
        assert_eq!(on.rules(), Settings::default().rules());
        // And a damaged value leaves them off
        assert!(!Settings::from_toml("version = 1\nstatistics = yes\n").statistics);
    }

    #[test]
    fn the_arena_is_saved_by_its_lasting_name() {
        assert_eq!(Settings::default().arena, 0, "it starts in the Japanese garden");
        let text = Settings::default().to_toml();
        assert!(text.contains("arena = \"japanese-garden\""), "{text}");
        assert_eq!(Settings::from_toml(&text).arena, 0);
        let lost = Settings { arena: ARENAS.len(), ..Settings::default() };
        assert!(
            lost.to_toml().contains("arena = \"japanese-garden\""),
            "an arena that does not exist is saved as the first"
        );
    }

    #[test]
    fn an_unknown_arena_goes_back_to_the_japanese_garden() {
        for value in ["\"atlantis\"", "atlantis", "\"japanese-garden", "3", "\"\"", ""] {
            let settings = Settings::from_toml(&format!("version = 1\nblossoms = 3\narena = {value}\n"));
            assert_eq!(settings, Settings::default().with_blossoms(3), "arena = {value}");
        }
        let without = Settings::from_toml("version = 1\nblossoms = 5\n");
        assert_eq!(without.arena, 0, "a file from before the arenas stays valid");
        assert_eq!(without.blossoms, 5);
    }

    #[test]
    fn a_damaged_file_keeps_what_it_can_and_defaults_the_rest() {
        let text = "version = 1\nblossoms = 9\npace=2 # slow\nsound = 7\n  ambience = false\ncolour = 3\nnonsense\nblossoms = \"x\"\n";
        let settings = Settings::from_toml(text);
        assert_eq!(settings, Settings { pace: Pace::Gentle, ambience: false, ..Settings::default() });
        assert_eq!(Settings::from_toml("pace = 5"), Settings::default(), "without a version it is not read");
        assert_eq!(
            Settings::from_toml("version = 2\npace = 5"),
            Settings::default(),
            "nor with another version"
        );
        assert_eq!(Settings::from_toml(""), Settings::default());
        assert_eq!(Settings::from_toml("version = 1\npace = 0").pace, Pace::Steady);
    }
}
