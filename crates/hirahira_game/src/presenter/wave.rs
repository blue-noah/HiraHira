//! L'onda del cambio di stagione (ADR 0018): un vento attraversa il campo da sinistra a destra e
//! poi la tavoletta. Ogni fiore che raggiunge si chiude a bocciolo, cambia forma e si riapre come
//! il fiore dello stesso posto nella stagione nuova. Il core non ne sa niente: un posto resta lo
//! stesso posto, e il colore del posto non cambia.

use hirahira_core::{Board, COLUMNS, Cell, Game, Phase, Position};

use super::{CELLS, centre, index};
use crate::motion::{MORPH_TICKS, morph, scatter};
use crate::particles::Particles;
use crate::scene::{Bloom, Image, Morph, Sprite};

/// In quanti tick il vento attraversa il campo, dal bordo sinistro al destro.
const CROSSING_TICKS: f32 = 40.0;
/// Dove stanno, più o meno, le due sedi della tavoletta, in celle dal bordo sinistro del campo
/// (ADR 0016): il vento le raggiunge dopo il campo, alla stessa velocità.
const PREVIEW_COLUMNS: [f32; 2] = [7.8, 9.1];
/// Un fiore su tanti lascia andare un petalo della stagione che finisce, quando il vento lo
/// raggiunge: un soffio appena accennato.
const SHED_ONE_IN: u32 = 3;

/// Il tick dell'onda in cui il vento arriva a `x` celle dal bordo sinistro del campo.
fn arrival(x: f32) -> f32 {
    CROSSING_TICKS * x / f32::from(COLUMNS)
}

/// Il tick dell'onda in cui il vento arriva alla colonna della cella.
fn column_arrival(position: Position) -> f32 {
    arrival(centre(position).0)
}

/// Dopo questi tick l'onda è passata anche sulla seconda sede della tavoletta.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "una costante piccola e positiva")]
const END: u16 = (CROSSING_TICKS * PREVIEW_COLUMNS[1] / COLUMNS as f32 + MORPH_TICKS) as u16 + 1;

/// L'onda in corso.
///
/// Un fiore cambia quando il vento lo tocca la prima volta, e da lì non torna mai indietro. La
/// coppia si sposta, quindi l'onda ricorda quando l'ha toccata; quando la coppia si posa, i suoi
/// fiori portano quel momento nella cella, e lo portano con sé se cadono.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wave {
    /// I tick dal cambio di stagione: l'onda parte insieme alla sfumatura dello sfondo e della
    /// musica.
    ticks: u16,
    /// Il tick dell'onda in cui il vento ha toccato la coppia in gioco.
    pair: f32,
    /// Il tick dell'onda in cui il vento ha toccato il fiore di ogni cella.
    cells: [f32; CELLS],
}

impl Default for Wave {
    /// Nessuna onda: è passata da un pezzo.
    fn default() -> Self {
        Self { ticks: END, ..Self::start() }
    }
}

impl Wave {
    /// L'onda che parte con il cambio di stagione: ogni fiore aspetta il vento nella sua colonna.
    pub(super) fn start() -> Self {
        let mut cells = [0.0; CELLS];
        for position in Position::all() {
            cells[index(position)] = column_arrival(position);
        }
        Self { ticks: 0, pair: f32::INFINITY, cells }
    }

    /// Un tick in più.
    pub(super) fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1).min(END);
    }

    /// Dopo il tick: `before` e `phase` sono il campo e la fase prima del tick. Segue la coppia in
    /// gioco, nuova se `fresh`, e i fiori che si posano o cadono; i fiori che il vento ha appena
    /// toccato lasciano andare ogni tanto un petalo della stagione che finisce.
    pub(super) fn follow(
        &mut self,
        before: &Board,
        phase: Phase,
        game: &Game,
        fresh: bool,
        particles: &mut Particles,
    ) {
        if self.ticks >= END {
            return;
        }
        let board = game.board();
        match phase {
            Phase::Playing(_) => self.land(before, board),
            Phase::Settling if board != before => self.fall(before),
            _ => {}
        }
        if let Phase::Playing(pair) = game.phase() {
            let touched = arrival(centre(pair.pivot()).0);
            self.pair = if fresh { touched } else { self.pair.min(touched) };
        }
        let now = f32::from(self.ticks);
        for position in Position::all().filter(|position| position.row.is_visible()) {
            let Cell::Blossom(blossom) = board.cell(position) else { continue };
            let touched = self.cells[index(position)];
            let picked = scatter(u32::try_from(index(position)).unwrap_or(0) ^ game.pieces())
                .is_multiple_of(SHED_ONE_IN);
            if picked && touched > now - 1.0 && touched <= now {
                let (x, y) = centre(position);
                particles.shed(blossom, x, y);
            }
        }
    }

    /// La coppia si è posata: le sue celle ricordano quando il vento l'ha toccata, se prima della
    /// loro colonna.
    fn land(&mut self, before: &Board, board: &Board) {
        for position in Position::all() {
            if before.cell(position).is_empty() && !board.cell(position).is_empty() {
                self.cells[index(position)] = column_arrival(position).min(self.pair);
            }
        }
    }

    /// I fiori sospesi sono scesi di una riga, e il loro momento con loro.
    fn fall(&mut self, before: &Board) {
        // Un fiore sospeso ha sempre una cella libera sotto.
        let falls: Vec<(Position, Position)> = Position::all()
            .filter(|position| before.is_floating(*position))
            .filter_map(|position| position.offset(0, -1).map(|below| (position, below)))
            .collect();
        let cells = self.cells;
        for (from, _) in &falls {
            self.cells[index(*from)] = column_arrival(*from);
        }
        for (from, to) in falls {
            self.cells[index(to)] = cells[index(from)];
        }
    }

    /// Il fiore della cella `position`, al passaggio dell'onda.
    pub(super) fn cell(&self, sprite: Sprite, position: Position, alpha: f32) -> Sprite {
        match sprite.image {
            Image::Blossom(_) => turned(sprite, self.at(self.cells[index(position)], alpha)),
            _ => sprite,
        }
    }

    /// Le sagome e i fiori della coppia, al passaggio dell'onda: i fiori della coppia cominciano a
    /// `pair_from`, quelli prima sono le celle, già trasformate con [`Wave::cell`].
    pub(super) fn pass_over(&self, sprites: &mut [Sprite], pair_from: usize, alpha: f32) {
        for (place, sprite) in sprites.iter_mut().enumerate() {
            let of_pair = match sprite.image {
                Image::Ghost(_) => true,
                Image::Blossom(_) => place >= pair_from,
                _ => false,
            };
            if of_pair {
                *sprite = turned(*sprite, self.at(self.pair, alpha));
            }
        }
    }

    /// Come si vedono le due coppie della tavoletta.
    pub(super) fn preview(&self, alpha: f32) -> [Morph; 2] {
        PREVIEW_COLUMNS.map(|x| self.at(arrival(x), alpha))
    }

    /// Il cambio di forma di un fiore toccato dal vento al tick `touched` dell'onda.
    fn at(&self, touched: f32, alpha: f32) -> Morph {
        if self.ticks >= END {
            return Morph::DONE;
        }
        morph(f32::from(self.ticks) + alpha - touched)
    }
}

/// Il fiore `sprite` nella fase `morph` del cambio di forma.
fn turned(sprite: Sprite, morph: Morph) -> Sprite {
    Sprite {
        scale_x: sprite.scale_x * morph.scale,
        scale_y: sprite.scale_y * morph.scale,
        bloom: Bloom { open: sprite.bloom.open * morph.open, ..sprite.bloom },
        previous: morph.previous,
        ..sprite
    }
}

#[cfg(test)]
mod tests;
