//! Where the field and the panel sit in the window, in pixels with the origin at the top left.

use hirahira_core::{COLUMNS, VISIBLE_ROWS};
use hirahira_game::Insets;

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
}

/// The layout of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The window.
    pub window: Rect,
    /// The part of the window inside its insets, where the field, the panel and the scrolls sit.
    pub clear: Rect,
    /// The side of a field cell.
    pub cell: f32,
    /// The visible rows of the field.
    pub board: Rect,
    /// The panel with the next pairs and the points.
    pub panel: Rect,
}

/// Width of the field + gap + panel group, in cells.
const GROUP_COLUMNS: f32 = 6.0 + 0.8 + PANEL_COLUMNS;
const PANEL_COLUMNS: f32 = 3.2;
/// The height of the panel, in cells: the tablet with the two seats and the score (ADR 0016).
const PANEL_ROWS: f32 = 4.6;
/// Total vertical margin, in cells.
const MARGIN_ROWS: f32 = 1.6;
const MARGIN_COLUMNS: f32 = 1.0;
/// Stacked, between the bottom of the tablet and the field, in cells: the silk above the field, the
/// rod and the cord of the scroll, hung from the tablet.
const STACK_GAP: f32 = 1.3;

impl Layout {
    /// The layout for a window of `width` × `height` pixels: the group is centred and the cells
    /// are the largest that fit.
    ///
    /// Usually the panel sits to the right of the field. In a narrow, tall window, like a phone
    /// held upright, it sits above the field, if that makes the cells larger: the scroll hangs
    /// from the tablet (ADR 0019).
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self::within(width, height, Insets::NONE)
    }

    /// The same, with everything inside the `insets` of the window.
    #[must_use]
    pub fn within(width: u32, height: u32, insets: Insets) -> Self {
        let window = Rect { x: 0.0, y: 0.0, width: pixels(width), height: pixels(height) };
        let clear = Rect {
            x: insets.left,
            y: insets.top,
            width: (window.width - insets.left - insets.right).max(1.0),
            height: (window.height - insets.top - insets.bottom).max(1.0),
        };
        let Rect { width, height, .. } = clear;
        let rows = f32::from(VISIBLE_ROWS);
        let beside = (height / (rows + MARGIN_ROWS)).min(width / (GROUP_COLUMNS + MARGIN_COLUMNS));
        let stacked_rows = PANEL_ROWS + STACK_GAP + rows;
        let above =
            (height / (stacked_rows + MARGIN_ROWS)).min(width / (f32::from(COLUMNS) + MARGIN_COLUMNS));
        if above > beside {
            Self::stacked(window, clear, above.max(1.0))
        } else {
            Self::side_by_side(window, clear, beside.max(1.0))
        }
    }

    /// The panel to the right of the field.
    fn side_by_side(window: Rect, clear: Rect, cell: f32) -> Self {
        let rows = f32::from(VISIBLE_ROWS);
        let left = clear.x + (clear.width - GROUP_COLUMNS * cell) / 2.0;
        let top = clear.y + (clear.height - rows * cell) / 2.0;
        let board = Rect { x: left, y: top, width: f32::from(COLUMNS) * cell, height: rows * cell };
        let panel = Rect {
            x: left + (GROUP_COLUMNS - PANEL_COLUMNS) * cell,
            y: top,
            width: PANEL_COLUMNS * cell,
            height: PANEL_ROWS * cell,
        };
        Self { window, clear, cell, board, panel }
    }

    /// The panel above the field, both centred on the same axis.
    fn stacked(window: Rect, clear: Rect, cell: f32) -> Self {
        let rows = f32::from(VISIBLE_ROWS);
        let top = clear.y + (clear.height - (PANEL_ROWS + STACK_GAP + rows) * cell) / 2.0;
        let centre = clear.x + clear.width / 2.0;
        let panel = Rect {
            x: centre - PANEL_COLUMNS * cell / 2.0,
            y: top,
            width: PANEL_COLUMNS * cell,
            height: PANEL_ROWS * cell,
        };
        let board_width = f32::from(COLUMNS) * cell;
        let board = Rect {
            x: centre - board_width / 2.0,
            y: top + (PANEL_ROWS + STACK_GAP) * cell,
            width: board_width,
            height: rows * cell,
        };
        Self { window, clear, cell, board, panel }
    }

    /// True if the panel sits above the field instead of beside it.
    #[must_use]
    pub fn is_stacked(&self) -> bool {
        self.panel.y + self.panel.height <= self.board.y
    }

    /// The window point that corresponds to (x, y) of the field, in cells from the bottom left.
    #[must_use]
    pub fn on_board(&self, x: f32, y: f32) -> (f32, f32) {
        (self.board.x + x * self.cell, self.board.y + self.board.height - y * self.cell)
    }
}

#[allow(clippy::cast_precision_loss, reason = "windows are much smaller than 2^24 pixels")]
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
        let layout = Layout::new(600, 900);
        assert!(close(layout.cell, 600.0 / 11.0));
        assert!(close(layout.board.x, 0.5 * layout.cell));
        assert!(!layout.is_stacked());
    }

    #[test]
    fn a_phone_held_upright_puts_the_panel_above_the_board() {
        let layout = Layout::new(390, 844);
        assert!(layout.is_stacked());
        assert!(close(layout.cell, 844.0 / 19.5));
        // The field is larger than with the panel beside it.
        assert!(layout.cell > 390.0 / 11.0);
        // Tablet and field sit on the same axis, in the centre.
        assert!(close(layout.board.x + layout.board.width / 2.0, 195.0));
        assert!(close(layout.panel.x + layout.panel.width / 2.0, 195.0));
        assert!(close(layout.panel.height, 4.6 * layout.cell));
        assert!(close(layout.board.y - layout.panel.y - layout.panel.height, 1.3 * layout.cell));
        // The group is centred vertically.
        let bottom = layout.window.height - layout.board.y - layout.board.height;
        assert!(close(layout.panel.y, bottom));
    }

    #[test]
    fn a_very_thin_window_fits_the_column_to_its_width() {
        let layout = Layout::new(300, 1200);
        assert!(layout.is_stacked());
        assert!(close(layout.cell, 300.0 / 7.0));
        assert!(close(layout.board.x, 0.5 * layout.cell));
    }

    #[test]
    fn a_window_barely_taller_than_wide_keeps_the_panel_beside_when_cells_are_larger() {
        // On a tablet held upright the panel beside the field leaves the cells larger.
        let layout = Layout::new(768, 1024);
        assert!(!layout.is_stacked());
        assert!(close(layout.cell, 768.0 / 11.0));
    }

    #[test]
    fn a_wide_window_never_stacks() {
        for (width, height) in [(844, 390), (1200, 800), (1920, 1080), (800, 800)] {
            assert!(!Layout::new(width, height).is_stacked(), "{width}x{height}");
        }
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

    #[test]
    fn inside_the_insets_the_field_and_the_panel_are_clear_of_the_edges() {
        let upright = Insets { left: 0.0, top: 186.0, right: 0.0, bottom: 102.0 };
        let sideways = Insets { left: 186.0, top: 0.0, right: 60.0, bottom: 63.0 };
        for (width, height, insets) in [(1206, 2622, upright), (2622, 1206, sideways)] {
            let layout = Layout::within(width, height, insets);
            assert_eq!(layout.window, Layout::new(width, height).window, "the window is still the whole");
            assert_eq!(layout.is_stacked(), height > width);
            for rect in [layout.board, layout.panel] {
                assert!(rect.x >= insets.left && rect.y >= insets.top, "{rect:?}");
                assert!(rect.x + rect.width <= layout.window.width - insets.right, "{rect:?}");
                assert!(rect.y + rect.height <= layout.window.height - insets.bottom, "{rect:?}");
            }
        }
        assert_eq!(Layout::within(800, 600, Insets::NONE), Layout::new(800, 600));
    }
}
