//! Telemetry for whoever works on the game: when each phase of the start and of the play happens,
//! and the memory in use then. It is off unless asked for, with `HIRAHIRA_TELEMETRY=1` in the
//! environment on the desktop and `?telemetry` in the page's address in the browser, and it goes
//! nowhere but to the terminal or to the browser's console: it has nothing to do with the anonymous
//! statistics (ADR 0034).
//!
//! Every version of the game writes the same lines, `HH <milliseconds> <phase> [key=value ...]`.
//! Here the milliseconds are counted from the start of the program on the desktop, and from when
//! the page was asked for in the browser; memory is in bytes.

use core::fmt::{Display, Write as _};
use core::time::Duration;
use std::sync::OnceLock;

use crate::platform::{self, Instant};

/// How much play each line about the frames tells.
const SPAN: Duration = Duration::from_secs(10);
/// A frame that took longer than this was late, even on a screen at 60 Hz.
const LATE: Duration = Duration::from_millis(25);

/// When the program started, if the telemetry is on.
static STARTED: OnceLock<Option<Instant>> = OnceLock::new();

/// The program starts: this asks once whether the telemetry is on.
pub(crate) fn start() {
    let _ = STARTED.set(platform::telemetry_wanted().then(Instant::now));
    mark("start", &[]);
}

/// The telemetry is on.
pub(crate) fn is_on() -> bool {
    matches!(STARTED.get(), Some(Some(_)))
}

/// `phase` happens now: writes its line, with `values` and the memory in use. Without telemetry it
/// does nothing.
pub(crate) fn mark(phase: &str, values: &[(&str, &dyn Display)]) {
    if let Some(Some(started)) = STARTED.get() {
        let milliseconds = platform::telemetry_clock(*started).as_millis();
        platform::telemetry_write(&line(milliseconds, phase, values));
    }
}

/// A line of the telemetry, without the memory.
fn line(milliseconds: u128, phase: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut line = format!("HH {milliseconds} {phase}");
    for (key, value) in values {
        // Writing in a string cannot fail.
        let _ = write!(line, " {key}={value}");
    }
    line
}

/// The first picture drawn, and the frames of the game in play, told every ten seconds of it.
#[derive(Debug, Default)]
pub(crate) struct Pace {
    played: Duration,
    frames: u32,
    late: u32,
    worst: Duration,
    /// The first picture has been told.
    shown: bool,
}

impl Pace {
    /// A picture has been drawn: the first one has its line.
    pub(crate) fn picture(&mut self) {
        if !core::mem::replace(&mut self.shown, true) {
            mark("picture", &[("gpu", &hirahira_render::gpu_bytes())]);
        }
    }

    /// A frame drawn `elapsed` after the previous one: when it completes a span, the span's.
    fn add(&mut self, elapsed: Duration) -> Option<Self> {
        self.played += elapsed;
        self.frames += 1;
        self.late += u32::from(elapsed > LATE);
        self.worst = self.worst.max(elapsed);
        let next = Self { shown: self.shown, ..Self::default() };
        (self.played >= SPAN).then(|| core::mem::replace(self, next))
    }

    /// The same, writing the line of a completed span.
    pub(crate) fn frame(&mut self, elapsed: Duration) {
        if !is_on() {
            return;
        }
        if let Some(span) = self.add(elapsed) {
            let fps = f64::from(span.frames) / span.played.as_secs_f64();
            let worst = span.worst.as_secs_f64() * 1000.0;
            mark(
                "frames",
                &[
                    ("fps", &format_args!("{fps:.1}")),
                    ("late", &span.late),
                    ("worst_ms", &format_args!("{worst:.1}")),
                    ("gpu", &hirahira_render::gpu_bytes()),
                ],
            );
        }
    }
}

/// What the keys can change, told when it changes: so a test can press a key and see what it did.
#[allow(clippy::struct_excessive_bools, reason = "each one is a line of its own")]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct State {
    /// The buttons held with the keys, as a list of names.
    pub(crate) held: String,
    pub(crate) paused: bool,
    pub(crate) sound: bool,
    pub(crate) menu: bool,
    pub(crate) scores: bool,
    pub(crate) question: bool,
    /// The row or the answer the marker is on, and the choices of the menu.
    pub(crate) chosen: String,
    pub(crate) settings: String,
}

impl State {
    /// The lines that tell what `now` changes: a phase, its key and the value.
    fn changes(&self, now: &Self) -> Vec<(&'static str, &'static str, String)> {
        let yes = |value: bool| value.to_string();
        let all = |state: &Self| {
            [
                ("buttons", "held", state.held.clone()),
                ("pause", "on", yes(state.paused)),
                ("sound", "on", yes(state.sound)),
                ("menu", "open", yes(state.menu)),
                ("scores", "open", yes(state.scores)),
                ("question", "open", yes(state.question)),
                ("marker", "on", state.chosen.clone()),
                ("settings", "are", state.settings.clone()),
            ]
        };
        all(now)
            .into_iter()
            .zip(all(self))
            .filter(|(now, before)| now != before)
            .map(|(now, _)| now)
            .collect()
    }

    /// Tells what has changed since the last time, and remembers it.
    pub(crate) fn tell(&mut self, now: Self) {
        for (phase, key, value) in self.changes(&now) {
            // A line is made of words without spaces.
            mark(phase, &[(key, &value.replace(' ', ""))]);
        }
        *self = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_says_when_what_and_the_values() {
        assert_eq!(line(12, "start", &[]), "HH 12 start");
        assert_eq!(
            line(840, "painting", &[("bytes", &5), ("season", &"spring")]),
            "HH 840 painting bytes=5 season=spring"
        );
    }

    #[test]
    fn the_pace_tells_a_span_and_starts_again() {
        let mut pace = Pace::default();
        for _ in 0..99 {
            assert!(pace.add(Duration::from_millis(20)).is_none());
        }
        assert!(pace.add(Duration::from_millis(500)).is_none());
        let span = pace.add(Duration::from_secs(8)).expect("ten seconds have passed");
        assert_eq!((span.frames, span.late, span.worst), (101, 2, Duration::from_secs(8)));
        assert_eq!((pace.frames, pace.played), (0, Duration::ZERO));
    }

    #[test]
    fn a_change_is_told_once_and_by_itself() {
        let mut state = State::default();
        let now = State { paused: true, held: "left".to_owned(), ..State::default() };
        assert_eq!(
            state.changes(&now),
            [("buttons", "held", "left".to_owned()), ("pause", "on", "true".to_owned())]
        );
        state.tell(now.clone());
        assert!(state.changes(&now).is_empty());
    }

    #[test]
    fn nothing_is_told_unless_asked_for() {
        assert!(!is_on());
        mark("nothing", &[]);
    }
}
