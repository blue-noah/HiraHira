//! From touches on the screen to gestures (ADR 0019). The recogniser is a pure state machine: it
//! receives the fingers that land, move and lift, with their time, and returns gestures that know
//! nothing about the game. [`TouchPad`](crate::TouchPad) translates them into buttons; with the menu
//! open the touches go to the menu, and a finger held still for a long time opens it (ADR 0020).
//!
//! Gestures are relative and apply to the whole screen: what counts is how far the finger moves, not
//! where it lands. Measurements are in points, the browser's CSS pixels.

use core::time::Duration;

/// Below this movement, in points, a finger is still.
pub const TAP_SLOP: f32 = 10.0;
/// A still finger that lifts within this time is a tap; later it is nothing.
pub const TAP_TIME: Duration = Duration::from_millis(200);
/// A single finger that stays still for at least this time is held: [`Gesture::Hold`].
pub const HOLD_TIME: Duration = Duration::from_millis(600);

/// What a finger does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Finger {
    /// Lands.
    Down,
    /// Moves.
    Moved,
    /// Lifts.
    Up,
    /// The system took it away, for example for a call.
    Cancelled,
}

/// A finger at an instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// The same while the finger stays on the screen.
    pub id: u64,
    /// What it does.
    pub finger: Finger,
    /// Where it is, in points from the left.
    pub x: f32,
    /// Where it is, in points from the top.
    pub y: f32,
    /// When, from any instant as long as it is always the same one.
    pub time: Duration,
}

/// A direction on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Towards the left.
    Left,
    /// Towards the right.
    Right,
    /// Upwards.
    Up,
    /// Downwards.
    Down,
}

/// A recognised gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gesture {
    /// A finger landed and lifted quickly, without moving.
    Tap,
    /// Two fingers landed together and lifted quickly, without moving.
    TwoFingerTap,
    /// A finger started dragging in this direction. Until [`Gesture::Lift`] the drag stays on this
    /// axis: the other one is ignored.
    Drag(Direction),
    /// The dragging finger has travelled another cell in this direction.
    Step(Direction),
    /// The finger that was dragging has lifted.
    Lift,
    /// A single finger stayed still for [`HOLD_TIME`]: it arrives while the finger is still down,
    /// and nothing else comes when it lifts.
    Hold,
}

/// The axis of a drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// The axis along which the finger moved more; on a tie the horizontal one wins.
    fn of(dx: f32, dy: f32) -> Self {
        if dx.abs() >= dy.abs() { Self::Horizontal } else { Self::Vertical }
    }

    /// The coordinate on this axis.
    const fn along(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Horizontal => x,
            Self::Vertical => y,
        }
    }

    /// The direction on this axis: forwards is right or down.
    const fn direction(self, forwards: bool) -> Direction {
        match (self, forwards) {
            (Self::Horizontal, true) => Direction::Right,
            (Self::Horizontal, false) => Direction::Left,
            (Self::Vertical, true) => Direction::Down,
            (Self::Vertical, false) => Direction::Up,
        }
    }
}

/// Where and when a finger landed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Landing {
    id: u64,
    x: f32,
    y: f32,
    time: Duration,
}

/// How far along the gesture is.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// No finger.
    Idle,
    /// One or two fingers landed and still motionless: it can become a tap or a drag.
    /// `late` becomes true if a finger stayed down too long for a tap.
    Pending { landings: Vec<Landing>, late: bool },
    /// A finger drags along an axis. `anchor` is where the last step was made.
    Dragging { id: u64, axis: Axis, anchor: f32 },
    /// The gesture counts for nothing: too many fingers, two fingers dragged, a finger taken away by
    /// the system or the drag already over. It waits for all of them to lift.
    Spent,
}

/// The gesture recogniser.
#[derive(Clone, Debug, PartialEq)]
pub struct Gestures {
    /// The fingers on the screen now.
    down: Vec<u64>,
    state: State,
}

impl Default for Gestures {
    fn default() -> Self {
        Self { down: Vec::new(), state: State::Idle }
    }
}

impl Gestures {
    /// A finger landed, moved or lifted; `cell` is the side of a field cell, in points.
    /// Returns the gestures that result, often none.
    pub fn touch(&mut self, touch: Touch, cell: f32) -> Vec<Gesture> {
        let mut gestures = Vec::new();
        match touch.finger {
            Finger::Down => self.down(touch),
            Finger::Moved => self.moved(touch, cell, &mut gestures),
            Finger::Up | Finger::Cancelled => self.lifted(touch, &mut gestures),
        }
        gestures
    }

    /// Time has reached `time` without the fingers moving: if a single finger has been still for at
    /// least [`HOLD_TIME`], it is held. To be asked often, for example every frame.
    pub fn wait(&mut self, time: Duration) -> Option<Gesture> {
        let State::Pending { landings, .. } = &self.state else { return None };
        let [landing] = landings.as_slice() else { return None };
        if self.down.len() > 1 || time.saturating_sub(landing.time) < HOLD_TIME {
            return None;
        }
        self.state = State::Spent;
        Some(Gesture::Hold)
    }

    /// Forgets all the fingers, when the window loses focus: those still on the screen no longer
    /// count, until they lift and land again.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn down(&mut self, touch: Touch) {
        if self.down.contains(&touch.id) {
            return;
        }
        self.down.push(touch.id);
        let landing = Landing { id: touch.id, x: touch.x, y: touch.y, time: touch.time };
        match &mut self.state {
            State::Idle => self.state = State::Pending { landings: vec![landing], late: false },
            State::Pending { landings, .. } if landings.len() == 1 => landings.push(landing),
            // A third finger: not a gesture we know.
            State::Pending { .. } => self.state = State::Spent,
            // An extra finger while one is dragging changes nothing.
            State::Dragging { .. } | State::Spent => {}
        }
    }

    fn moved(&mut self, touch: Touch, cell: f32, gestures: &mut Vec<Gesture>) {
        match &mut self.state {
            State::Pending { landings, .. } => {
                let Some(landing) = landings.iter().find(|landing| landing.id == touch.id) else { return };
                let (dx, dy) = (touch.x - landing.x, touch.y - landing.y);
                if dx.hypot(dy) <= TAP_SLOP {
                    return;
                }
                if landings.len() > 1 {
                    // Two moving fingers are not a gesture we know.
                    self.state = State::Spent;
                    return;
                }
                let axis = Axis::of(dx, dy);
                let mut anchor = axis.along(landing.x, landing.y);
                gestures.push(Gesture::Drag(axis.direction(axis.along(dx, dy) > 0.0)));
                steps(axis, &mut anchor, axis.along(touch.x, touch.y), cell, gestures);
                self.state = State::Dragging { id: touch.id, axis, anchor };
            }
            State::Dragging { id, axis, anchor } if *id == touch.id => {
                steps(*axis, anchor, axis.along(touch.x, touch.y), cell, gestures);
            }
            State::Idle | State::Dragging { .. } | State::Spent => {}
        }
    }

    fn lifted(&mut self, touch: Touch, gestures: &mut Vec<Gesture>) {
        let before = self.down.len();
        self.down.retain(|id| *id != touch.id);
        if self.down.len() == before {
            return;
        }
        match &mut self.state {
            State::Pending { .. } if touch.finger == Finger::Cancelled => self.state = State::Spent,
            State::Pending { landings, late } => {
                for landing in landings.iter().filter(|landing| landing.id == touch.id) {
                    *late |= touch.time.saturating_sub(landing.time) > TAP_TIME;
                }
            }
            State::Dragging { id, .. } if *id == touch.id => {
                gestures.push(Gesture::Lift);
                self.state = State::Spent;
            }
            State::Idle | State::Dragging { .. } | State::Spent => {}
        }
        if self.down.is_empty() {
            // The fingers of a tap have all lifted, in time.
            if let State::Pending { landings, late: false } = &self.state {
                gestures.push(if landings.len() == 1 { Gesture::Tap } else { Gesture::TwoFingerTap });
            }
            self.state = State::Idle;
        }
    }
}

/// One step for every cell travelled from `anchor`, where the last one was made. To go back one step
/// the finger must travel the whole cell again: a finger trembling on the boundary does not go back
/// and forth.
fn steps(axis: Axis, anchor: &mut f32, position: f32, cell: f32, gestures: &mut Vec<Gesture>) {
    let cell = cell.max(1.0);
    loop {
        let travel = position - *anchor;
        let forwards = travel >= cell;
        if !forwards && travel > -cell {
            return;
        }
        *anchor += if forwards { cell } else { -cell };
        gestures.push(Gesture::Step(axis.direction(forwards)));
    }
}

#[cfg(test)]
mod tests;
