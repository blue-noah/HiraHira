//! Le impostazioni del giocatore (ADR 0013): quanti fiori sono in gioco, quanto in fretta
//! scendono, in quale arena si gioca e l'audio. Producono le regole della partita e si ricordano
//! tra una partita e l'altra attraverso la porta [`SettingsStore`].

use hirahira_core::{Rules, Speed, Varieties, Variety};
use hirahira_garden::ARENAS;

/// Quanto in fretta scendono le coppie: cinque livelli, dalla brezza alla tempesta.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pace {
    /// La più lenta.
    Breeze,
    /// Lenta.
    Gentle,
    /// La velocità di sempre.
    #[default]
    Steady,
    /// Veloce.
    Brisk,
    /// La più veloce.
    Storm,
}

impl Pace {
    /// Tutti i livelli, dal più lento.
    pub const ALL: [Self; 5] = [Self::Breeze, Self::Gentle, Self::Steady, Self::Brisk, Self::Storm];

    /// Il livello, da 1 a 5.
    #[must_use]
    pub const fn level(self) -> u8 {
        self as u8 + 1
    }

    /// Il livello `level`, da 1 a 5.
    #[must_use]
    pub fn from_level(level: u8) -> Option<Self> {
        Self::ALL.get(usize::from(level.checked_sub(1)?)).copied()
    }

    /// Il nome inglese del livello, come lo scrive il menu.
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

    /// Il livello dopo questo; dopo la tempesta si torna alla brezza.
    #[must_use]
    pub fn next(self) -> Self {
        Self::from_level(self.level() % 5 + 1).unwrap_or_default()
    }

    /// La caduta automatica di questo livello: velocità iniziale, massima e accelerazione.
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

/// Le scelte del giocatore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Settings {
    /// Quanti tipi di fiore sono in gioco, da [`Settings::FEWEST`] a [`Settings::MOST`]: le regole
    /// lo riportano tra i due.
    pub blossoms: u8,
    /// Quanto in fretta scendono.
    pub pace: Pace,
    /// Il suono è acceso.
    pub sound: bool,
    /// I suoni d'ambiente della stagione sono accesi.
    pub ambience: bool,
    /// L'arena, come posizione nel catalogo [`ARENAS`]: la prima è il giardino giapponese. Non
    /// entra nelle regole: decide che cosa si vede e si sente (ADR 0022).
    pub arena: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self { blossoms: 4, pace: Pace::Steady, sound: true, ambience: true, arena: 0 }
    }
}

impl Settings {
    /// Il minimo dei fiori in gioco.
    pub const FEWEST: u8 = 2;
    /// Il massimo dei fiori in gioco.
    pub const MOST: u8 = Variety::COUNT;

    /// Le stesse impostazioni con `count` fiori in gioco, portato tra il minimo e il massimo.
    #[must_use]
    pub fn with_blossoms(self, count: u8) -> Self {
        Self { blossoms: count.clamp(Self::FEWEST, Self::MOST), ..self }
    }

    /// Le regole della partita: i fiori restano gli stessi dall'inizio alla fine.
    #[must_use]
    pub fn rules(self) -> Rules {
        let blossoms = self.blossoms.clamp(Self::FEWEST, Self::MOST);
        let varieties = Varieties { initial: blossoms, max: blossoms, add_one_every_seasons: 0 };
        Rules { varieties, speed: self.pace.speed(), ..Rules::default() }
    }

    /// Le impostazioni in TOML, da salvare. Senza dipendenze (ADR 0006): scriviamo e leggiamo
    /// solo il sottoinsieme che serve, chiavi semplici con numeri, valori veri o falsi e il nome
    /// dell'arena tra virgolette. L'arena si salva con il suo nome nel catalogo, che non cambia
    /// anche se le arene cambiano ordine.
    #[must_use]
    pub fn to_toml(self) -> String {
        let arena = ARENAS.get(self.arena).unwrap_or(&ARENAS[0]).key;
        format!(
            "{HEADER}\nversion = {VERSION}\nblossoms = {}\npace = {}\nsound = {}\nambience = {}\narena = \"{arena}\"\n",
            self.blossoms,
            self.pace.level(),
            self.sound,
            self.ambience,
        )
    }

    /// Le impostazioni scritte da [`Settings::to_toml`]. Una chiave sconosciuta o un valore
    /// fuori dai limiti lascia il valore predefinito: un file rovinato non impedisce di giocare.
    /// Un'arena che il catalogo non ha torna al giardino giapponese. Un file di un'altra versione
    /// si ignora.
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
                ("arena", _, _) => settings.arena = arena(value).unwrap_or(settings.arena),
                _ => {}
            }
        }
        if version == Some(VERSION) { settings } else { Self::default() }
    }
}

/// La posizione nel catalogo dell'arena scritta tra virgolette, se il catalogo la conosce.
fn arena(value: &str) -> Option<usize> {
    let key = value.strip_prefix('"')?.strip_suffix('"')?;
    ARENAS.iter().position(|arena| arena.key == key)
}

/// Il commento in cima al file delle impostazioni.
const HEADER: &str = "# Le impostazioni di HiraHira.";
/// La versione del formato: cambia se cambiano le chiavi.
const VERSION: u8 = 1;

/// Dove si ricordano le impostazioni: un file su macOS, lo spazio della pagina nel browser.
pub trait SettingsStore {
    /// Le impostazioni salvate, o quelle predefinite se non ce ne sono.
    fn load(&mut self) -> Settings;

    /// Ricorda le impostazioni per la prossima volta. Se non si può, il gioco continua lo stesso.
    fn save(&mut self, settings: Settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un archivio in memoria, come quelli veri ma senza file.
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
                assert_eq!(rules.validate(), Ok(()), "{blossoms} fiori, {pace:?}");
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
        assert_eq!(wild.rules().varieties.max, 6, "le regole restano valide anche con un valore assurdo");
    }

    #[test]
    fn settings_survive_a_save_and_a_load() {
        let mut store = Memory::default();
        assert_eq!(store.load(), Settings::default(), "la prima volta valgono quelle predefinite");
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
            "# Le impostazioni di HiraHira.\nversion = 1\nblossoms = 6\npace = 5\nsound = false\nambience = false\narena = \"japanese-garden\"\n"
        );
    }

    #[test]
    fn the_arena_is_saved_by_its_lasting_name() {
        assert_eq!(Settings::default().arena, 0, "si comincia nel giardino giapponese");
        let text = Settings::default().to_toml();
        assert!(text.contains("arena = \"japanese-garden\""), "{text}");
        assert_eq!(Settings::from_toml(&text).arena, 0);
        let lost = Settings { arena: ARENAS.len(), ..Settings::default() };
        assert!(
            lost.to_toml().contains("arena = \"japanese-garden\""),
            "un'arena che non c'è si salva come la prima"
        );
    }

    #[test]
    fn an_unknown_arena_goes_back_to_the_japanese_garden() {
        for value in ["\"atlantis\"", "atlantis", "\"japanese-garden", "3", "\"\"", ""] {
            let settings = Settings::from_toml(&format!("version = 1\nblossoms = 3\narena = {value}\n"));
            assert_eq!(settings, Settings::default().with_blossoms(3), "arena = {value}");
        }
        let without = Settings::from_toml("version = 1\nblossoms = 5\n");
        assert_eq!(without.arena, 0, "un file di prima delle arene resta valido");
        assert_eq!(without.blossoms, 5);
    }

    #[test]
    fn a_damaged_file_keeps_what_it_can_and_defaults_the_rest() {
        let text = "version = 1\nblossoms = 9\npace=2 # lento\nsound = 7\n  ambience = false\ncolour = 3\nnonsense\nblossoms = \"x\"\n";
        let settings = Settings::from_toml(text);
        assert_eq!(settings, Settings { pace: Pace::Gentle, ambience: false, ..Settings::default() });
        assert_eq!(Settings::from_toml("pace = 5"), Settings::default(), "senza versione non si legge");
        assert_eq!(
            Settings::from_toml("version = 2\npace = 5"),
            Settings::default(),
            "né con un'altra versione"
        );
        assert_eq!(Settings::from_toml(""), Settings::default());
        assert_eq!(Settings::from_toml("version = 1\npace = 0").pace, Pace::Steady);
    }
}
