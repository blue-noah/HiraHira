//! The sounds (ADR 0031): the desktop's music, effects and ambience, played by Paula from
//! `sounds.hha`, whose format the exporter describes (`crates/hirahira_assets/src/amiga/sounds.rs`).
//!
//! The [`Engine`] moves on once per field ([`Engine::advance`], from the game's loop, in
//! `paula.rs`) and says what the vertical blank writes into Paula's registers
//! ([`Engine::registers`], [`Out`]): no mixing on the processor, only a few
//! multiplications per channel. It is the desktop's composer note for note (the same xorshift,
//! the same beats, chords and melody) with looped instruments in place of the synthesiser's voices:
//! each note is a loop of Chip RAM played at a period, its envelope, glides, vibrato and trills
//! the volume and period written each field.
//!
//! **The channels.** 0 (left) and 1 (right) take turns with the chords, so that one fades while
//! the next rises, as on the desktop; 2 (right) plays the melody; 3 (left) the effects. An effect
//! or a sound of the ambience takes channel 3, or the melody's, or the pad that is fading, the
//! quietest of those it may take: an effect takes any of them, the ambience only those that are
//! silent or play the ambience. The music takes its channels back when it needs them.
//!
//! **Starting a note.** Paula restarts a channel only if its DMA has been off for a while: a note
//! starts with the channel's DMA off and its sample, length and period written, and the next field
//! turns the DMA back on. Every note therefore sounds one field, 20 ms, after its cue.

use hirahira_core::Event;
use hirahira_garden::Sound;

/// Paula's clock on a PAL machine, in hertz: a period of `p` plays `PAULA / p` samples a second.
pub const PAULA: u32 = 3_546_895;
/// The shortest period Paula plays with DMA.
pub const SHORTEST: u32 = 124;
/// The bytes before the instruments.
const HEAD: usize = 16;
/// The bytes of an instrument.
const INSTRUMENT: usize = 34;
/// The bytes of a tone.
const TONE: usize = 16;
/// The bytes of a season.
const SEASON: usize = 68 + 4 * CUES as usize + 8;
/// The cues of a season.
const CUES: u8 = 16;
/// The fields of a pitch glide that an instrument tells one by one.
const BENDS: u32 = 6;
/// The program of the season change, and that of the first link of a chain.
const SEASON_CUE: u8 = 5;
/// The record of the loader's theme, after the four seasons (ADR 0036).
pub const THEME: u8 = 4;
const BLOOM: u8 = 6;
/// The fields in which the chords and the ambience fade at a season change: 2 seconds.
const FADE: u32 = 100;
/// A beat, in hundredths of a beat per minute times fields: 60 seconds, 50 fields, 100.
const BEAT: i32 = 300_000;
/// Below this level, in 1/256 of Paula's volume, a note that fades has ended: below volume 1,
/// where Paula would read its loop from Chip RAM to play it at volume 0.
#[cfg_attr(target_arch = "m68k", allow(dead_code, reason = "hirahira_notes in audio.s has it on the Amiga"))]
const SILENT: u32 = 256;
/// The most tones waiting for their delay.
const WAITING: usize = 12;
/// The most bursts of ambience in a field.
const BURSTS: u32 = 4;

/// Who plays a note: what it may take a channel from.
const AMBIENCE: u8 = 1;
const MUSIC: u8 = 2;
const EFFECT: u8 = 3;

/// A sine in 32 steps, out of 127.
const SINE: [i8; 32] = [
    0, 25, 49, 71, 90, 106, 117, 125, 127, 125, 117, 106, 90, 71, 49, 25, 0, -25, -49, -71, -90, -106, -117,
    -125, -127, -125, -117, -106, -90, -71, -49, -25,
];

/// The frequency of MIDI notes 120 to 131, in 1/16 Hz: lower octaves are these halved.
const OCTAVE: [u32; 12] = [
    133_952, 141_915, 150_356, 159_297, 168_768, 178_806, 189_437, 200_700, 212_635, 225_280, 238_675,
    252_867,
];

/// The frequency of MIDI note `note`, from 0 to 131, in 1/16 Hz.
#[must_use]
#[optimize(size)]
pub const fn frequency(note: u32) -> u32 {
    let octave = if note < 120 { note / 12 } else { 10 };
    OCTAVE[(note % 12) as usize] >> (10 - octave)
}

/// What the game asks of the sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// The cue of program `n` of the season ([`command`]).
    Cue(u8),
    /// The season changes to the one of sound `n`, 0 spring to 3 winter: the chords and the
    /// ambience fade, the music starts again in the new key and the change has its own sound.
    Season(u8),
    /// The volume, in quarters: 4 normal, 1 while paused, 0 off.
    Master(u8),
    /// The season change begins on the screen (false) or is over (true): the ambience waits for
    /// its end, while the change has its own sound. On the stock A1200 with AROS its notes in the
    /// change made the sprites' chains late.
    Calm(bool),
    /// The game appears after the loader: at the theme's next chord the music of season `n` takes
    /// over, and the wind fades.
    Begin(u8),
}

impl Command {
    /// The command in a byte, for the ring between the game and the interrupt.
    #[must_use]
    #[optimize(size)]
    pub const fn byte(self) -> u8 {
        match self {
            Self::Cue(program) => program & 0x3F,
            Self::Season(season) => 0x40 | (season & 3),
            Self::Begin(season) => 0x44 | (season & 3),
            Self::Master(level) => 0x80 | (level & 7),
            Self::Calm(calm) => 0xC0 | calm as u8,
        }
    }

    /// The command of byte `byte`.
    #[must_use]
    #[optimize(size)]
    pub const fn from_byte(byte: u8) -> Self {
        match byte & 0xC0 {
            0x40 if byte & 4 == 0 => Self::Season(byte & 3),
            0x40 => Self::Begin(byte & 3),
            0x80 => Self::Master(byte & 7),
            0xC0 => Self::Calm(byte & 1 != 0),
            _ => Self::Cue(byte),
        }
    }
}

/// The number of sound `sound` in the file: spring 0 to winter 3.
#[must_use]
#[optimize(size)]
pub const fn season(sound: Sound) -> u8 {
    match sound {
        Sound::Spring => 0,
        Sound::Summer => 1,
        Sound::Autumn => 2,
        Sound::Winter => 3,
    }
}

/// The command for event `event` of the core, as the desktop's `Cue::from_event`; `sound` is the
/// season's after the event.
#[must_use]
#[optimize(size)]
pub const fn command(event: Event, sound: Sound) -> Option<Command> {
    let program = match event {
        Event::PairShifted => 0,
        Event::PairRotated => 1,
        Event::PairLocked => 2,
        Event::FrostDropped { .. } => 3,
        Event::SeasonOver => 4,
        Event::Cleared { chain, .. } => {
            BLOOM - 1
                + if chain < 1 {
                    1
                } else if chain > 8 {
                    8
                } else {
                    chain
                }
        }
        Event::SeasonChanged => return Some(Command::Season(season(sound))),
        Event::RareBorn => CUES - 2,
        Event::RareGathered { .. } => CUES - 1,
        Event::PairSpawned | Event::SpeedIncreased | Event::ChainEnded { .. } => return None,
    };
    Some(Command::Cue(program))
}

/// `sounds.hha` unpacked: instruments, seasons, programs and samples.
#[derive(Clone, Copy, Debug)]
pub struct Bank<'a> {
    bytes: &'a [u8],
}

impl<'a> Bank<'a> {
    /// The bank in `bytes`, if it is one of this version with its samples whole.
    #[must_use]
    #[optimize(size)]
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        let bank = Self { bytes };
        let end = bank.long(8).checked_add(bank.long(12))?;
        (bytes.get(..6)? == b"HHAU\0\x03" && end as usize <= bytes.len() && bank.word(6) > 0).then_some(bank)
    }

    #[optimize(size)]
    #[inline(never)]
    fn byte(&self, at: usize) -> u32 {
        self.bytes.get(at).map_or(0, |&byte| u32::from(byte))
    }

    #[optimize(size)]
    #[inline(never)]
    fn word(&self, at: usize) -> u32 {
        self.bytes.get(at..at + 2).map_or(0, |word| u32::from(word[0]) << 8 | u32::from(word[1]))
    }

    #[optimize(size)]
    #[inline(never)]
    fn long(&self, at: usize) -> u32 {
        self.bytes.get(at..at + 4).map_or(0, |long| u32::from_be_bytes([long[0], long[1], long[2], long[3]]))
    }

    #[optimize(size)]
    fn signed(&self, at: usize) -> i32 {
        i32::from(self.bytes.get(at).map_or(0, |&byte| byte.cast_signed()))
    }

    /// Where the samples start.
    #[must_use]
    #[optimize(size)]
    pub fn samples(&self) -> u32 {
        self.long(8)
    }

    /// Where the record of season `season` starts: 0 to 3, or [`THEME`].
    #[optimize(size)]
    fn season(&self, season: u8) -> usize {
        HEAD + INSTRUMENT * self.word(6) as usize + SEASON * usize::from(season.min(THEME))
    }

    /// Where program `program` of season `season` starts.
    #[optimize(size)]
    fn program(&self, season: u8, program: u8) -> usize {
        self.long(self.season(season) + 68 + 4 * usize::from(program.min(CUES - 1))) as usize
    }

    /// The tone at `at`.
    #[optimize(size)]
    fn tone(&self, at: usize) -> Tone {
        Tone {
            instrument: self.byte(at) as usize,
            delay: self.byte(at + 1),
            attack: self.byte(at + 2),
            volume: self.word(at + 4),
            hold: self.word(at + 6),
            decay: self.word(at + 8),
            frequency: self.long(at + 12),
        }
    }
}

/// A tone of the file: an instrument with its envelope, at a frequency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tone {
    instrument: usize,
    /// Fields from the cue.
    delay: u32,
    /// Fields of the attack: 0 at once.
    attack: u32,
    /// Paula's volume at the peak, in 1/256.
    volume: u32,
    /// Fields at the peak.
    hold: u32,
    /// What the level is multiplied by at each field of the decay, in 1/65 536.
    decay: u32,
    /// In 1/16 Hz.
    frequency: u32,
}

/// The desktop's composer, beat by beat: the chords every few beats and a melody wandering over
/// the degrees of the key, from the same xorshift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    random: u32,
    beat: u32,
    /// Until the next beat, in hundredths of a beat per minute times fields.
    until: i32,
    degree: i32,
}

impl Score {
    /// The composer of seed `seed`, as the desktop's.
    #[must_use]
    #[optimize(size)]
    pub const fn new(seed: u32) -> Self {
        Self { random: seed | 1, beat: 0, until: 0, degree: 0 }
    }

    /// From the first beat, with the melody in the middle of its range.
    #[optimize(size)]
    fn restart(&mut self, low: i32, high: i32) {
        self.beat = 0;
        self.until = 0;
        self.degree = i32::midpoint(low, high);
    }

    /// A field at `tempo` hundredths of a beat per minute: on a beat, the chord to strike, by its
    /// place in the progression, and the degree of a melody note.
    #[allow(clippy::cast_possible_wrap, reason = "small numbers")]
    #[optimize(size)]
    pub fn field(
        &mut self,
        tempo: u32,
        per_chord: u32,
        chance: u32,
        range: (i32, i32),
    ) -> (Option<u32>, Option<i32>) {
        self.until -= tempo as i32;
        if self.until > 0 {
            return (None, None);
        }
        self.until += BEAT;
        let per_chord = per_chord.max(1);
        let chord = self.beat.is_multiple_of(per_chord).then_some(self.beat / per_chord % 4);
        let melody = (self.next() % 256 < chance).then(|| {
            let step = (self.next() % 5) as i32 - 2;
            self.degree = (self.degree + step).clamp(range.0, range.1);
            // The desktop draws the pan here.
            self.next();
            self.degree
        });
        self.beat = self.beat.wrapping_add(1);
        (chord, melody)
    }

    #[optimize(size)]
    const fn next(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}

/// What to write into Paula's registers at a field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Out {
    /// The channels whose DMA goes off, before the rest.
    pub off: u16,
    /// The channels whose DMA goes on, after the rest.
    pub on: u16,
    /// The registers of each channel.
    pub channels: [Registers; 4],
}

/// The registers of a channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    /// With its DMA going off, where its sample starts in the bank and its words: none if 0.
    pub start: u32,
    pub words: u16,
    /// The period: none if 0.
    pub period: u16,
    /// The volume, 0 to 64.
    pub volume: u16,
}

/// What a note is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Stage {
    Decay,
    Attack,
    Hold,
    Release,
}

/// Where a note's DMA is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Dma {
    /// Off.
    Off,
    /// Struck: this field the DMA goes off and the sample is written.
    Struck,
    /// The next field: the DMA goes on.
    Starting,
    /// On.
    On,
}

/// A note on a channel. Its layout is fixed: on the Amiga `hirahira_notes` (`audio.s`) moves the
/// four notes on, with the offsets of [`tests::a_note_is_laid_out_for_the_assembler`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, align(4))]
struct Note {
    /// The level, in 1/256 of Paula's volume; the peak; the change per field of the attack or of
    /// the release; the fields left of the attack or the hold, and those of the hold; the decay per
    /// field in 1/65 536.
    level: u32,
    peak: u32,
    step: u32,
    count: u32,
    hold: u32,
    decay: u32,
    /// Fields since it started sounding.
    age: u32,
    /// Where the instrument is in the bank.
    instrument: u32,
    /// The period of the note at the loop's length, and the one after the glide; the shortest
    /// period the note may have before the glide, so that through it the period stays in reach.
    period: u32,
    steady: u32,
    floor: u32,
    /// Vibrato and tremolo: depth and step per field, in 1/65 536, and phase, in 1/65 536 of a
    /// cycle.
    vibrato: [u32; 3],
    tremolo: [u32; 3],
    /// Its loop: where it starts in the bank and its words.
    start: u32,
    words: u16,
    /// The period and the volume of the last field, for Paula.
    out: [u16; 2],
    /// Who plays it; 0 once it has ended.
    priority: u8,
    stage: Stage,
    dma: Dma,
}

const SILENCE: Note = Note {
    priority: 0,
    stage: Stage::Decay,
    dma: Dma::Off,
    level: 0,
    peak: 0,
    step: 0,
    count: 0,
    hold: 0,
    decay: 0,
    age: 0,
    instrument: 0,
    period: 0,
    steady: 0,
    floor: 0,
    vibrato: [0; 3],
    tremolo: [0; 3],
    start: 0,
    words: 0,
    out: [0; 2],
};

/// The ambience of a season, burst by burst; at its end it starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tape {
    start: usize,
    end: usize,
    at: usize,
    /// Fields until the next burst.
    wait: u32,
}

/// The music, the effects and the ambience, field by field. The notes and `changed` come first,
/// at fixed places: `audio.s` reads them at the vertical blank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Engine {
    notes: [Note; 4],
    /// Something to write into Paula at the next vertical blank: a note has a new period or
    /// volume, has been struck, is starting or has ended. Otherwise Paula already plays what the
    /// engine says.
    changed: bool,
    score: Score,
    season: u8,
    /// The channel of the chord that sounds, 0 or 1.
    pad: usize,
    /// The tones waiting for their delay: where, the field they are due at (0 for a free slot),
    /// priority.
    waiting: [(usize, u32, u8); WAITING],
    tape: Tape,
    /// The quarters of the volume taken away: 0 normal, 3 while paused, 4 off.
    quiet: u32,
    /// The season change is on the screen: the ambience waits.
    changing: bool,
    /// The season's music, read once: tempo, beats per chord, chance of a melody note, its range.
    tempo: (u32, u32, u32, (i32, i32)),
    /// The fields gone by, and the first one a tone is due at: 0 if none waits. Only then are the
    /// waiting tones looked at: on the stock A1200 going through them at every field took more
    /// than half of the engine's time.
    clock: u32,
    soonest: u32,
    /// The season whose music takes over at the next chord, plus one: 0 if none ([`Command::Begin`]).
    next: u8,
}

impl Engine {
    /// Silence, with the composer of seed `seed`: [`Engine::start`] starts the music.
    #[must_use]
    #[optimize(size)]
    pub const fn new(seed: u32) -> Self {
        Self {
            notes: [SILENCE; 4],
            changed: false,
            score: Score::new(seed),
            season: 0,
            pad: 0,
            waiting: [(0, 0, 0); WAITING],
            tape: Tape { start: 0, end: 0, at: 0, wait: 0 },
            quiet: 0,
            changing: false,
            tempo: (0, 0, 0, (0, 0)),
            clock: 0,
            soonest: 0,
            next: 0,
        }
    }

    /// Silence, before [`Engine::new`]: all zeros, so that a static of it takes no room in the
    /// executable.
    pub const OFF: Self = Self {
        notes: [SILENCE; 4],
        changed: false,
        score: Score { random: 0, beat: 0, until: 0, degree: 0 },
        season: 0,
        pad: 0,
        waiting: [(0, 0, 0); WAITING],
        tape: Tape { start: 0, end: 0, at: 0, wait: 0 },
        quiet: 0,
        changing: false,
        tempo: (0, 0, 0, (0, 0)),
        clock: 0,
        soonest: 0,
        next: 0,
    };

    /// As [`Engine::new`], in place, for a sound opened again: nothing of the game before is left,
    /// neither its notes nor what it had still to do, but the volume, which has its own command.
    #[optimize(size)]
    pub fn renew(&mut self, seed: u32) {
        *self = Self { quiet: self.quiet, ..Self::new(seed) };
    }

    /// The music and the ambience of season `season` from their start, as when the game starts.
    #[optimize(size)]
    pub fn start(&mut self, bank: &Bank, season: u8) {
        self.season = season.min(THEME);
        let record = bank.season(self.season);
        let range = (bank.signed(record + 4), bank.signed(record + 5));
        self.tempo = (bank.word(record), bank.byte(record + 2), bank.byte(record + 3), range);
        self.score.restart(range.0, range.1);
        let start = bank.long(record + SEASON - 8) as usize;
        let end = start + bank.long(record + SEASON - 4) as usize;
        self.tape = Tape { start, end, at: start + 2, wait: bank.word(start) };
    }

    /// Carries out `command`; the notes it strikes start at the next [`Engine::field`].
    #[optimize(size)]
    pub fn command(&mut self, bank: &Bank, command: Command) {
        self.changed = true;
        match command {
            Command::Cue(program) => {
                self.program(bank, bank.program(self.season, program), EFFECT);
            }
            Command::Season(season) => {
                self.hand_over(bank, season);
                self.program(bank, bank.program(self.season, SEASON_CUE), EFFECT);
            }
            Command::Begin(season) => self.next = season + 1,
            Command::Master(level) => self.quiet = 4 - u32::from(level.min(4)),
            Command::Calm(calm) => self.changing = !calm,
        }
    }

    /// The chords and the ambience fade, and the music of season `season` starts from its first
    /// beat.
    #[optimize(size)]
    fn hand_over(&mut self, bank: &Bank, season: u8) {
        for (channel, note) in self.notes.iter_mut().enumerate() {
            if (channel < 2 && note.priority == MUSIC) || note.priority == AMBIENCE {
                note.stage = Stage::Release;
                note.step = note.level / FADE + 1;
            }
        }
        for waiting in &mut self.waiting {
            if waiting.2 == AMBIENCE {
                waiting.1 = 0;
            }
        }
        self.next = 0;
        self.start(bank, season);
    }

    /// Plays the program at `at`: the tones without delay at once, the others when their delay
    /// is over. Says where the program ends.
    #[optimize(size)]
    fn program(&mut self, bank: &Bank, at: usize, priority: u8) -> usize {
        let count = bank.word(at) as usize;
        for index in 0..count {
            let tone = at + 2 + TONE * index;
            let delay = bank.byte(tone + 1);
            if delay == 0 {
                self.free(bank, tone, priority);
            } else if let Some(slot) = self.waiting.iter_mut().find(|waiting| waiting.1 == 0) {
                let due = self.clock.wrapping_add(delay);
                *slot = (tone, due, priority);
                if self.soonest == 0 || due < self.soonest {
                    self.soonest = due;
                }
            }
        }
        at + 2 + TONE * count
    }

    /// Strikes the tone at `at` on the channel it may take that sounds the least, if there is one:
    /// that of the effects, the melody's, the pad that is not holding the chord.
    #[optimize(size)]
    fn free(&mut self, bank: &Bank, at: usize, priority: u8) {
        let mut best: Option<(usize, u32)> = None;
        for channel in [3, 2, 1 - self.pad] {
            let note = &self.notes[channel];
            let level = if note.priority == 0 { 0 } else { note.level };
            if note.priority <= priority && best.is_none_or(|(_, quietest)| level < quietest) {
                best = Some((channel, level));
            }
        }
        if let Some((channel, _)) = best {
            let tone = bank.tone(at);
            self.notes[channel] = strike(bank, &tone, tone.frequency, priority);
        }
    }

    /// A field: what to write into Paula's registers. [`Engine::advance`], then [`Engine::registers`].
    #[optimize(size)]
    pub fn field(&mut self, bank: &Bank) -> Out {
        self.advance(bank);
        self.registers()
    }

    /// The music, the effects and the ambience go on by a field: notes strike, the envelopes,
    /// glides, vibratos and tremolos move. What Paula plays changes only at [`Engine::registers`].
    #[optimize(size)]
    #[allow(clippy::cast_possible_wrap, reason = "a tempo of a few hundred thousand")]
    pub fn advance(&mut self, bank: &Bank) {
        // Most fields have no beat, no tone due and no burst: those cases are checked here, and the
        // functions that do the work are called only when there is some.
        let tempo = self.tempo.0 as i32;
        if self.score.until > tempo {
            self.score.until -= tempo;
        } else {
            self.music(bank);
        }
        self.clock = self.clock.wrapping_add(1);
        if self.soonest != 0 && self.clock >= self.soonest {
            self.due(bank);
        }
        if self.tape.wait > 0 {
            self.tape.wait -= 1;
        } else if !self.changing {
            self.ambience(bank);
        }
        if fields(&mut self.notes, bank, 4 - self.quiet) {
            self.changed = true;
        }
    }

    /// The waiting tones due at this field go on, in their order.
    #[optimize(size)]
    #[inline(never)]
    fn due(&mut self, bank: &Bank) {
        self.soonest = 0;
        for index in 0..WAITING {
            let (at, due, priority) = self.waiting[index];
            if due == 0 {
            } else if due <= self.clock {
                self.waiting[index].1 = 0;
                self.free(bank, at, priority);
            } else if self.soonest == 0 || due < self.soonest {
                self.soonest = due;
            }
        }
    }

    /// Whether [`Engine::registers`] has anything new for Paula.
    #[must_use]
    #[cfg_attr(target_arch = "m68k", allow(dead_code, reason = "audio.s reads the flag on the Amiga"))]
    pub const fn changed(&self) -> bool {
        self.changed
    }

    /// What to write into Paula's registers now: a struck note's DMA goes off, with its loop; the
    /// next time it goes on. Cheap, without the bank: for the vertical blank. On the Amiga
    /// `audio.s` does the same and writes Paula.
    #[optimize(size)]
    #[cfg_attr(target_arch = "m68k", allow(dead_code, reason = "audio.s on the Amiga"))]
    pub fn registers(&mut self) -> Out {
        let mut out = Out::default();
        self.changed = false;
        for (channel, note) in self.notes.iter_mut().enumerate() {
            let bit = 1 << channel;
            let registers = &mut out.channels[channel];
            [registers.period, registers.volume] = note.out;
            match note.dma {
                Dma::Struck => {
                    out.off |= bit;
                    (registers.start, registers.words) = (note.start, note.words);
                    registers.period = note.period();
                    registers.volume = 0;
                    note.dma = Dma::Starting;
                    self.changed = true;
                }
                Dma::Starting => {
                    out.on |= bit;
                    note.dma = Dma::On;
                }
                Dma::On if note.priority == 0 => {
                    out.off |= bit;
                    note.dma = Dma::Off;
                }
                Dma::On | Dma::Off => {}
            }
        }
        out
    }

    /// The composer's field: on a beat the chord, on the pad that is not sounding, and the melody.
    #[optimize(size)]
    #[inline(never)]
    fn music(&mut self, bank: &Bank) {
        let (tempo, per_chord, chance, range) = self.tempo;
        let (chord, melody) = self.score.field(tempo, per_chord, chance, range);
        if chord.is_none() && melody.is_none() {
            return;
        }
        if chord.is_some() && self.next > 0 {
            // The theme's chord is the season's first: it starts at the next field.
            self.hand_over(bank, self.next - 1);
            return;
        }
        let record = bank.season(self.season);
        if let Some(bar) = chord {
            self.pad = 1 - self.pad;
            let root = bank.byte(record + 30 + bar as usize);
            self.notes[self.pad] = strike(bank, &bank.tone(record + 36), frequency(root), MUSIC);
        }
        if let Some(degree) = melody {
            let note = bank.byte(record + 6 + usize::try_from(degree).unwrap_or(0));
            self.notes[2] = strike(bank, &bank.tone(record + 52), frequency(note), MUSIC);
        }
    }

    /// The ambience's field: the bursts due.
    #[optimize(size)]
    #[inline(never)]
    fn ambience(&mut self, bank: &Bank) {
        let Tape { start, end, mut at, mut wait } = self.tape;
        if end <= start + 2 {
            return;
        }
        for _ in 0..BURSTS {
            if wait > 0 {
                break;
            }
            at = self.program(bank, at, AMBIENCE);
            if at + 2 > end {
                at = start;
            }
            wait = bank.word(at);
            at += 2;
        }
        self.tape.at = at;
        self.tape.wait = wait.saturating_sub(1);
    }
}

/// A field of the four notes at master volume `master`, in quarters: true if Paula has something
/// new to do, a note with a new period or volume, or one whose DMA goes off or on.
#[cfg(not(target_arch = "m68k"))]
fn fields(notes: &mut [Note; 4], bank: &Bank, master: u32) -> bool {
    let mut changed = false;
    for note in notes {
        let before = note.out;
        note.field(bank, master);
        changed |= note.out != before
            || matches!(note.dma, Dma::Struck | Dma::Starting)
            || (note.dma == Dma::On && note.priority == 0);
    }
    changed
}

/// A field of the four notes at master volume `master`, in quarters: `hirahira_notes`, the same as
/// [`Note::field`] in assembler. On the stock A1200 the code runs from Chip RAM, and the four notes
/// took three quarters of the engine's time; the assembler's loop fits the 68020's 256 bytes of
/// cache, so that only the first note reads its code from Chip RAM.
#[cfg(target_arch = "m68k")]
fn fields(notes: &mut [Note; 4], bank: &Bank, master: u32) -> bool {
    unsafe extern "C" {
        fn hirahira_notes(notes: *mut Note, bank: *const u8, master: u32) -> u32;
    }
    // SAFETY: four notes laid out as the assembler expects (`Note`), and the bank they were struck
    // from, which holds their instruments' glides.
    unsafe { hirahira_notes(notes.as_mut_ptr(), bank.bytes.as_ptr(), master) != 0 }
}

/// The sine of the vibrato and the tremolo, for `hirahira_notes`: already in long words, which
/// `muls.l` reads as they are, aligned to 4 for a single access each.
#[cfg(target_arch = "m68k")]
#[repr(C, align(4))]
struct Longs([i32; 32]);

#[cfg(target_arch = "m68k")]
#[unsafe(no_mangle)]
#[allow(clippy::cast_lossless, reason = "i32::from is not const")]
static HIRAHIRA_SINE: Longs = {
    let mut longs = [0; 32];
    let mut at = 0;
    while at < longs.len() {
        longs[at] = SINE[at] as i32;
        at += 1;
    }
    Longs(longs)
};

/// A note of `tone` at `frequency`, in 1/16 Hz, played by `priority`.
#[optimize(size)]
#[allow(clippy::cast_possible_truncation, reason = "a place in a bank of a few kilobytes")]
fn strike(bank: &Bank, tone: &Tone, frequency: u32, priority: u8) -> Note {
    let instrument = HEAD + INSTRUMENT * tone.instrument;
    let length = bank.word(instrument + 4).max(2);
    let cycles = bank.word(instrument + 8);
    // The period of the longest loop; it doubles with each shorter one.
    let period = (PAULA * cycles / length * 16) / frequency.max(1);
    let bends = instrument + 18;
    let beating = bank.byte(instrument + 7) & 1 != 0;
    let tremolo_rate = bank.word(instrument + 16);
    let attack = tone.attack;
    let mut note = Note {
        priority,
        stage: if attack == 0 { Stage::Hold } else { Stage::Attack },
        dma: Dma::Struck,
        level: if attack == 0 { tone.volume } else { 0 },
        peak: tone.volume,
        step: tone.volume / attack.max(1),
        count: if attack == 0 { tone.hold } else { attack },
        hold: tone.hold,
        decay: tone.decay,
        age: 0,
        instrument: instrument as u32,
        period,
        steady: period * 4_096 / bank.word(bends + 2 * BENDS as usize).max(1),
        floor: bank.word(instrument + 32),
        vibrato: [bank.word(instrument + 10), bank.word(instrument + 12), 0],
        tremolo: [
            bank.word(instrument + 14),
            if beating { (frequency >> 4) * tremolo_rate / 50 } else { tremolo_rate },
            0,
        ],
        start: 0,
        words: 0,
        out: [0; 2],
    };
    (note.start, note.words) = note.fit(bank);
    note
}

impl Note {
    /// The loop of the note: the longest whose period, through the glide, stays within Paula's
    /// reach. Where it starts in the bank and its words. The note's periods become the loop's.
    #[optimize(size)]
    fn fit(&mut self, bank: &Bank) -> (u32, u16) {
        let instrument = self.instrument as usize;
        let mut start = bank.samples() + bank.long(instrument);
        let mut length = bank.word(instrument + 4);
        for _ in 1..bank.byte(instrument + 6).max(1) {
            if self.period >= self.floor {
                break;
            }
            start += length;
            length /= 2;
            self.period *= 2;
            self.steady *= 2;
        }
        (start, u16::try_from(length / 2).unwrap_or(u16::MAX))
    }

    /// The period of the first field.
    #[optimize(size)]
    fn period(&self) -> u16 {
        u16::try_from(self.period.clamp(SHORTEST, 65_535)).unwrap_or(u16::MAX)
    }

    /// A field of the note: its envelope, glide, vibrato and tremolo, as the period and the volume
    /// for Paula. On the Amiga `hirahira_notes` in `audio.s` does the same.
    #[optimize(size)]
    #[inline(never)]
    #[cfg_attr(target_arch = "m68k", allow(dead_code, reason = "hirahira_notes in audio.s on the Amiga"))]
    fn field(&mut self, bank: &Bank, master: u32) {
        if self.priority == 0 {
            self.out = [0; 2];
            return;
        }
        if self.dma == Dma::On {
            self.envelope();
            self.age += 1;
        }
        let bends = self.instrument as usize + 18;
        let mut period = if self.age < BENDS {
            self.period * 4_096 / bank.word(bends + 2 * self.age as usize).max(1)
        } else {
            self.steady
        };
        let [depth, step, phase] = self.vibrato;
        if depth != 0 {
            let swing =
                ((period * depth) >> 16).cast_signed() * i32::from(SINE[(phase >> 11) as usize & 31]) / 128;
            period = period.saturating_add_signed(swing);
            self.vibrato[2] = (phase + step) & 0xFFFF;
        }
        let [depth, step, phase] = self.tremolo;
        let mut level = self.level;
        if depth != 0 {
            let swing = (127 + i32::from(SINE[(phase >> 11) as usize & 31])).cast_unsigned();
            level = (level * (65_536 - ((depth * swing) >> 8))) >> 16;
            self.tremolo[2] = (phase + step) & 0xFFFF;
        }
        let audible = matches!(self.dma, Dma::Starting | Dma::On);
        self.out = [
            u16::try_from(period.clamp(SHORTEST, 65_535)).unwrap_or(u16::MAX),
            if audible { u16::try_from(((level * master) >> 10).min(64)).unwrap_or(64) } else { 0 },
        ];
    }

    /// A field of the envelope.
    #[optimize(size)]
    #[cfg_attr(target_arch = "m68k", allow(dead_code, reason = "hirahira_notes in audio.s on the Amiga"))]
    fn envelope(&mut self) {
        match self.stage {
            Stage::Attack => {
                self.level += self.step;
                self.count -= 1;
                if self.count == 0 {
                    self.level = self.peak;
                    self.stage = Stage::Hold;
                    self.count = self.hold;
                }
            }
            Stage::Hold if self.count == 0 => self.stage = Stage::Decay,
            Stage::Hold => self.count -= 1,
            Stage::Decay => self.level = (self.level * self.decay) >> 16,
            Stage::Release => self.level = self.level.saturating_sub(self.step),
        }
        if matches!(self.stage, Stage::Decay | Stage::Release) && self.level < SILENT {
            self.priority = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shortest period, as Paula's register has it.
    const LEAST: u16 = 124;

    /// The bank of the assets, unpacked.
    fn bytes() -> Vec<u8> {
        let file = include_bytes!("../../../assets/build/amiga/sounds.hha");
        let size = u32::from_be_bytes([file[0], file[1], file[2], file[3]]) as usize;
        let mut bytes = vec![0; size];
        assert_eq!(crate::unpack::unpack(&file[4..], &mut bytes), Some(size));
        bytes
    }

    // From `hirahira_audio::export::beats`, the desktop's composer.
    const WINTER: [(u32, u32); 48] = [
        (52, 81),
        (0, 86),
        (0, 0),
        (0, 83),
        (0, 0),
        (0, 79),
        (0, 0),
        (0, 81),
        (57, 0),
        (0, 79),
        (0, 0),
        (0, 76),
        (0, 76),
        (0, 0),
        (0, 76),
        (0, 0),
        (60, 76),
        (0, 81),
        (0, 83),
        (0, 79),
        (0, 0),
        (0, 81),
        (0, 0),
        (0, 0),
        (59, 0),
        (0, 81),
        (0, 79),
        (0, 0),
        (0, 0),
        (0, 0),
        (0, 76),
        (0, 0),
        (52, 0),
        (0, 76),
        (0, 76),
        (0, 0),
        (0, 0),
        (0, 0),
        (0, 81),
        (0, 0),
        (57, 0),
        (0, 76),
        (0, 0),
        (0, 0),
        (0, 81),
        (0, 81),
        (0, 79),
        (0, 0),
    ];
    const SUMMER: [(u32, u32); 48] = [
        (55, 0),
        (0, 81),
        (0, 0),
        (0, 0),
        (0, 0),
        (0, 83),
        (0, 0),
        (0, 0),
        (60, 0),
        (0, 0),
        (0, 79),
        (0, 0),
        (0, 76),
        (0, 0),
        (0, 81),
        (0, 76),
        (64, 0),
        (0, 0),
        (0, 74),
        (0, 0),
        (0, 0),
        (0, 74),
        (0, 0),
        (0, 0),
        (62, 74),
        (0, 0),
        (0, 0),
        (0, 0),
        (0, 74),
        (0, 0),
        (0, 0),
        (0, 79),
        (55, 0),
        (0, 74),
        (0, 0),
        (0, 74),
        (0, 0),
        (0, 79),
        (0, 81),
        (0, 86),
        (60, 88),
        (0, 86),
        (0, 0),
        (0, 0),
        (0, 88),
        (0, 0),
        (0, 0),
        (0, 0),
    ];

    /// The beats of the composer in season `season` from seed `seed`: the root of the chord and
    /// the MIDI note of the melody, 0 if none.
    fn beats(bank: &Bank, season: u8, seed: u32, count: usize) -> Vec<(u32, u32)> {
        let record = bank.season(season);
        let range = (bank.signed(record + 4), bank.signed(record + 5));
        let mut score = Score::new(seed);
        score.restart(range.0, range.1);
        let mut beats = Vec::new();
        while beats.len() < count {
            let before = score.beat;
            let (chord, melody) =
                score.field(bank.word(record), bank.byte(record + 2), bank.byte(record + 3), range);
            if score.beat != before {
                let root = chord.map_or(0, |bar| bank.byte(record + 30 + bar as usize));
                let note =
                    melody.map_or(0, |degree| bank.byte(record + 6 + usize::try_from(degree).unwrap()));
                beats.push((root, note));
            }
        }
        beats
    }

    #[test]
    fn the_composer_plays_the_desktops_beats() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        assert_eq!(beats(&bank, 3, 2026, 48), WINTER);
        assert_eq!(beats(&bank, 1, 7, 48), SUMMER);
    }

    #[test]
    fn a_note_is_laid_out_for_the_assembler() {
        use core::mem::{offset_of, size_of};
        // The offsets of `hirahira_notes` in audio.s.
        assert_eq!(
            [
                offset_of!(Note, level),
                offset_of!(Note, peak),
                offset_of!(Note, step),
                offset_of!(Note, count),
                offset_of!(Note, hold),
                offset_of!(Note, decay),
                offset_of!(Note, age),
                offset_of!(Note, instrument),
                offset_of!(Note, period),
                offset_of!(Note, steady),
                offset_of!(Note, vibrato),
                offset_of!(Note, tremolo),
                offset_of!(Note, out),
                offset_of!(Note, priority),
                offset_of!(Note, stage),
                offset_of!(Note, dma),
                size_of::<Note>(),
            ],
            [0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 44, 56, 74, 78, 79, 80, 84]
        );
        assert_eq!([offset_of!(Engine, notes), offset_of!(Engine, changed)], [0, 4 * 84]);
        assert_eq!(
            [Stage::Decay as u8, Stage::Attack as u8, Stage::Hold as u8, Stage::Release as u8],
            [0, 1, 2, 3]
        );
        assert_eq!([Dma::Off as u8, Dma::Struck as u8, Dma::Starting as u8, Dma::On as u8], [0, 1, 2, 3]);
    }

    #[test]
    fn a_beat_comes_at_the_seasons_tempo() {
        let mut score = Score::new(1);
        score.restart(0, 10);
        // 60 beats a minute: one every 50 fields, the first at once and the second a field early,
        // as on the desktop, whose first beat also takes its step.
        let mut beats = Vec::new();
        for field in 0..200 {
            let before = score.beat;
            score.field(6_000, 8, 0, (0, 10));
            if score.beat != before {
                beats.push(field);
            }
        }
        assert_eq!(beats, [0, 49, 99, 149, 199]);
    }

    #[test]
    fn notes_have_their_frequencies() {
        assert_eq!(frequency(69), 440 * 16);
        assert_eq!(frequency(57), 220 * 16);
        assert_eq!(frequency(60), 4_186);
        assert_eq!(frequency(131), 252_867);
        assert_eq!(frequency(200), OCTAVE[8]);
    }

    #[test]
    fn commands_go_through_a_byte() {
        for command in [
            Command::Cue(0),
            Command::Cue(13),
            Command::Season(3),
            Command::Season(0),
            Command::Begin(0),
            Command::Begin(3),
            Command::Master(4),
            Command::Master(0),
        ] {
            assert_eq!(Command::from_byte(command.byte()), command);
        }
        assert_eq!(Command::from_byte(0xC1), Command::Calm(true));
        assert_eq!(Command::from_byte(Command::Calm(false).byte()), Command::Calm(false));
    }

    #[test]
    fn events_become_the_desktops_cues() {
        let cleared = |chain| Event::Cleared { chain, blossoms: 4, frost: 0, points: 10 };
        assert_eq!(command(Event::PairShifted, Sound::Spring), Some(Command::Cue(0)));
        assert_eq!(command(Event::PairRotated, Sound::Spring), Some(Command::Cue(1)));
        assert_eq!(command(Event::PairLocked, Sound::Spring), Some(Command::Cue(2)));
        assert_eq!(command(Event::FrostDropped { count: 2 }, Sound::Spring), Some(Command::Cue(3)));
        assert_eq!(command(Event::SeasonOver, Sound::Spring), Some(Command::Cue(4)));
        assert_eq!(command(Event::RareBorn, Sound::Spring), Some(Command::Cue(14)));
        assert_eq!(command(Event::RareGathered { count: 1 }, Sound::Spring), Some(Command::Cue(15)));
        assert_eq!(command(cleared(0), Sound::Spring), Some(Command::Cue(6)));
        assert_eq!(command(cleared(1), Sound::Spring), Some(Command::Cue(6)));
        assert_eq!(command(cleared(3), Sound::Spring), Some(Command::Cue(8)));
        assert_eq!(command(cleared(12), Sound::Spring), Some(Command::Cue(13)));
        for (sound, number) in
            [(Sound::Spring, 0), (Sound::Summer, 1), (Sound::Autumn, 2), (Sound::Winter, 3)]
        {
            assert_eq!(command(Event::SeasonChanged, sound), Some(Command::Season(number)));
        }
        for event in [Event::PairSpawned, Event::SpeedIncreased, Event::ChainEnded { length: 2 }] {
            assert_eq!(command(event, Sound::Winter), None);
        }
    }

    #[test]
    fn only_a_whole_bank_of_this_version_is_read() {
        let bytes = bytes();
        assert!(Bank::parse(&bytes).is_some());
        assert!(Bank::parse(&bytes[..bytes.len() - 1]).is_none(), "samples cut short");
        let mut other = bytes.clone();
        other[5] = 1;
        assert!(Bank::parse(&other).is_none(), "another version");
        assert!(Bank::parse(b"HHAU").is_none());
    }

    /// The engine in season `season`, with `fields` fields played.
    fn engine(bank: &Bank, season: u8, fields: usize) -> (Engine, Vec<Out>) {
        let mut engine = Engine::new(2026);
        engine.start(bank, season);
        let outs = (0..fields).map(|_| engine.field(bank)).collect();
        (engine, outs)
    }

    #[test]
    fn the_first_chord_starts_on_a_pad_and_rises() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (_, outs) = engine(&bank, 0, 100);
        // The first field strikes the chord on channel 1: DMA off and its sample.
        assert_eq!(outs[0].off & 2, 2);
        let pad = outs[0].channels[1];
        assert!(pad.words > 0 && pad.start >= bank.samples());
        assert_eq!(outs[0].channels[1].volume, 0);
        // The next field the DMA goes on; then the chord swells over 1.8 seconds.
        assert_eq!(outs[1].on & 2, 2);
        assert_eq!(outs[1].off & 2, 0);
        let volumes: Vec<u16> = outs.iter().map(|out| out.channels[1].volume).collect();
        assert!(volumes[90] > volumes[30] && volumes[30] > 0, "{volumes:?}");
        assert!(outs.iter().all(|out| out.channels[1].period >= LEAST));
    }

    #[test]
    fn paula_is_written_only_when_a_note_changes() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let mut notes = [SILENCE; 4];
        assert!(!fields(&mut notes, &bank, 4), "silence stays silent");
        let record = bank.season(0);
        notes[2] = strike(&bank, &bank.tone(record + 52), 440 * 16, MUSIC);
        assert!(fields(&mut notes, &bank, 4), "struck");
        notes[2].dma = Dma::On;
        notes[2].stage = Stage::Hold;
        notes[2].count = 100;
        notes[2].age = BENDS;
        notes[2].vibrato[0] = 0;
        notes[2].tremolo[0] = 0;
        let held = fields(&mut notes, &bank, 4);
        assert!(!fields(&mut notes, &bank, 4), "held at the same period and volume, after {held}");
        notes[2].priority = 0;
        assert!(fields(&mut notes, &bank, 4), "ended: the DMA goes off");
    }

    #[test]
    fn a_cue_sounds_on_the_effects_channel_a_field_later() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (mut engine, _) = engine(&bank, 2, 3);
        engine.command(&bank, Command::Cue(2));
        let struck = engine.field(&bank);
        assert_eq!(struck.off & 8, 8);
        assert!(struck.channels[3].words > 0);
        let on = engine.field(&bank);
        assert_eq!(on.on & 8, 8);
        assert!(on.channels[3].volume > 20, "the landing is loud: {}", on.channels[3].volume);
        // A struck note fades, ends, and its DMA goes off.
        let ended = (0..200).map(|_| engine.field(&bank)).position(|out| out.off & 8 == 8);
        assert!(ended.is_some_and(|field| field < 150), "{ended:?}");
        assert_eq!(engine.notes[3].priority, 0);
    }

    #[test]
    fn the_tones_of_a_bloom_follow_one_another() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (mut engine, _) = engine(&bank, 0, 3);
        engine.command(&bank, Command::Cue(BLOOM));
        let strikes: Vec<usize> = (0..20)
            .map(|_| engine.field(&bank))
            .enumerate()
            // Channel 1 holds the chord.
            .filter(|(_, out)| out.off & 0b1101 != 0)
            .map(|(field, _)| field)
            .collect();
        // One note for each of the four blossoms, as they burst on the desktop (ADR 0032).
        assert_eq!(strikes.len(), 4, "{strikes:?}");
        assert!(strikes.windows(2).all(|pair| pair[0] < pair[1]), "{strikes:?}");
    }

    #[test]
    fn at_a_season_change_the_chords_fade_and_the_new_key_begins() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (mut engine, _) = engine(&bank, 0, 200);
        assert_eq!(engine.pad, 1);
        engine.command(&bank, Command::Season(3));
        assert_eq!(engine.notes[1].stage, Stage::Release);
        assert_eq!(engine.season, 3);
        let first = engine.field(&bank);
        // The new chord on the other pad, the season's sound on the free channels.
        assert_eq!(engine.pad, 0);
        assert_eq!(first.off & 1, 1);
        assert_ne!(first.off & 0b1100, 0);
        // Within the fade the old chord has ended.
        let mut ended = false;
        for _ in 0..FADE + 2 {
            ended |= engine.field(&bank).off & 2 == 2;
        }
        assert!(ended);
    }

    #[test]
    fn the_theme_rings_its_bells_and_hands_over_at_its_next_chord() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (mut engine, _) = engine(&bank, THEME, 30);
        assert_eq!(engine.season, THEME);
        assert_eq!(engine.tempo.0, 6600);
        // A bell, struck on a free channel.
        engine.command(&bank, Command::Cue(3));
        let rung = engine.field(&bank);
        assert_ne!(rung.off, 0);
        // The last cues of the theme are silent.
        let quiet = engine;
        let mut silent = quiet;
        silent.command(&bank, Command::Cue(12));
        assert_eq!(silent.waiting, quiet.waiting);
        // The season takes over only at a chord: not before.
        engine.command(&bank, Command::Begin(2));
        let mut fields = 0;
        while engine.season == THEME {
            let _ = engine.field(&bank);
            fields += 1;
            assert!(fields <= 4 * 50 * 60 / 66 + 2, "within a chord's beats");
        }
        assert_eq!((engine.season, engine.next), (2, 0));
        assert_eq!(engine.notes[engine.pad].stage, Stage::Release);
        // Out of range, the theme.
        assert_eq!(bank.season(9), bank.season(THEME));
    }

    #[test]
    fn a_sound_opened_again_has_nothing_of_the_game_before() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (mut engine, _) = engine(&bank, 1, 150);
        // Left in a season change, with a season still to come.
        for command in [Command::Cue(3), Command::Calm(false), Command::Begin(2), Command::Master(1)] {
            engine.command(&bank, command);
        }
        engine.renew(7);
        assert_eq!(engine, Engine { quiet: 3, ..Engine::new(7) });
    }

    #[test]
    fn the_master_volume_pauses_and_silences() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let (mut engine, _) = engine(&bank, 1, 150);
        let loud = engine.field(&bank).channels[1].volume;
        engine.command(&bank, Command::Master(1));
        let paused = engine.field(&bank).channels[1].volume;
        engine.command(&bank, Command::Master(0));
        let silent = engine.field(&bank).channels[1].volume;
        assert!(loud >= 8 && paused * 4 <= loud + 4 && paused > 0, "{loud} {paused}");
        assert_eq!(silent, 0);
    }

    #[test]
    fn the_ambience_plays_and_starts_again() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let mut engine = Engine::new(5);
        engine.start(&bank, 2);
        let start = engine.tape.start;
        let mut heard = 0;
        let mut again = false;
        for _ in 0..16_000 {
            engine.field(&bank);
            heard += engine.notes.iter().filter(|note| note.priority == AMBIENCE && note.age == 0).count();
            again |= engine.tape.at == start + 2;
        }
        assert!(heard > 100, "the crickets of autumn: {heard}");
        assert!(again, "after 300 seconds the tape starts again");
    }

    #[test]
    fn the_ambience_waits_while_the_season_changes_on_the_screen() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let mut engine = Engine::new(5);
        engine.start(&bank, 2);
        engine.command(&bank, Command::Calm(false));
        let at = engine.tape.at;
        let mut heard = 0;
        for _ in 0..3_000 {
            engine.field(&bank);
            heard += engine.notes.iter().filter(|note| note.priority == AMBIENCE && note.age == 0).count();
        }
        assert_eq!((heard, engine.tape.at), (0, at), "no ambience during the change");
        engine.command(&bank, Command::Calm(true));
        for _ in 0..3_000 {
            engine.field(&bank);
            heard += engine.notes.iter().filter(|note| note.priority == AMBIENCE && note.age == 0).count();
        }
        assert!(heard > 0, "the crickets again in the calm");
    }

    #[test]
    fn what_the_assembler_multiplies_fits_in_words() {
        // `hirahira_notes` multiplies the level by the decay, by the master volume and by the
        // tremolo with mulu.w, and steps the phases as words: all of them stay below 65 536.
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        let word = u32::from(u16::MAX);
        for season in 0..4 {
            let mut engine = Engine::new(u32::from(season) + 1);
            engine.start(&bank, season);
            for field in 0..6_000_u32 {
                if field % 37 == 0 {
                    engine.command(&bank, Command::Cue(u8::try_from(field / 37 % 16).unwrap()));
                }
                if field % 500 == 250 {
                    engine.command(&bank, Command::Master(u8::try_from(field / 500 % 5).unwrap()));
                }
                if field == 3_000 {
                    engine.command(&bank, Command::Season((season + 1) % 4));
                }
                engine.advance(&bank);
                assert!(4 - engine.quiet <= 4);
                for note in &engine.notes {
                    assert!(note.level <= word && note.peak <= word && note.decay <= word);
                    assert!(note.tremolo[0] <= word && note.vibrato[2] <= word && note.tremolo[2] <= word);
                }
            }
        }
    }

    #[test]
    fn every_field_writes_samples_and_periods_paula_can_play() {
        let bytes = bytes();
        let bank = Bank::parse(&bytes).unwrap();
        for season in 0..4 {
            let mut engine = Engine::new(u32::from(season) + 1);
            engine.start(&bank, season);
            for field in 0..6_000_u32 {
                if field % 37 == 0 {
                    engine.command(&bank, Command::Cue(u8::try_from(field / 37 % 16).unwrap()));
                }
                if field == 3_000 {
                    engine.command(&bank, Command::Season((season + 1) % 4));
                }
                let out = engine.field(&bank);
                assert_eq!(out.on & out.off, 0);
                for (channel, registers) in out.channels.iter().enumerate() {
                    if out.off & (1 << channel) != 0 && registers.words != 0 {
                        assert_eq!(registers.start % 2, 0);
                        assert!(
                            registers.start + 2 * u32::from(registers.words)
                                <= u32::try_from(bytes.len()).unwrap()
                        );
                        assert!(registers.period >= LEAST);
                    }
                    assert!(registers.volume <= 64);
                    assert!(registers.period == 0 || registers.period >= LEAST);
                }
            }
        }
    }
}
