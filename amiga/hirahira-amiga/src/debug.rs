//! The debug layer: the measures of the loop, gathered twice a second, which the service ema shows
//! ([`crate::service`]). D turns it on and off in turn: off, page 1, page 2, off again. Here are
//! the measures and what they become on the tablet, without system calls, tested on the Mac.
//!
//! **What is measured** (ADR 0035):
//!
//! - **fps**: the game's loops per second, out of 50. Each loop waits for the vertical blank, puts
//!   the sprites' chains in place, moves the core on and prepares the next field: it is a new frame
//!   of the game, whether it redraws the field (one loop in two) or not;
//! - **skipped fields**: the vertical blanks without a loop of their own, counted from the time
//!   between two loops, a fiftieth of a second per field, over the last ten seconds;
//! - **ms per field**: the work of a loop, from the vertical blank to its end, the average and the
//!   worst of the half second;
//! - **the cost of each part**: every part is measured in every loop, those that do not draw
//!   included, so they share the average's base and add up to it; "altro" is what no part claims.
//!
//! When off, the layer costs one comparison per loop.

/// The raw code of D, which no longer moves the pair.
pub const KEY: u16 = crate::controls::code(hirahira_controls::Action::Service);

/// What is seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Nothing: the game does nothing extra.
    #[default]
    Off,
    /// Page 1: fps, the moment, the ms per field and the skipped fields.
    First,
    /// Page 2: the cost of each part and the machine.
    Second,
}

impl Mode {
    /// The mode after a press of D.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::First,
            Self::First => Self::Second,
            Self::Second => Self::Off,
        }
    }
}

/// The parts of the work of a loop, in the order of the tablet.
pub const PARTS: usize = 5;

/// The parts, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The core's ticks.
    Game = 0,
    /// The drawing: the field and the ema in the back buffer, the panels, the waits for the buffer
    /// and for the blitter, and at the season change the new painting read, unpacked and written.
    Draw = 1,
    /// The sprites: the chains put in Chip RAM after the vertical blank, the banks, the chains of
    /// the next field and the sway frames.
    Sprites = 2,
    /// The colours: the system palette and the copper's.
    Colours = 3,
    /// The sound: Paula's registers and the engine moved on.
    Sound = 4,
}

/// The moment of the game, as the tablet names it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Moment {
    /// The pair falls: no bloom, no petals, the painting still.
    #[default]
    Calm = 0,
    /// A group blooms, or the flowers fall afterwards.
    Bloom = 1,
    /// The petals fly.
    Petals = 2,
    /// The painting fades out, changes or fades in.
    Change = 3,
}

/// One loop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    /// The whole work, from the vertical blank, in µs.
    pub work: u32,
    /// The parts, in µs, as [`Part`].
    pub parts: [u32; PARTS],
    /// The sprites reached Chip RAM late.
    pub late: bool,
    /// The chains copied into Chip RAM.
    pub copies: u32,
}

/// What the game knows at the end of a window, besides the loops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The moment of the game.
    pub moment: Moment,
    /// The petals in flight.
    pub petals: u32,
    /// The voices Paula is playing.
    pub voices: u32,
    /// The free Chip RAM, in KB.
    pub chip: u32,
    /// The stack used, in bytes.
    pub stack: u32,
}

/// What the tablet shows: whole numbers, and times in tenths of a millisecond.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Values {
    /// The loops per second, out of 50.
    pub fps: u32,
    /// The moment.
    pub moment: Moment,
    /// The average and the worst work of a loop.
    pub average: u32,
    /// The worst.
    pub worst: u32,
    /// The fields skipped in the last ten seconds.
    pub skipped: u32,
    /// The parts, per loop: they add up to the average with "altro" ([`Values::other`]).
    pub parts: [u32; PARTS],
    /// The chains copied per loop, rounded.
    pub copies: u32,
    /// The fields with the sprites late, in the half second.
    pub late: u32,
    /// The petals in flight, the voices, the free Chip RAM in KB and the stack used in tenths of a
    /// KB.
    pub petals: u32,
    /// The voices.
    pub voices: u32,
    /// The free Chip RAM.
    pub chip: u32,
    /// The stack.
    pub stack: u32,
}

impl Values {
    /// Nothing measured yet.
    pub const NEW: Self = Self {
        fps: 0,
        moment: Moment::Calm,
        average: 0,
        worst: 0,
        skipped: 0,
        parts: [0; PARTS],
        copies: 0,
        late: 0,
        petals: 0,
        voices: 0,
        chip: 0,
        stack: 0,
    };

    /// The time that no part claims.
    #[must_use]
    pub fn other(&self) -> u32 {
        self.average.saturating_sub(self.parts.iter().sum())
    }
}

/// The windows of half a second kept for the skipped fields: ten seconds.
pub const WINDOWS: usize = 20;

/// The sums of a half-second window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Window {
    loops: u32,
    work: u32,
    worst: u32,
    parts: [u32; PARTS],
    skipped: u32,
    late: u32,
    copies: u32,
    /// How long it has lasted, in EClock ticks.
    elapsed: u32,
}

/// The debug layer: the mode and the measures.
#[derive(Clone, Copy, Debug)]
pub struct Overlay {
    /// What is seen.
    pub mode: Mode,
    window: Window,
    /// The skipped fields of the last windows, the oldest overwritten first.
    skipped: [u32; WINDOWS],
    next: usize,
    /// What the tablet shows.
    pub values: Values,
}

impl Default for Overlay {
    fn default() -> Self {
        Self::NEW
    }
}

/// Tenths of a millisecond from µs, rounded.
const fn tenths(micros: u32) -> u32 {
    (micros + 50) / 100
}

impl Overlay {
    /// Off, without measures.
    pub const NEW: Self = Self {
        mode: Mode::Off,
        window: Window {
            loops: 0,
            work: 0,
            worst: 0,
            parts: [0; PARTS],
            skipped: 0,
            late: 0,
            copies: 0,
            elapsed: 0,
        },
        skipped: [0; WINDOWS],
        next: 0,
        values: Values::NEW,
    };

    /// D: the next mode. The measures start again whenever the tablet opens.
    pub fn press(&mut self) {
        self.mode = self.mode.next();
        if self.mode == Mode::First {
            let mode = self.mode;
            *self = Self { mode, ..Self::NEW };
        }
    }

    /// A loop, which started `ticks` ticks of an EClock at `frequency` Hz after the previous one.
    /// True when the half-second window is full: then [`Self::finish`] is called.
    pub fn record(&mut self, sample: &Sample, ticks: u32, frequency: u32) -> bool {
        let window = &mut self.window;
        let field = (frequency / 50).max(1);
        window.loops += 1;
        window.work = window.work.saturating_add(sample.work);
        window.worst = window.worst.max(sample.work);
        for (sum, part) in window.parts.iter_mut().zip(sample.parts) {
            *sum = sum.saturating_add(part);
        }
        // The vertical blanks since the previous loop, rounded: one is this loop's.
        window.skipped += (ticks.saturating_add(field / 2) / field).saturating_sub(1);
        window.late += u32::from(sample.late);
        window.copies += sample.copies;
        window.elapsed = window.elapsed.saturating_add(ticks);
        window.elapsed >= frequency / 2
    }

    /// The values of the full window, with `state`, and a new window.
    pub fn finish(&mut self, state: &State, frequency: u32) {
        let window = self.window;
        let loops = window.loops.max(1);
        let per_loop = |total: u32| tenths(total / loops);
        let rate = u64::from(window.loops) * u64::from(frequency) * 2 + u64::from(window.elapsed.max(1));
        let fps = rate / (2 * u64::from(window.elapsed.max(1)));
        self.skipped[self.next] = window.skipped;
        self.next = (self.next + 1) % WINDOWS;
        self.values = Values {
            fps: u32::try_from(fps).unwrap_or(u32::MAX).min(50),
            moment: state.moment,
            average: per_loop(window.work),
            worst: tenths(window.worst),
            skipped: self.skipped.iter().sum(),
            parts: window.parts.map(per_loop),
            copies: (window.copies + loops / 2) / loops,
            late: window.late,
            petals: state.petals,
            voices: state.voices,
            chip: state.chip,
            stack: (state.stack * 10 + 512) / 1024,
        };
        self.window = Window::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round EClock: a field is exactly 14 000 ticks, half a second 25 fields.
    const FREQUENCY: u32 = 700_000;
    const FIELD: u32 = FREQUENCY / 50;

    #[test]
    fn d_turns_on_page_1_then_page_2_then_nothing() {
        assert_eq!(Mode::default(), Mode::Off);
        let mut overlay = Overlay::default();
        overlay.values.fps = 7;
        overlay.press();
        assert_eq!(overlay.mode, Mode::First);
        assert_eq!(overlay.values, Overlay::NEW.values, "the measures start again");
        overlay.values.fps = 7;
        overlay.press();
        assert_eq!(overlay.mode, Mode::Second);
        assert_eq!(overlay.values.fps, 7, "page 2 goes on with the same measures");
        overlay.press();
        assert_eq!(overlay.mode, Mode::Off);
    }

    #[test]
    fn a_loop_every_field_is_fifty_fps_and_nothing_skipped() {
        let mut overlay = Overlay::NEW;
        let sample = Sample { work: 12_000, parts: [1_000, 4_000, 3_000, 500, 600], late: false, copies: 3 };
        let mut done = false;
        for index in 0..25 {
            assert!(!done, "the window ends only after half a second: {index}");
            done = overlay.record(&sample, FIELD + 100 - 200 * (index % 2), FREQUENCY);
        }
        assert!(done);
        overlay.finish(
            &State { moment: Moment::Bloom, petals: 3, voices: 2, chip: 330, stack: 12_083 },
            FREQUENCY,
        );
        let values = overlay.values;
        assert_eq!((values.fps, values.skipped, values.moment), (50, 0, Moment::Bloom));
        assert_eq!((values.average, values.worst), (120, 120));
        assert_eq!(values.parts, [10, 40, 30, 5, 6]);
        assert_eq!(values.other(), 29, "the parts and the rest add up to the average");
        assert_eq!(
            (values.copies, values.late, values.petals, values.voices, values.chip),
            (3, 0, 3, 2, 330)
        );
        assert_eq!(values.stack, 118, "11.8 KB");
    }

    #[test]
    fn the_skipped_fields_are_the_blanks_without_a_loop_over_ten_seconds() {
        let mut overlay = Overlay::NEW;
        let slow = Sample { work: 30_000, parts: [40_000; PARTS], late: true, copies: 1 };
        // Every loop takes two fields: 25 fps, 25 skipped a second.
        for window in 0..30 {
            while !overlay.record(&slow, 2 * FIELD, FREQUENCY) {}
            overlay.finish(&State::default(), FREQUENCY);
            assert_eq!(overlay.values.fps, 25);
            let seen = u32::try_from((window + 1).min(WINDOWS)).unwrap();
            assert_eq!(overlay.values.skipped, 13 * seen, "13 loops in half a second, ring of ten seconds");
        }
        assert_eq!(overlay.values.late, 13);
        assert_eq!(overlay.values.other(), 0, "never below zero");
        // A loop of three seconds, as when the season is read: 149 fields skipped, fps at a third.
        assert!(overlay.record(&slow, 150 * FIELD, FREQUENCY));
        overlay.finish(&State::default(), FREQUENCY);
        assert_eq!(overlay.values.fps, 0);
        assert_eq!(overlay.values.skipped, 13 * 19 + 149);
    }
}
