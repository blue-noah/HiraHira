//! The pieces of the service ema in the order of `service.hhe`: one table for two crates.
//!
//! `hirahira_assets` draws the pieces in this order (`service::pieces`), and the game
//! (`amiga/hirahira-amiga/src/service.rs`, which includes this file with `#[path]`) names them by
//! their place: a label is found by its text, at compile time, so the two can never drift apart.
//! That is why it uses only `core`.

/// The roles of a piece, as bits: the full ink and the ink at 2/3, colours 0 and 1.
pub const INK: u8 = 1;
/// The ink at 2/3 alone, colour 1: the labels.
pub const FADED: u8 = 2;
/// The dark ice, colour 23: what goes past a limit.
pub const WARNING: u8 = 4;

/// The size of the labels, in pixels per em: the smallest, below it the letters of a hires screen
/// fall apart.
pub const LABEL_SIZE: u8 = 14;
/// The size of the words.
pub const WORD_SIZE: u8 = 16;

/// The figures 0–9 and the comma.
pub const FIGURES: [&str; 11] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", ","];
/// The sizes the figures are drawn at, first to last, with their roles.
pub const FIGURE_SIZES: [(u8, u8); 4] =
    [(38, INK | WARNING), (18, INK | WARNING), (WORD_SIZE, INK), (LABEL_SIZE, INK | FADED | WARNING)];
/// The full stop and the slash at the size of the labels, with their roles.
pub const MARKS: [(&str, u8); 2] = [(".", FADED), ("/", INK | FADED)];
/// The words, in ink: "fps", then the four moments.
pub const WORDS: [&str; 5] = ["fps", "calma", "fioritura", "petali", "stagione"];
/// The labels, faded.
pub const LABELS: [&str; 33] = [
    "su 50",
    "momento",
    "ms per campo",
    "20",
    " media",
    "peggiore ",
    "campi saltati, ultimi 10 s",
    "costo per parte, ms",
    " su 20",
    "gioco",
    "disegno",
    "sprite",
    "colori",
    "suono",
    "altro",
    " · copie ",
    " · tardi ",
    "petali in volo ",
    "/16",
    "Paula ",
    "/4",
    "Chip libera ",
    " KB",
    "pila ",
    " · ",
    "Kick ",
    "AROS",
    "640×512i",
    "68EC020",
    "68020",
    "68030",
    "68040",
    "68060",
];

/// The figures at 38 px, then at 18, 16 and 14.
pub const FIGURES_38: usize = 0;
pub const FIGURES_18: usize = FIGURES_38 + FIGURES.len();
pub const FIGURES_16: usize = FIGURES_18 + FIGURES.len();
pub const FIGURES_14: usize = FIGURES_16 + FIGURES.len();
/// The comma, after the figures of each size.
pub const COMMA: usize = 10;
/// The full stop at 14 px.
pub const DOT: usize = FIGURES_14 + FIGURES.len();
/// The slash.
pub const SLASH: usize = DOT + 1;
/// "fps".
pub const FPS: usize = DOT + MARKS.len();
/// "calma", "fioritura", "petali", "stagione".
pub const MOMENTS: usize = FPS + 1;
/// The first label.
const FIRST_LABEL: usize = FPS + WORDS.len();
pub const OF_50: usize = label("su 50");
pub const MOMENT: usize = label("momento");
pub const MS_PER_FIELD: usize = label("ms per campo");
pub const TWENTY: usize = label("20");
pub const AVERAGE: usize = label(" media");
pub const WORST: usize = label("peggiore ");
pub const SKIPPED: usize = label("campi saltati, ultimi 10 s");
pub const COST: usize = label("costo per parte, ms");
pub const OF_20: usize = label(" su 20");
/// "gioco", "disegno", "sprite", "colori", "suono", "altro".
pub const PARTS: usize = label("gioco");
pub const COPIES: usize = label(" · copie ");
pub const LATE: usize = label(" · tardi ");
pub const IN_FLIGHT: usize = label("petali in volo ");
pub const OF_16: usize = label("/16");
pub const PAULA: usize = label("Paula ");
pub const OF_4: usize = label("/4");
pub const CHIP: usize = label("Chip libera ");
pub const KB: usize = label(" KB");
pub const STACK: usize = label("pila ");
pub const SEPARATOR: usize = label(" · ");
pub const KICK: usize = label("Kick ");
pub const AROS: usize = label("AROS");
pub const SCREEN: usize = label("640×512i");
/// "68EC020", "68020", "68030", "68040", "68060".
pub const CPUS: usize = label("68EC020");
/// How many pieces.
pub const COUNT: usize = FIRST_LABEL + LABELS.len();

/// The place of the label `text`; it does not compile if there is no such label.
const fn label(text: &str) -> usize {
    let mut at = 0;
    while at < LABELS.len() {
        if same(LABELS[at].as_bytes(), text.as_bytes()) {
            return FIRST_LABEL + at;
        }
        at += 1;
    }
    panic!("no such label");
}

/// True if the two texts are the same, at compile time.
const fn same(first: &[u8], second: &[u8]) -> bool {
    if first.len() != second.len() {
        return false;
    }
    let mut at = 0;
    while at < first.len() {
        if first[at] != second[at] {
            return false;
        }
        at += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_found_by_its_whole_text() {
        assert_eq!((label("su 50"), label("68060")), (FIRST_LABEL, COUNT - 1));
        assert!(same(b"AROS", b"AROS") && !same(b"AROS", b"AROs") && !same(b"AROS", b"ARO"));
    }

    #[test]
    #[should_panic(expected = "no such label")]
    fn a_label_that_is_not_there_does_not_compile() {
        let _ = label("su 60");
    }
}
