//! Il giocatore automatico degli esempi: gioca sempre la stessa partita, per confrontare i frame.

use hirahira_core::{Buttons, Phase};
use hirahira_game::Session;

/// Sposta ogni coppia verso una colonna che cambia, la gira ogni tanto e la lascia cadere.
pub fn player(session: &Session, tick: u32) -> Buttons {
    let Phase::Playing(pair) = session.game().phase() else { return Buttons::NONE };
    if !tick.is_multiple_of(4) {
        return Buttons::NONE;
    }
    let pieces = session.game().pieces();
    let target = u8::try_from((pieces * 7 + 3) % 6).unwrap_or(0);
    let column = pair.pivot().column.index();
    if pieces % 3 == 1 && pair.orientation() == hirahira_core::Orientation::Up {
        return Buttons::ROTATE_CLOCKWISE;
    }
    match column.cmp(&target) {
        std::cmp::Ordering::Less => Buttons::RIGHT,
        std::cmp::Ordering::Greater => Buttons::LEFT,
        std::cmp::Ordering::Equal => Buttons::SOFT_DROP,
    }
}

pub fn phase_name(phase: Phase) -> String {
    match phase {
        Phase::Spawning => "spawning",
        Phase::Playing(_) => "playing",
        Phase::Settling => "settling",
        Phase::Clearing(_) => "clearing",
        Phase::Sweeping => "sweeping",
    }
    .into()
}
