//! The smooth motion of the falling pair, as on the desktop and on the Amiga (`motion.rs`, `look.rs`
//! and `sway.rs` of `amiga/hirahira-amiga`), in 16 bits for the Z80.
//!
//! The game moves the pair at once; the drawing catches up. A spring follows the shifts, another the
//! turns, and a jump down shrinks at every tick. A pair is born from the bud, its blossoms turn when it
//! turns, and as it falls they sway like leaves and lean towards where it goes.
//!
//! Lengths are in 1/64 of a pixel, angles in 1/64 of a 256th of a turn, speeds a tick.

use hirahira_core::Orientation;

/// The ticks of the birth, from the bud to the open blossom, and those of the turn of a blossom.
const BIRTH: u8 = 12;
const TURN: u8 = 8;
/// The sway: 0.8 Hz, in 1/256 of a [`circle`]'s step a tick.
const SWAY: u16 = 437;
/// How far behind the pivot the satellite sways, 1.9 rad, in the circle's steps.
const BEHIND: u8 = 39;

/// The frames of a blossom of the pair, as `hirahira-assets` writes them; the open one is apart.
pub const OPEN: u8 = u8::MAX;
const TURNED: u8 = 3;
const LEANING: u8 = 5;

/// Sixteen times the sine in the first quarter of a circle of 128 steps.
const QUARTER: [i8; 33] = [
    0, 1, 2, 2, 3, 4, 5, 5, 6, 7, 8, 8, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 14, 15, 15, 15, 16, 16,
    16, 16, 16, 16,
];

/// A cell, 16 pixels, times the sine of `step`, of the 128 of a circle.
fn circle(step: u8) -> i8 {
    let half = step & 63;
    let value = QUARTER[usize::from(if half > 32 { 64 - half } else { half })];
    if step & 64 == 0 { value } else { -value }
}

/// The angle of the satellite around the pivot, anticlockwise from the right, in 256ths of a turn.
const fn angle(orientation: Orientation) -> u8 {
    match orientation {
        Orientation::Right => 0,
        Orientation::Up => 64,
        Orientation::Left => 128,
        Orientation::Down => 192,
    }
}

/// A damped spring that brings a value back to zero and overshoots by about a tenth: the desktop's, 22
/// radians per second and 0.6 of the critical damping, with sums of halves for its constants.
#[derive(Clone, Copy)]
struct Spring {
    value: i16,
    speed: i16,
}

impl Spring {
    const STILL: Self = Self { value: 0, speed: 0 };

    #[inline(never)]
    const fn tick(&mut self) {
        let (value, speed) = (self.value, self.speed);
        // 484/3600 of the value and 26.4/60 of the speed.
        let speed = speed - (value >> 3) - (speed >> 1) + (speed >> 4);
        let value = value + speed;
        let still = value < 16 && value > -16 && speed < 16 && speed > -16;
        *self = if still { Self::STILL } else { Self { value, speed } };
    }

    const fn moves(&self) -> bool {
        self.value != 0 || self.speed != 0
    }
}

/// How the pair follows the game. The pose is that of the last frame, without the springs.
pub struct Motion {
    /// The corner of the pivot and the angle of the satellite; nothing of them is known before the pair
    /// is seen.
    seen: bool,
    x: u8,
    y: i16,
    angle: u8,
    shift: Spring,
    turn: Spring,
    drop: i16,
    /// The satellite's corner from the pivot's, with the turn.
    around: (i8, i8),
    /// The ticks since the birth and since the last turn, up to their ends.
    born: u8,
    turned: u8,
    sway: u16,
    /// The frames of the two blossoms when they were last looked at, and the looks.
    leaning: (u8, u8),
    look: u8,
}

/// Where to draw the pivot: its corner. The satellite is [`Motion::around`] it.
pub type Corner = (i16, i16);

impl Motion {
    pub const fn new() -> Self {
        Self {
            seen: false,
            x: 0,
            y: 0,
            angle: 0,
            shift: Spring::STILL,
            turn: Spring::STILL,
            drop: 0,
            around: (0, 0),
            born: 0,
            turned: TURN,
            sway: 0,
            leaning: (OPEN, OPEN),
            look: 0,
        }
    }

    /// Another pair is born: only the sway goes on.
    pub const fn restart(&mut self) {
        self.seen = false;
        self.shift = Spring::STILL;
        self.turn = Spring::STILL;
        self.drop = 0;
        self.born = 0;
        self.turned = TURN;
    }

    /// The pair turns.
    pub const fn turn(&mut self) {
        self.turned = 0;
    }

    /// The game has the pivot at `y`, when it would have gone down by `step` pixels without a jump. To be
    /// given before [`Motion::go`].
    pub const fn jump(&mut self, y: i16, step: u8) {
        if self.seen {
            let jump = self.y + step as i16 - y;
            if jump > 1 || jump < -1 {
                self.drop += jump << 6;
            }
        }
    }

    /// The game has the pivot at `x` and the satellite towards `orientation`.
    pub fn go(&mut self, x: u8, orientation: Orientation) {
        let angle = angle(orientation);
        if self.seen {
            self.shift.value += (i16::from(self.x) - i16::from(x)) << 6;
            self.turn.value += i16::from(self.angle.wrapping_sub(angle) as i8) << 6;
        }
        self.seen = true;
        self.x = x;
        self.angle = angle;
        self.look_around();
    }

    fn look_around(&mut self) {
        let step = self.angle.wrapping_add((self.turn.value >> 6) as u8) >> 1;
        self.around = (circle(step + 32), -circle(step));
    }

    /// `ticks` later the game has the pivot at `y`: where to draw it.
    pub fn follow(&mut self, y: i16, ticks: u8) -> Corner {
        self.y = y;
        for _ in 0..ticks {
            if self.shift.moves() {
                self.shift.tick();
            }
            if self.turn.moves() {
                self.turn.tick();
                self.look_around();
            }
            if self.drop != 0 {
                // 9/16: the desktop's 55%.
                self.drop = (self.drop >> 1) + (self.drop >> 4);
                if self.drop == -1 {
                    self.drop = 0;
                }
            }
            self.sway = self.sway.wrapping_add(SWAY);
        }
        if self.born < BIRTH {
            self.born += ticks;
        }
        if self.turned < TURN {
            self.turned += ticks;
        }
        let mut corner = (i16::from(self.x), y);
        if self.shift.value != 0 {
            corner.0 += (self.shift.value + 32) >> 6;
        }
        if self.drop != 0 {
            corner.1 += (self.drop + 32) >> 6;
        }
        corner
    }

    /// The satellite's corner from the pivot's.
    pub const fn around(&self) -> (i8, i8) {
        self.around
    }

    /// The frames of the pivot and of the satellite.
    pub fn frames(&mut self) -> (u8, u8) {
        if self.born < BIRTH {
            let frame = self.born >> 2;
            return (frame, frame);
        }
        if self.turned < TURN {
            let frame = TURNED + (self.turned >> 2);
            return (frame, frame);
        }
        // The sway takes a frame of the sheet for a tenth of a second at least.
        self.look = self.look.wrapping_add(1);
        if self.look & 3 != 0 && self.shift.speed == 0 {
            return self.leaning;
        }
        // Clockwise, in 0.4 degrees: 0.04 rad for each cell a second of the shift, 20 degrees at most.
        let lean = if self.shift.speed == 0 {
            0
        } else {
            ((self.shift.speed >> 2) + (self.shift.speed >> 4)).clamp(-50, 50) as i8
        };
        let step = (self.sway >> 8) as u8;
        self.leaning = (leaning(lean - circle(step)), leaning(lean - circle(step.wrapping_add(BEHIND))));
        self.leaning
    }
}

/// The frame of a blossom that leans by `lean`, with its 6.3 degrees of sway.
const fn leaning(lean: i8) -> u8 {
    match lean {
        -7..=7 => OPEN,
        8..=19 => LEANING + 3,
        20..=30 => LEANING + 4,
        31.. => LEANING + 5,
        -19..=-8 => LEANING + 2,
        -30..=-20 => LEANING + 1,
        ..=-31 => LEANING,
    }
}
