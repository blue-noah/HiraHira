//! The command line: `HiraHira DEMO` plays the reference game by itself, and with `SPRING`,
//! `SUMMER`, `AUTUMN` or `WINTER` the demo starts in that season of the garden. The season changes
//! only the painting: the game and its fingerprint stay the same. With `GARDEN` the demo plays with
//! the rules of the game, the growing garden and the rare blossoms, instead of the reference rules:
//! the same buttons, without a fingerprint to compare. `SYSTEM` keeps the system
//! running while the game plays, instead of the bare machine ([`crate::bare`]). `NASTY` turns on
//! `BLTPRI` for the blitter, to measure its effect. `PLAIN` leaves out the loader, Hana-fubuki,
//! while the game loads and changes season ([`crate::fubuki`]), to measure what it costs. `LOG` sends
//! the timeline of the start to the serial port ([`crate::trace`]).

use hirahira_garden::Date;

/// What the command line asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "one switch per word of the command line")]
pub struct Arguments {
    /// True if the game must play the reference game by itself.
    pub demo: bool,
    /// `GARDEN`: the demo with the rules of the game instead of the reference ones.
    pub garden: bool,
    /// The season the demo starts in, from 0, spring, to 3, winter.
    pub season: u8,
    /// `NASTY`: the blitter with `BLTPRI` on, to measure it.
    pub nasty: bool,
    /// `SYSTEM`: the system keeps the machine while the game plays, without the bare machine
    /// ([`crate::bare`]).
    pub system: bool,
    /// `PLAIN`: no loader while the game loads and changes season.
    pub plain: bool,
    /// `LOG`: the timeline of the start on the serial port ([`crate::trace`]).
    pub log: bool,
}

/// The season words, in the garden's order.
const SEASONS: [&[u8]; 4] = [b"SPRING", b"SUMMER", b"AUTUMN", b"WINTER"];

impl Arguments {
    /// Reads the words of the command line, ignoring upper and lower case.
    #[must_use]
    pub fn parse(line: &[u8]) -> Self {
        let mut arguments = Self::default();
        for word in line.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty()) {
            arguments.demo |= word.eq_ignore_ascii_case(b"DEMO");
            arguments.garden |= word.eq_ignore_ascii_case(b"GARDEN");
            arguments.nasty |= word.eq_ignore_ascii_case(b"NASTY");
            arguments.system |= word.eq_ignore_ascii_case(b"SYSTEM");
            arguments.log |= word.eq_ignore_ascii_case(b"LOG");
            arguments.plain |= word.eq_ignore_ascii_case(b"PLAIN");
            if let Some(season) = SEASONS.iter().position(|season| word.eq_ignore_ascii_case(season)) {
                arguments.season = u8::try_from(season).unwrap_or(0);
            }
        }
        arguments
    }

    /// A day in the season the demo starts in, in 2026.
    #[must_use]
    pub const fn start(&self) -> Date {
        let month = match self.season {
            1 => 7,
            2 => 10,
            3 => 1,
            _ => 4,
        };
        Date { year: 2026, month, day: 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hirahira_garden::Season;

    #[test]
    fn demo_alone_starts_in_spring() {
        let arguments = Arguments::parse(b"DEMO\n");
        assert_eq!(arguments, Arguments { demo: true, ..Arguments::default() });
        assert_eq!(Season::on(0, arguments.start()).set().name, "Spring");
    }

    #[test]
    fn a_season_word_moves_the_start_of_the_demo() {
        for (line, name) in
            [(&b"demo winter"[..], "Winter"), (b"Summer DEMO", "Summer"), (b"DEMO  AUTUMN\n", "Autumn")]
        {
            let arguments = Arguments::parse(line);
            assert!(arguments.demo);
            assert_eq!(Season::on(0, arguments.start()).set().name, name);
        }
    }

    #[test]
    fn nasty_turns_on_the_blitter_priority_and_system_keeps_the_system() {
        assert_eq!(
            Arguments::parse(b"DEMO NASTY"),
            Arguments { demo: true, nasty: true, ..Arguments::default() }
        );
        assert_eq!(
            Arguments::parse(b"demo system"),
            Arguments { demo: true, system: true, ..Arguments::default() }
        );
        assert!(Arguments::parse(b"plain").plain);
        assert!(Arguments::parse(b"demo garden").garden);
    }

    #[test]
    fn other_words_ask_for_nothing() {
        assert_eq!(Arguments::parse(b""), Arguments::default());
        assert_eq!(Arguments::parse(b"DEMONS SPRINGS"), Arguments::default());
    }
}
