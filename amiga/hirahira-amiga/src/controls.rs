//! Time and controls: 6 ticks every 5 frames, the keys and the joystick as the core's buttons.

use hirahira_controls::{Action, Platform, ways};
use hirahira_core::Buttons;

/// The core advances at 60 ticks a second and the PAL screen at 50 frames: one per frame and two
/// in the fifth, 60 ticks in 50 frames (plan, section 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    frame: u8,
}

impl Pace {
    /// The ticks of the next frame.
    pub const fn ticks(&mut self) -> u8 {
        self.frame = (self.frame + 1) % 5;
        if self.frame == 0 { 2 } else { 1 }
    }

    /// By how many fifths of a tick the frame's real time is ahead of the ticks done, after
    /// [`Pace::ticks`]: 1, 2, 3, 4 and 0 in the five frames. The ticks done are 1, 2, 3, 4 and 6,
    /// the real time 1.2, 2.4, 3.6, 4.8 and 6: with the fifths the pair falls by an equal stretch
    /// every frame.
    #[must_use]
    pub const fn fifths(&self) -> u8 {
        self.frame
    }
}

/// How many video frames have passed from one loop to the next, from the EClock: if the drawing
/// does not fit in a frame, the core still does the ticks of the real time. Every loop starts
/// after a vblank, so rounding is enough, without carrying remainders: the period estimated from
/// the EClock is never exact, and an accumulated remainder would sooner or later count one frame
/// too many. At most three at a time: after a long pause, such as the painting change, the game
/// does not jump ahead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frames {
    last: Option<u32>,
}

impl Frames {
    /// The most frames counted in one loop.
    pub const MAX: u32 = 3;

    /// The frames passed until `now`, in EClock ticks, with `period` ticks per frame: rounded, at
    /// least one and at most [`Frames::MAX`].
    pub fn passed(&mut self, now: u32, period: u32) -> u32 {
        let period = period.max(1);
        let Some(last) = self.last.replace(now) else {
            return 1;
        };
        let elapsed = now.wrapping_sub(last);
        (elapsed.saturating_add(period / 2) / period).clamp(1, Self::MAX)
    }
}

/// The raw codes of an action as bits, one per code; `place` is the direction, 0 for left. The
/// keys are in `hirahira_controls`, the same table as the desktop's and the website's. Always
/// called at compile time.
#[must_use]
pub const fn codes(action: Action, place: usize) -> u128 {
    let ways = ways(Platform::Amiga, action);
    let mut mask = 0;
    let mut way = 0;
    while way < ways.len() {
        mask |= 1 << ways[way][place].amiga();
        way += 1;
    }
    mask
}

/// The raw code of an action with one key.
///
/// # Panics
///
/// With no key or more: an error of the compiler, as it is called at compile time.
#[must_use]
#[allow(clippy::cast_possible_truncation, reason = "a code is under 128")]
pub const fn code(action: Action) -> u16 {
    let codes = codes(action, 0);
    assert!(codes.is_power_of_two(), "the action has one key");
    codes.ilog2() as u16
}

const LEFT: u128 = codes(Action::Move, 0);
const RIGHT: u128 = codes(Action::Move, 1);
const CLOCKWISE: u128 = codes(Action::RotateClockwise, 0);
const COUNTER_CLOCKWISE: u128 = codes(Action::RotateCounterClockwise, 0);
const DROP: u128 = codes(Action::SoftDrop, 0);
/// The keys the game follows.
const KEYS: u128 = LEFT | RIGHT | CLOCKWISE | COUNTER_CLOCKWISE | DROP;

/// What a key does on the title pond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// To the left, −1, or to the right, 1: the petal beside, or another value.
    Across(i32),
    /// Up, −1, or down, 1: the petal or the row above or below.
    Down(i32),
    /// Confirms.
    Confirm,
    /// Closes the panel.
    Back,
    /// The sound off or on.
    Sound,
    /// Leaves the game.
    Quit,
}

/// What each action does on the pond: the keys come from the table.
const CHOICES: [(u128, Choice); 8] = [
    (codes(Action::ChangeValue, 0), Choice::Across(-1)),
    (codes(Action::ChangeValue, 1), Choice::Across(1)),
    (codes(Action::ChooseRow, 0), Choice::Down(-1)),
    (codes(Action::ChooseRow, 1), Choice::Down(1)),
    (codes(Action::Confirm, 0), Choice::Confirm),
    (codes(Action::Back, 0), Choice::Back),
    (codes(Action::Sound, 0), Choice::Sound),
    (codes(Action::Quit, 0), Choice::Quit),
];

/// What the key of raw code `code`, pressed, does on the pond, if anything.
#[must_use]
pub fn choice(code: u16) -> Option<Choice> {
    let key = 1_u128.checked_shl(u32::from(code))?;
    CHOICES.iter().find(|(codes, _)| codes & key != 0).map(|&(_, choice)| choice)
}

/// The release bit in the raw codes.
pub const RELEASE: u16 = 0x80;

/// The keys held down, from the `IDCMP_RAWKEY` events, and the joystick read every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    /// One bit per raw code: the key is down. A bit and not a counter, because the keyboard's
    /// auto-repeat sends several presses for a single release.
    down: u128,
}

impl Controls {
    /// A keyboard event: the raw code, with the release bit.
    pub fn key(&mut self, code: u16) {
        let raw = code & !RELEASE;
        if raw >= 128 || KEYS & 1 << raw == 0 {
            return;
        }
        if code & RELEASE == 0 {
            self.down |= 1 << raw;
        } else {
            self.down &= !(1 << raw);
        }
    }

    /// Forgets the keys held, for example when the window loses the keyboard.
    pub const fn release_all(&mut self) {
        self.down = 0;
    }

    /// The core's buttons, with the joystick bits of `ReadJoyPort` (zero if there is none).
    #[must_use]
    pub fn buttons(&self, joystick: Joystick) -> Buttons {
        // The codes of each action are masks made at compile time: this runs every field, and a loop
        // over the codes here cost the 68020 a few thousandths of a second.
        let pressed = |codes: u128| self.down & codes != 0;
        let mut buttons = Buttons::NONE;
        if pressed(LEFT) || joystick.left {
            buttons = buttons.with(Buttons::LEFT);
        }
        if pressed(RIGHT) || joystick.right {
            buttons = buttons.with(Buttons::RIGHT);
        }
        if pressed(CLOCKWISE) || joystick.fire || joystick.up {
            buttons = buttons.with(Buttons::ROTATE_CLOCKWISE);
        }
        if pressed(COUNTER_CLOCKWISE) || joystick.blue {
            buttons = buttons.with(Buttons::ROTATE_COUNTER_CLOCKWISE);
        }
        if pressed(DROP) || joystick.down {
            buttons = buttons.with(Buttons::SOFT_DROP);
        }
        buttons
    }
}

/// The joystick, or the CD32 pad, in port 2.
#[allow(clippy::struct_excessive_bools, reason = "one bit per direction and button, like the hardware")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joystick {
    /// Left.
    pub left: bool,
    /// Right.
    pub right: bool,
    /// Up: turns clockwise, like ↑.
    pub up: bool,
    /// Down: falls faster.
    pub down: bool,
    /// Fire, or the pad's red button: turns clockwise.
    pub fire: bool,
    /// The CD32 pad's blue button: turns counter-clockwise.
    pub blue: bool,
    /// The CD32 pad's Play button: opens the menu, and goes back to the game.
    pub play: bool,
}

/// The bits of `ReadJoyPort`, lowlevel.library's names.
mod port {
    /// The controller type: joystick or pad, not mouse.
    pub const TYPE_MASK: u32 = 0xF000_0000;
    /// A CD32 pad.
    pub const TYPE_GAME_CONTROLLER: u32 = 1 << 28;
    /// A joystick.
    pub const TYPE_JOYSTICK: u32 = 3 << 28;
    pub const JOY_LEFT: u32 = 1 << 1;
    pub const JOY_RIGHT: u32 = 1;
    pub const JOY_UP: u32 = 1 << 3;
    pub const JOY_DOWN: u32 = 1 << 2;
    /// Fire, or the red button of the CD32 pad.
    pub const BUTTON_RED: u32 = 1 << 22;
    /// The blue button of the CD32 pad.
    pub const BUTTON_BLUE: u32 = 1 << 23;
    /// The Play button of the CD32 pad.
    pub const BUTTON_PLAY: u32 = 1 << 17;
}

impl Joystick {
    /// From the bits of `ReadJoyPort` of lowlevel.library: only joystick and pad, not the mouse.
    #[must_use]
    pub const fn from_port(bits: u32) -> Self {
        use port::{
            BUTTON_BLUE, BUTTON_PLAY, BUTTON_RED, JOY_DOWN, JOY_LEFT, JOY_RIGHT, JOY_UP,
            TYPE_GAME_CONTROLLER, TYPE_JOYSTICK, TYPE_MASK,
        };
        let kind = bits & TYPE_MASK;
        if kind != TYPE_GAME_CONTROLLER && kind != TYPE_JOYSTICK {
            return Self::NONE;
        }
        Self {
            left: bits & JOY_LEFT != 0,
            right: bits & JOY_RIGHT != 0,
            up: bits & JOY_UP != 0,
            down: bits & JOY_DOWN != 0,
            fire: bits & BUTTON_RED != 0,
            blue: bits & BUTTON_BLUE != 0,
            play: kind == TYPE_GAME_CONTROLLER && bits & BUTTON_PLAY != 0,
        }
    }

    /// From the registers, without lowlevel.library: `JOY1DAT` and the /FIR1 bit of CIA-A port A,
    /// low when fire is pressed, and `POTGOR`, whose bit 14 is pin 9 of the port, low when the second
    /// button is: the blue one of a CD32 pad too, which answers as a joystick until it is asked for
    /// its other buttons.
    #[must_use]
    pub const fn from_registers(joy1dat: u16, ciaa_pra: u8, potgor: u16) -> Self {
        let right = joy1dat & 1 << 1 != 0;
        let left = joy1dat & 1 << 9 != 0;
        let x1 = joy1dat & 1 << 1 != 0;
        let y1 = joy1dat & 1 << 9 != 0;
        let x0 = joy1dat & 1 != 0;
        let y0 = joy1dat & 1 << 8 != 0;
        Self {
            left,
            right,
            up: y1 ^ y0,
            down: x1 ^ x0,
            fire: ciaa_pra & 1 << 7 == 0,
            blue: potgor & 1 << 14 == 0,
            play: false,
        }
    }

    /// What is down here and, if `also`, in `other` too; if not, what is down here only.
    #[must_use]
    pub const fn and(self, other: Self, also: bool) -> Self {
        Self {
            left: self.left && other.left == also,
            right: self.right && other.right == also,
            up: self.up && other.up == also,
            down: self.down && other.down == also,
            fire: self.fire && other.fire == also,
            blue: self.blue && other.blue == also,
            play: self.play && other.play == also,
        }
    }

    /// No controller.
    pub const NONE: Self =
        Self { left: false, right: false, up: false, down: false, fire: false, blue: false, play: false };
}

/// The CD32 pad's own buttons, which come one at a time from a register in the pad ([`REPORT`]).
///
/// To ask for them the game drives the pin of the fire button. On an ordinary joystick that says
/// nothing, so with no pad in the port it asks only once in [`Pad::RARELY`] loops; and never while
/// fire is down, when a joystick holds that same pin to the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    wait: u8,
    play: bool,
}

/// How many bits the pad is asked for: blue, red, yellow, green, the two shoulder buttons and Play,
/// low when pressed; then one high and one low, by which a pad is told from anything else.
pub const REPORT: usize = 9;

impl Pad {
    /// The loops between two questions with no pad in the port: about a second.
    const RARELY: u8 = 50;
    /// And with one: a question takes about a tenth of a millisecond.
    const OFTEN: u8 = 2;

    /// `now` as the system read it, while a card is open: what is down there is still down when the game
    /// asks again, and is not pressed anew.
    pub const fn seen(&mut self, now: Joystick) -> Joystick {
        *self = Self { wait: 0, play: now.play };
        now
    }

    /// `now` with the Play button, if there is a pad; `ask` reads the [`REPORT`], the first bit lowest.
    pub fn read(&mut self, now: Joystick, ask: impl FnOnce() -> u16) -> Joystick {
        if self.wait > 0 {
            self.wait -= 1;
        } else if !now.fire {
            let report = ask();
            let there = report >> 7 & 0b11 == 0b01;
            self.play = there && report & 1 << 6 == 0;
            self.wait = if there { Self::OFTEN } else { Self::RARELY };
        }
        Joystick { play: self.play, ..now }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every key of the table, on the Amiga, does its action: a key or an action added there and not
    /// here fails.
    #[test]
    fn every_key_of_the_amiga_does_what_the_table_says() {
        use crate::question::{Card, Question, Step};
        use hirahira_controls::Scope;

        let buttons = |code: u16| {
            let mut controls = Controls::default();
            controls.key(code);
            controls.buttons(Joystick::NONE)
        };
        let mut done = 0;
        for action in Action::ALL {
            for way in ways(Platform::Amiga, action) {
                for (place, key) in way.iter().enumerate() {
                    let code = u16::from(key.amiga());
                    let side = if place == 0 { -1 } else { 1 };
                    let one = Buttons::NONE;
                    match action {
                        Action::Move => assert_eq!(
                            buttons(code),
                            one.with(if place == 0 { Buttons::LEFT } else { Buttons::RIGHT })
                        ),
                        Action::RotateClockwise => {
                            assert_eq!(buttons(code), one.with(Buttons::ROTATE_CLOCKWISE));
                        }
                        Action::RotateCounterClockwise => {
                            assert_eq!(buttons(code), one.with(Buttons::ROTATE_COUNTER_CLOCKWISE));
                        }
                        Action::SoftDrop => assert_eq!(buttons(code), one.with(Buttons::SOFT_DROP)),
                        Action::QuitAtOnce => panic!("the Amiga asks before leaving a game"),
                        Action::Pause => {
                            let mut question = Question::default();
                            assert_eq!(question.key(code), Step::Shown);
                            assert_eq!(question.card(), Some(Card::Pause));
                            assert_eq!(question.key(code), Step::Resumed);
                        }
                        Action::ChooseRow => assert_eq!(choice(code), Some(Choice::Down(side))),
                        Action::ChangeValue => assert_eq!(choice(code), Some(Choice::Across(side))),
                        Action::Confirm => assert_eq!(choice(code), Some(Choice::Confirm)),
                        Action::Back => assert_eq!(choice(code), Some(Choice::Back)),
                        Action::Yes | Action::No => {
                            let mut question = Question::default();
                            question.key(crate::question::KEY);
                            let step = if action == Action::Yes { Step::Quit } else { Step::Resumed };
                            assert_eq!(question.key(code), step);
                        }
                        Action::Quit => {
                            assert_eq!(choice(code), Some(Choice::Quit));
                            assert_eq!(Question::default().key(code), Step::Shown);
                        }
                        // The game's loop compares these two with the code (`World::read_keys`).
                        Action::Sound => {
                            assert_eq!(
                                (choice(code), code),
                                (Some(Choice::Sound), super::code(Action::Sound))
                            );
                        }
                        Action::Service => assert_eq!(code, crate::debug::KEY),
                        Action::OpenMenu => {
                            let mut question = Question::default();
                            assert_eq!(question.key(code), Step::Shown);
                            assert_eq!(question.card(), Some(Card::Menu));
                        }
                    }
                    // During a game a key that is not the game's does nothing to the pair.
                    if action.scope() == Scope::Everywhere {
                        assert_eq!(buttons(code), one, "{key:?}");
                    }
                    done += 1;
                }
            }
        }
        assert!(done > 20);
        assert_eq!(choice(u16::from(hirahira_controls::Key::Y.amiga())), None);
        assert_eq!(choice(RELEASE | 0x45), None, "a release is not a key pressed");
    }

    #[test]
    fn d_is_left_to_the_debug_layer_and_a_moves_nothing() {
        let mut controls = Controls::default();
        controls.key(0x22);
        controls.key(0x20);
        assert_eq!(controls, Controls::default());
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn the_raw_codes_are_the_amiga_keyboards() {
        let mask = |codes: &[u8]| codes.iter().fold(0, |mask, code| mask | 1_u128 << code);
        assert_eq!(LEFT, mask(&[0x4F]));
        assert_eq!(RIGHT, mask(&[0x4E]));
        assert_eq!(CLOCKWISE, mask(&[0x4C, 0x32]));
        assert_eq!(COUNTER_CLOCKWISE, mask(&[0x31]));
        assert_eq!(DROP, mask(&[0x4D, 0x21]));
        assert_eq!([crate::question::KEY, crate::debug::KEY, code(Action::Sound)], [0x10, 0x22, 0x37]);
    }

    #[test]
    fn frames_follow_the_clock() {
        let mut frames = Frames::default();
        assert_eq!(frames.passed(1000, 100), 1);
        // On time, a little early and a little late: one frame.
        assert_eq!(frames.passed(1100, 100), 1);
        assert_eq!(frames.passed(1197, 100), 1);
        assert_eq!(frames.passed(1300, 100), 1);
        // Two frames, even with an estimated period a little short.
        assert_eq!(frames.passed(1504, 100), 2);
        // A long pause counts at most three.
        assert_eq!(frames.passed(5000, 100), Frames::MAX);
        // The EClock wrapping from 0xFFFF_FFFF to zero.
        let mut frames = Frames::default();
        frames.passed(u32::MAX - 49, 100);
        assert_eq!(frames.passed(150, 100), 2);
    }

    #[test]
    fn six_ticks_go_in_every_five_frames() {
        let mut pace = Pace::default();
        let ticks: Vec<u8> = (0..10).map(|_| pace.ticks()).collect();
        assert_eq!(ticks, [1, 1, 1, 1, 2, 1, 1, 1, 1, 2]);
        assert_eq!(ticks.iter().map(|&t| u32::from(t)).sum::<u32>(), 12);
    }

    #[test]
    fn arrows_and_letters_press_the_buttons_until_released() {
        let mut controls = Controls::default();
        controls.key(0x4F);
        controls.key(0x31);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::LEFT.with(Buttons::ROTATE_COUNTER_CLOCKWISE));
        controls.key(0x4F | 0x80);
        controls.key(0x31 | 0x80);
        controls.key(0x32);
        controls.key(0x21);
        controls.key(0x4E);
        assert_eq!(
            controls.buttons(Joystick::NONE),
            Buttons::RIGHT.with(Buttons::ROTATE_CLOCKWISE).with(Buttons::SOFT_DROP)
        );
        controls.release_all();
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn up_and_x_rotate_clockwise_z_anticlockwise_and_w_and_q_do_not_rotate() {
        let rotation = |code: u16| {
            let mut controls = Controls::default();
            controls.key(code);
            controls.buttons(Joystick::NONE)
        };
        assert_eq!(rotation(0x4C), Buttons::ROTATE_CLOCKWISE);
        assert_eq!(rotation(0x32), Buttons::ROTATE_CLOCKWISE);
        assert_eq!(rotation(0x31), Buttons::ROTATE_COUNTER_CLOCKWISE);
        assert_eq!(rotation(0x11), Buttons::NONE, "W");
        assert_eq!(rotation(0x10), Buttons::NONE, "Q");
    }

    #[test]
    fn two_keys_for_the_same_button_release_together() {
        let mut controls = Controls::default();
        controls.key(0x4D);
        controls.key(0x21);
        controls.key(0x4D | 0x80);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::SOFT_DROP);
        controls.key(0x21 | 0x80);
        controls.key(0x21 | 0x80);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn a_key_held_until_it_repeats_is_released_by_one_release() {
        let mut controls = Controls::default();
        // ↓ held: auto-repeat sends more presses, then a single release.
        for _ in 0..5 {
            controls.key(0x4D);
        }
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::SOFT_DROP);
        controls.key(0x4D | 0x80);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn the_other_keys_do_nothing() {
        let mut controls = Controls::default();
        controls.key(0x40);
        controls.key(0x1FF);
        controls.key(0x45);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn the_joystick_moves_drops_and_fire_turns_clockwise() {
        let stick = Joystick::from_port(3 << 28 | 1 << 1 | 1 << 2 | 1 << 22);
        assert_eq!(
            Controls::default().buttons(stick),
            Buttons::LEFT.with(Buttons::ROTATE_CLOCKWISE).with(Buttons::SOFT_DROP)
        );
        let pad = Joystick::from_port(1 << 28 | 1 | 1 << 3 | 1 << 23);
        assert_eq!(
            Controls::default().buttons(pad),
            Buttons::RIGHT.with(Buttons::ROTATE_CLOCKWISE).with(Buttons::ROTATE_COUNTER_CLOCKWISE)
        );
    }

    #[test]
    fn play_is_the_seventh_bit_of_a_pad_and_of_nothing_else() {
        let read = |report| Pad::default().read(Joystick::NONE, || report).play;
        assert!(read(0b0_1011_1111));
        assert!(!read(0b0_1111_1111), "nothing pressed");
        assert!(!read(0b0_1100_0000), "every other button");
        // A joystick keeps its pin high, or low with the second button down.
        assert!(!read(0b1_1111_1111));
        assert!(!read(0));
        assert!(Joystick::from_port(1 << 28 | 1 << 17).play);
        assert!(!Joystick::from_port(3 << 28 | 1 << 17).play);
    }

    #[test]
    fn a_joystick_is_asked_rarely_and_never_while_fire_is_down() {
        let fire = Joystick { fire: true, ..Joystick::NONE };
        let asked = |pad: &mut Pad, now, report| {
            let mut asked = false;
            let read = pad.read(now, || {
                asked = true;
                report
            });
            (asked, read.play)
        };
        let mut pad = Pad::default();
        assert!((0..200).all(|_| !asked(&mut pad, fire, 0x1FF).0));
        assert_eq!((0..510).filter(|_| asked(&mut pad, Joystick::NONE, 0x1FF).0).count(), 10);
        // A pad is asked one loop in three, and red pressed over Play does not let go of it.
        let mut pad = Pad::default();
        assert_eq!(asked(&mut pad, Joystick::NONE, 0xBF), (true, true));
        assert!((0..9).all(|_| asked(&mut pad, fire, 0xFF) == (false, true)));
        assert_eq!(asked(&mut pad, Joystick::NONE, 0xFF), (true, false));
        assert_eq!((0..9).filter(|_| asked(&mut pad, Joystick::NONE, 0xFF).0).count(), 3);
        // Closed from the system's reading, the game asks at once.
        pad.seen(Joystick { play: true, ..Joystick::NONE });
        assert_eq!(asked(&mut pad, fire, 0xFF), (false, true));
        assert_eq!(asked(&mut pad, Joystick::NONE, 0xFF), (true, false));
    }

    #[test]
    fn a_mouse_or_an_empty_port_is_not_a_joystick() {
        assert_eq!(Joystick::from_port(2 << 28 | 0xFF), Joystick::NONE);
        assert_eq!(Joystick::from_port(0x00FF_FFFF), Joystick::NONE);
    }

    #[test]
    fn the_registers_give_directions_and_fire() {
        // Right: bit 1; left: bit 9; down: bit 1 xor bit 0; up: bit 9 xor bit 8.
        let only = |bits| Controls::default().buttons(Joystick::from_registers(bits, 0xFF, 0xFFFF));
        assert_eq!(only(0b11), Buttons::RIGHT);
        assert_eq!(only(0b11 << 8), Buttons::LEFT);
        assert_eq!(only(0b01), Buttons::SOFT_DROP);
        assert_eq!(only(0b01 << 8), Buttons::ROTATE_CLOCKWISE);
        assert!(Joystick::from_registers(0, 0x7F, 0xFFFF).fire);
        assert_eq!(Joystick::from_registers(0, 0xFF, 0xFFFF), Joystick::NONE);
        let blue = Joystick::from_registers(0, 0xFF, 0xBFFF);
        assert_eq!(blue, Joystick { blue: true, ..Joystick::NONE });
    }
}
