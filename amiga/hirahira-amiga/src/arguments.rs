//! La riga di comando: `HiraHira DEMO` gioca da solo la partita di riferimento, e con
//! `SPRING`, `SUMMER`, `AUTUMN` o `WINTER` la dimostrazione comincia in quella stagione del
//! giardino. La stagione cambia solo il dipinto: la partita e la sua impronta restano le stesse.
//! `NASTY` accende `BLTPRI` per il blitter, per misurarne l'effetto.

use hirahira_garden::Date;

/// Che cosa chiede la riga di comando.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arguments {
    /// Vero se il gioco deve giocare da solo la partita di riferimento.
    pub demo: bool,
    /// La stagione di partenza della dimostrazione, da 0, primavera, a 3, inverno.
    pub season: u8,
    /// `NASTY`: il blitter con `BLTPRI` acceso, per misurarlo.
    pub nasty: bool,
}

/// Le parole delle stagioni, nell'ordine del giardino.
const SEASONS: [&[u8]; 4] = [b"SPRING", b"SUMMER", b"AUTUMN", b"WINTER"];

impl Arguments {
    /// Legge le parole della riga di comando, senza badare a maiuscole e minuscole.
    #[must_use]
    pub fn parse(line: &[u8]) -> Self {
        let mut arguments = Self::default();
        for word in line.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty()) {
            arguments.demo |= word.eq_ignore_ascii_case(b"DEMO");
            arguments.nasty |= word.eq_ignore_ascii_case(b"NASTY");
            if let Some(season) = SEASONS.iter().position(|season| word.eq_ignore_ascii_case(season)) {
                arguments.season = u8::try_from(season).unwrap_or(0);
            }
        }
        arguments
    }

    /// Un giorno della stagione di partenza della dimostrazione, nel 2026.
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
        assert_eq!(arguments, Arguments { demo: true, season: 0, nasty: false });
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
    fn nasty_turns_on_the_blitter_priority() {
        assert_eq!(Arguments::parse(b"DEMO NASTY"), Arguments { demo: true, season: 0, nasty: true });
    }

    #[test]
    fn other_words_ask_for_nothing() {
        assert_eq!(Arguments::parse(b""), Arguments::default());
        assert_eq!(Arguments::parse(b"DEMONS SPRINGS"), Arguments::default());
    }
}
