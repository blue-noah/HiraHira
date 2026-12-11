//! Dove stanno campo e pannello nella finestra, in pixel con l'origine in alto a sinistra.

use hirahira_core::{COLUMNS, VISIBLE_ROWS};

/// Un rettangolo in pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Il bordo sinistro.
    pub x: f32,
    /// Il bordo superiore.
    pub y: f32,
    /// La larghezza.
    pub width: f32,
    /// L'altezza.
    pub height: f32,
}

/// La disposizione di un frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// La finestra.
    pub window: Rect,
    /// Il lato di una cella del campo.
    pub cell: f32,
    /// Le righe visibili del campo.
    pub board: Rect,
    /// Il pannello con le prossime coppie e i punti.
    pub panel: Rect,
}

/// Larghezza del gruppo campo + spazio + pannello, in celle.
const GROUP_COLUMNS: f32 = 6.0 + 0.8 + PANEL_COLUMNS;
const PANEL_COLUMNS: f32 = 3.2;
/// L'altezza del pannello, in celle: la tavoletta con le due sedi e il punteggio (ADR 0016).
const PANEL_ROWS: f32 = 4.6;
/// Margine verticale complessivo, in celle.
const MARGIN_ROWS: f32 = 1.6;
const MARGIN_COLUMNS: f32 = 1.0;

impl Layout {
    /// La disposizione per una finestra di `width` × `height` pixel: il gruppo è centrato e le
    /// celle sono le più grandi che ci stanno.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let (width, height) = (pixels(width), pixels(height));
        let columns = f32::from(COLUMNS);
        let rows = f32::from(VISIBLE_ROWS);
        let cell = (height / (rows + MARGIN_ROWS)).min(width / (GROUP_COLUMNS + MARGIN_COLUMNS)).max(1.0);
        let left = (width - GROUP_COLUMNS * cell) / 2.0;
        let top = (height - rows * cell) / 2.0;
        let board = Rect { x: left, y: top, width: columns * cell, height: rows * cell };
        let panel = Rect {
            x: left + (GROUP_COLUMNS - PANEL_COLUMNS) * cell,
            y: top,
            width: PANEL_COLUMNS * cell,
            height: PANEL_ROWS * cell,
        };
        Self { window: Rect { x: 0.0, y: 0.0, width, height }, cell, board, panel }
    }

    /// Il punto della finestra che corrisponde a (x, y) del campo, in celle dal basso a sinistra.
    #[must_use]
    pub fn on_board(&self, x: f32, y: f32) -> (f32, f32) {
        (self.board.x + x * self.cell, self.board.y + self.board.height - y * self.cell)
    }
}

#[allow(clippy::cast_precision_loss, reason = "le finestre sono molto più piccole di 2^24 pixel")]
fn pixels(value: u32) -> f32 {
    value.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: f32, right: f32) -> bool {
        (left - right).abs() < 1e-3
    }

    #[test]
    fn a_wide_window_fits_the_board_to_its_height() {
        let layout = Layout::new(1920, 1080);
        assert!(close(layout.cell, 1080.0 / 13.6));
        assert!(close(layout.board.height, 12.0 * layout.cell));
        assert!(close(layout.board.y + layout.board.height / 2.0, 540.0));
        let group_centre = (layout.board.x + layout.panel.x + layout.panel.width) / 2.0;
        assert!(close(group_centre, 960.0));
        assert!(close(layout.panel.x - layout.board.x - layout.board.width, 0.8 * layout.cell));
        assert!(close(layout.panel.height, 4.6 * layout.cell));
        assert_eq!(layout.window, Rect { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0 });
    }

    #[test]
    fn a_narrow_window_fits_the_group_to_its_width() {
        let layout = Layout::new(600, 1200);
        assert!(close(layout.cell, 600.0 / 11.0));
        assert!(close(layout.board.x, 0.5 * layout.cell));
    }

    #[test]
    fn a_minimised_window_keeps_a_usable_layout() {
        let layout = Layout::new(0, 0);
        assert!(close(layout.cell, 1.0));
        assert!(close(layout.window.width, 1.0));
    }

    #[test]
    fn board_coordinates_grow_upwards() {
        let layout = Layout::new(1360, 1360);
        let bottom_left = layout.on_board(0.0, 0.0);
        assert!(
            close(bottom_left.0, layout.board.x)
                && close(bottom_left.1, layout.board.y + layout.board.height)
        );
        let top_right = layout.on_board(6.0, 12.0);
        assert!(
            close(top_right.0, layout.board.x + layout.board.width) && close(top_right.1, layout.board.y)
        );
    }
}
