//! The sounds: the music on the OPLL (YM2413, MSX-MUSIC) and the effects on the PSG; without an
//! OPLL, both on the PSG.
//!
//! The music is composed by the converter with the desktop's composer, a tape of beats for each
//! season, and so are the notes of the effects (`crates/hirahira_assets/src/msx/sounds.rs`, where
//! the format is). [`frame`], once a frame, reads the beats that have come and lowers the
//! PSG's volumes, 60 times a second whatever the frames.
//!
//! **The OPLL's channels.** 0–2 and 3–5 take turns with the chords, so that one fades while the
//! next rises, as on the desktop; 6 and 7 take turns with the melody.
//!
//! **The PSG's.** All three are the effects'; without an OPLL the first plays the melody, the
//! second the chords, a note a beat, and the third the effects.
//!
//! **The state** is in statics, which the Z80 reaches by their address: through a pointer the same
//! work took four times as long.

use core::cell::{Cell, UnsafeCell};

use hirahira_core::{Event, Events};

use crate::screen::assets::{BEATS, SEASON_SOUNDS, SOUNDS, TAPE};
use crate::vdp::{self, port_out};
use crate::{marks, note};

unsafe extern "C" {
    /// The bank of the next [`rom_read`]; the port is for the VDP's transfers.
    fn rom_source(bank: u8, port: u8);
    /// Copies [`CHUNK`] bytes of the ROM from `address`, in page 2.
    fn rom_read(address: u16, to: *mut u8);
    /// The byte at `address` of a slot.
    fn slot_read(slot: u8, address: u16) -> u8;
    /// Turns on the ports of the OPLL cartridge in a slot.
    fn opll_enable(slot: u8);
    /// Writes a register of the PSG.
    fn psg_out(register: u8, value: u8);
}

/// The bytes that [`rom_read`] copies: a part of the ROM starts at a multiple of 256, so they are
/// never across two banks.
const CHUNK: usize = 32;
/// The bytes of a tune in whole chunks.
const TUNE_BYTES: usize = 1088;
/// A beat without a note of the melody.
const REST: u8 = 0xFF;
/// The first of a season's cues for each event, and the last link of a chain with its own.
const TURN: u8 = 0;
const LAND: u8 = 1;
const FROST: u8 = 2;
const BEGIN: u8 = 3;
const LAST_LINK: u8 = 8;
const SHIFT: u8 = 12;
const GUST: u8 = 13;
const RARE_BORN: u8 = 14;
const RARE_GATHERED: u8 = 15;
/// The first of the four phrases of the ambience, and the ticks between two looks at it.
const AMBIENCE: u8 = 16;
const LOOK: u8 = 16;
/// In a note's volume: with noise, and without its tone.
const HISS: u8 = 0x40;
const MUTE: u8 = 0x80;
/// The PSG's mixer with the three tones and no noise; the ports as the joysticks need them.
const TONES: u8 = 0xB8;
/// The first of the OPLL's two channels for the melody.
const MELODY: u8 = 6;
/// The most ticks a frame plays: a longer pause is let go.
const MOST_TICKS: u8 = 100;

/// The OPLL's own instrument, for the chords: almost a sine, held, that takes over a second to
/// rise and as long to fade, with a light vibrato.
const PAD: [u8; 8] = [0x21, 0x61, 0x30, 0x00, 0xF0, 0x10, 0x00, 0x04];

/// A pitch, for each chip.
#[derive(Clone, Copy)]
#[repr(C)]
struct Pitch {
    opll: [u8; 2],
    psg: [u8; 2],
}

/// A volume of the PSG that goes down.
#[derive(Clone, Copy)]
#[repr(C)]
struct Envelope {
    volume: u8,
    hold: u8,
    step: u8,
}

/// A note of a cue.
#[derive(Clone, Copy)]
#[repr(C)]
struct Note {
    delay: u8,
    period: [u8; 2],
    glide: [u8; 2],
    volume: u8,
    step: u8,
}

/// The tune of a season, as in the ROM: only bytes, in the converter's order.
#[derive(Clone, Copy)]
#[repr(C)]
struct Tune {
    beat: [u8; 2],
    melody: u8,
    pad: u8,
    held: u8,
    melody_psg: Envelope,
    pad_psg: Envelope,
    chords: [[Pitch; 3]; 4],
    degrees: [Pitch; 14],
    cues: [u8; 21],
    wait: [u8; 2],
    notes: [Note; 132],
    rest: [u8; 26],
}

const _: () = assert!(size_of::<Tune>() == TUNE_BYTES && align_of::<Tune>() == 1);

/// A channel of the PSG.
struct Voice {
    /// The tone, and what is added to its period, halved at every tick.
    period: Cell<u16>,
    glide: Cell<i16>,
    volume: Cell<u8>,
    /// The ticks to the next step down, and those of each.
    wait: Cell<u8>,
    step: Cell<u8>,
}

struct State {
    opll: Cell<bool>,
    fifty: Cell<bool>,
    muted: Cell<bool>,
    /// Whether the ambience is off.
    alone: Cell<bool>,
    /// How many steps of 3 dB softer everything is.
    soft: Cell<u8>,
    /// The count of the frames at the last [`frame`].
    seen: Cell<u8>,
    /// The frames since the last extra tick, at 50 Hz.
    fifths: Cell<u8>,
    season: Cell<u8>,
    /// The next beat, and the 1/256 of a tick before it.
    beat: Cell<u16>,
    until: Cell<u16>,
    /// The high byte of the pitch of each channel of the OPLL, with bit 4 while it is pressed: a
    /// note ends without a change of its pitch.
    highs: [Cell<u8>; 8],
    /// The first channel of the chord that sounds, and that of the melody's note, after
    /// [`MELODY`].
    pad: Cell<u8>,
    melody: Cell<u8>,
    /// The ticks before the melody's note is let go.
    held: Cell<u8>,
    voices: [Voice; 3],
    /// The pair has shifted: it is heard when a frame has time left ([`spare`]).
    shifted: Cell<bool>,
    /// The looks before the next phrase of the ambience, the ticks since the last, and its chance.
    until_ambience: Cell<u8>,
    looked: Cell<u8>,
    random: Cell<u8>,
    /// The PSG's mixer.
    mixer: Cell<u8>,
    /// The channel of the next effect.
    next: Cell<u8>,
    /// The notes of the cue still to play, from the first to the one after the last, and the ticks
    /// before the next.
    first: Cell<u8>,
    end: Cell<u8>,
    delay: Cell<u8>,
    /// After the cue, the koto of a rare blossom that has been gathered.
    gathered: Cell<bool>,
}

/// What only the game's loop uses: the interrupt is the BIOS's.
struct Alone<T>(T);

// SAFETY: there is one thread, and the interrupt does not come here.
unsafe impl<T> Sync for Alone<T> {}

// SAFETY: numbers and booleans, all of which may be zero.
static STATE: Alone<State> = Alone(unsafe { core::mem::zeroed() });
/// The season's tune, and the part of its tape with the present beat.
// SAFETY: only bytes.
static TUNE: Alone<UnsafeCell<Tune>> = Alone(unsafe { core::mem::zeroed() });
static TAPE_PART: Alone<UnsafeCell<[u8; CHUNK]>> = Alone(UnsafeCell::new([0; CHUNK]));

#[inline(always)]
fn state() -> &'static State {
    &STATE.0
}

/// The season's tune: no one keeps it across [`play_season`], which writes it.
#[inline(always)]
fn tune() -> &'static Tune {
    // SAFETY: written only by `play_season`, while no one reads it.
    unsafe { &*TUNE.0.get() }
}

/// Writes a register of the OPLL, which needs 84 T-states before the next: the read is only there
/// to let them pass.
#[optimize(size)]
#[inline(never)]
fn opll(register: u8, value: u8) {
    // SAFETY: the OPLL's ports, and a read of the PSG that changes nothing.
    unsafe {
        port_out(0x7C, register);
        port_out(0x7D, value);
        crate::vdp::port_in(0xA2);
    }
}

#[optimize(size)]
#[inline(never)]
fn psg(register: u8, value: u8) {
    // SAFETY: the PSG's ports, with the interrupts off meanwhile.
    unsafe { psg_out(register, value) };
}

/// Looks for the OPLL by the signature in its ROM, and turns it on if it is on a cartridge.
#[optimize(size)]
#[inline(never)]
fn find_opll() -> bool {
    /// For each primary slot, bit 7 if it is expanded.
    const EXPTBL: *const u8 = 0xFCC1 as *const u8;
    let has = |slot: u8, address: u16, text: &[u8; 4]| {
        // SAFETY: a call of the BIOS, which is in page 0.
        (address..).zip(text).all(|(at, &letter)| unsafe { slot_read(slot, at) } == letter)
    };
    let mut cartridge = None;
    for primary in 0..4 {
        // SAFETY: four bytes of the BIOS's variables.
        let expanded = unsafe { EXPTBL.add(usize::from(primary)).read_volatile() } & 0x80;
        for secondary in 0..if expanded == 0 { 1 } else { 4 } {
            let slot = expanded | secondary << 2 | primary;
            if has(slot, 0x401C, b"OPLL") {
                if has(slot, 0x4018, b"APRL") {
                    return true;
                }
                cartridge = Some(slot);
            }
        }
    }
    if let Some(slot) = cartridge {
        // SAFETY: the slot has an OPLL's ROM.
        unsafe { opll_enable(slot) };
    }
    cartridge.is_some()
}

/// Copies `chunks` chunks of the sounds, from `offset`.
///
/// # Safety
///
/// `to` has room for them, and no one reads it meanwhile.
#[optimize(size)]
#[inline(never)]
unsafe fn read(offset: u16, mut to: *mut u8, chunks: u8) {
    let mut address = SOUNDS.address + offset;
    let mut bank = SOUNDS.bank;
    if address >= 0xC000 {
        address -= 0x4000;
        bank += 1;
    }
    for _ in 0..chunks {
        // SAFETY: the routine is in page 1 and puts the code's bank back in page 2.
        unsafe {
            rom_source(bank, 0);
            rom_read(address, to);
            to = to.add(CHUNK);
        }
        address += CHUNK as u16;
        if address >= 0xC000 {
            address -= 0x4000;
            bank += 1;
        }
    }
}

/// Finds the chips and silences them; [`play_season`] starts the music.
#[optimize(size)]
#[inline(never)]
pub fn start(fifty: bool) {
    let state = state();
    state.fifty.set(fifty);
    state.seen.set(vdp::frames());
    if find_opll() {
        state.opll.set(true);
        for (register, value) in (0..).zip(PAD) {
            opll(register, value);
        }
        opll(0x0E, 0); // no drums
    }
    mix(TONES);
    silence();
}

/// The loader's theme, among the seasons.
pub const THEME: u8 = 4;

/// Starts the music of season `index`, 0 spring to 3 winter or [`THEME`], at the next frame: the notes of the
/// one before fade.
#[optimize(size)]
#[inline(never)]
pub fn play_season(index: u8) {
    let state = state();
    state.season.set(index);
    // SAFETY: the tune is only bytes, as many as TUNE_BYTES.
    unsafe {
        read(u16::from(index) * SEASON_SOUNDS, TUNE.0.get().cast(), (TUNE_BYTES / CHUNK) as u8);
    }
    release_all();
    // From the start of a progression, further on than the last season: the tape is long, and when
    // the season comes back it is not the same.
    state.beat.set((state.beat.get() + 31) & !31 & (BEATS - 1));
    state.until.set(0);
    wait_ambience();
    state.first.set(state.end.get());
}

/// The season changes to `index`: its music starts, with its chord.
#[optimize(size)]
#[inline(never)]
pub fn change_season(index: u8) {
    play_season(index);
    cue(BEGIN);
}

/// Rings bell `bell` of the loader's theme: its first cues.
pub fn ring(bell: u8) {
    cue(bell);
}

/// The season whose music plays.
pub fn season() -> u8 {
    state().season.get()
}

/// Whether everything is mute.
pub fn muted() -> bool {
    state().muted.get()
}

/// Whether the ambience plays: birds, cicadas, wind, bells.
pub fn ambience() -> bool {
    !state().alone.get()
}

/// Lets the ambience play, or leaves the music alone, from the next phrase on.
pub fn surround(ambience: bool) {
    state().alone.set(!ambience);
}

/// The steps of 3 dB of the pause: a quarter of the volume, as on the desktop.
const PAUSED: u8 = 4;

/// Makes all that plays softer, also what already sounds, or as before. Its
/// only caller is in the far bank, where there is room.
#[inline(always)]
pub fn soften(soft: bool) {
    let state = state();
    state.soft.set(if soft { PAUSED } else { 0 });
    if state.opll.get() {
        for channel in 0..8 {
            let sound = if channel < MELODY { tune().pad } else { tune().melody };
            opll(0x30 + channel, softer(sound));
        }
    }
}

/// The instrument and the volume `sound` of the OPLL, of which 15 is the softest, as they must be now.
fn softer(sound: u8) -> u8 {
    sound & 0xF0 | ((sound & 0x0F) + state().soft.get()).min(15)
}

/// Mutes everything, or lets it play again: the music goes on from where it was.
pub fn mute(muted: bool) {
    note(if muted { marks::SOUND_OFF } else { marks::SOUND_ON });
    state().muted.set(muted);
    if muted {
        silence();
    }
}

/// Plays the effects of the events of a tick, but for the season's ([`change_season`]).
#[optimize(size)]
#[inline(never)]
pub fn hear(events: &Events) {
    for event in events.iter() {
        match event {
            Event::PairShifted => state().shifted.set(true),
            Event::PairRotated => cue(TURN),
            Event::PairLocked => cue(LAND),
            Event::FrostDropped { .. } => cue(FROST),
            Event::SeasonOver => cue(GUST),
            Event::RareBorn => cue(RARE_BORN),
            // It climbs over the chord of the group: a phrase at a time.
            Event::RareGathered { .. } => state().gathered.set(true),
            Event::Cleared { chain, .. } => cue(BEGIN + chain.clamp(1, LAST_LINK)),
            _ => {}
        }
    }
}

/// Goes on by the frames shown since the last time.
#[inline(never)]
pub fn frame() {
    let state = state();
    let now = vdp::frames();
    let frames = now.wrapping_sub(state.seen.get());
    state.seen.set(now);
    if state.muted.get() {
        return;
    }
    let mut ticks = frames.min(MOST_TICKS);
    if state.fifty.get() {
        // Six ticks every five frames.
        let mut fifths = state.fifths.get() + ticks;
        while fifths >= 5 {
            fifths -= 5;
            ticks += 1;
        }
        state.fifths.set(fifths);
    }
    for _ in 0..ticks {
        fade::<0>();
        fade::<1>();
        fade::<2>();
        if state.first.get() != state.end.get() {
            go_on();
        }
        let held = state.held.get();
        if held != 0 {
            state.held.set(held - 1);
            if held == 1 {
                release(MELODY + state.melody.get());
            }
        }
    }
    let looked = state.looked.get() + ticks;
    state.looked.set(looked & (LOOK - 1));
    if looked >= LOOK {
        look_around();
    }
    let mut time = u16::from(ticks) << 8;
    while time >= state.until.get() {
        time -= state.until.get();
        state.until.set(u16::from_le_bytes(tune().beat));
        play_beat();
    }
    state.until.set(state.until.get() - time);
}

/// The wait before the next phrase of the ambience, as long as the season's.
#[optimize(size)]
#[inline(never)]
fn wait_ambience() {
    let state = state();
    let random = state.random.get().wrapping_mul(5).wrapping_add(vdp::frames() | 1);
    state.random.set(random);
    let [least, more] = tune().wait;
    let mut chance = random >> 2;
    while chance > more {
        chance -= more;
    }
    state.until_ambience.set(least + chance);
}

/// The ambience, every [`LOOK`] ticks: a phrase, when its time has come and no effect sounds.
#[optimize(size)]
#[inline(never)]
fn look_around() {
    let state = state();
    let until = state.until_ambience.get();
    if until != 0 {
        state.until_ambience.set(until - 1);
        return;
    }
    let first = if state.opll.get() { 0 } else { 2 };
    if state.first.get() == state.end.get()
        && state.voices[first..].iter().all(|voice| voice.volume.get() == 0)
    {
        if !state.alone.get() {
            cue(AMBIENCE + (state.random.get() >> 6));
        }
        wait_ambience();
    }
}

/// The frame has time left: what could wait is heard. The pair moves in frames that have much else to
/// do, and its shift is the most frequent of the effects.
pub fn spare() {
    if state().shifted.replace(false) {
        cue(SHIFT);
    }
}

/// Starts a cue. A note alone does not cut the phrase that is playing, if they share a channel.
#[inline(never)]
fn cue(cue: u8) {
    let state = state();
    if state.muted.get() {
        return;
    }
    let cues = &tune().cues[usize::from(cue)..];
    let (first, end) = (cues[0], cues[1]);
    if end - first == 1 {
        if state.opll.get() || state.first.get() == state.end.get() {
            play_note(first);
        }
    } else {
        state.first.set(first);
        state.end.set(end);
        state.delay.set(tune().notes[usize::from(first)].delay);
    }
}

/// A tick of the phrase that is playing.
#[optimize(size)]
#[inline(never)]
fn go_on() {
    let state = state();
    let delay = state.delay.get();
    if delay != 0 {
        state.delay.set(delay - 1);
        return;
    }
    let note = state.first.get();
    play_note(note);
    state.first.set(note + 1);
    if note + 1 != state.end.get() {
        // At least a tick between two notes.
        state.delay.set(tune().notes[usize::from(note + 1)].delay - 1);
    } else if state.gathered.replace(false) {
        cue(RARE_GATHERED);
    }
}

/// Plays a note of a cue on the PSG.
#[inline(never)]
fn play_note(note: u8) {
    let state = state();
    let note = &tune().notes[usize::from(note)];
    let channel = if state.opll.get() { state.next.get() } else { 2 };
    state.next.set(if channel == 2 { 0 } else { channel + 1 });
    strike(channel, note.period, i16::from_le_bytes(note.glide), note.volume, note.step);
    state.voices[usize::from(channel)].wait.set(note.step);
}

/// Starts a note on channel `channel` of the PSG.
#[inline(never)]
fn strike(channel: u8, period: [u8; 2], glide: i16, volume: u8, step: u8) {
    /// The bits of each channel in the mixer, for its tone and for the noise, off when they are set.
    const BITS: [[u8; 2]; 3] = [[1, 8], [2, 16], [4, 32]];
    let state = state();
    let voice = &state.voices[usize::from(channel)];
    let [no_tone, no_noise] = BITS[usize::from(channel)];
    let mut mixer = state.mixer.get() & !no_tone | no_noise;
    if volume >= HISS {
        psg(6, period[0]); // its low five bits
        mixer ^= no_noise;
        if volume & MUTE != 0 {
            mixer |= no_tone;
        }
    }
    mix(mixer);
    let volume = (volume & 0x0F).saturating_sub(state.soft.get());
    let period = u16::from_le_bytes(period);
    voice.period.set(period);
    voice.glide.set(glide);
    voice.volume.set(volume);
    voice.step.set(step);
    tone(channel, period.wrapping_add_signed(glide));
    psg(8 + channel, volume);
}

/// Starts a note of the music on channel `channel` of the PSG.
#[optimize(size)]
#[inline(never)]
fn play_psg(channel: u8, period: [u8; 2], envelope: Envelope) {
    strike(channel, period, 0, envelope.volume, envelope.step);
    state().voices[usize::from(channel)].wait.set(envelope.hold + envelope.step);
}

/// What each channel of the PSG plays: its tone, the noise, or both.
#[optimize(size)]
#[inline(never)]
fn mix(mixer: u8) {
    if state().mixer.replace(mixer) != mixer {
        psg(7, mixer);
    }
}

/// A tick of a note of the PSG: its glide and its volume.
#[inline(always)]
fn fade<const CHANNEL: u8>() {
    let voice = &state().voices[CHANNEL as usize];
    let volume = voice.volume.get();
    if volume == 0 {
        return;
    }
    if voice.glide.get() != 0 {
        glide(CHANNEL);
    }
    let wait = voice.wait.get() - 1;
    voice.wait.set(wait);
    if wait == 0 {
        voice.wait.set(voice.step.get());
        voice.volume.set(volume - 1);
        psg(8 + CHANNEL, volume - 1);
    }
}

#[optimize(size)]
#[inline(never)]
fn glide(channel: u8) {
    let voice = &state().voices[usize::from(channel)];
    let glide = voice.glide.get() / 2;
    voice.glide.set(glide);
    tone(channel, voice.period.get().wrapping_add_signed(glide));
}

/// Plays a beat of the tape: a chord if it starts one, and the melody.
#[optimize(size)]
#[inline(never)]
fn play_beat() {
    let state = state();
    let beat = state.beat.get();
    let at = beat as u8 & (CHUNK as u8 - 1);
    if at == 0 {
        let offset = u16::from(state.season.get()) * SEASON_SOUNDS + TAPE + beat;
        // SAFETY: a chunk.
        unsafe { read(offset, TAPE_PART.0.get().cast(), 1) };
    }
    state.beat.set((beat + 1) & (BEATS - 1));
    let chord = &tune().chords[usize::from(at >> 3)];
    if state.opll.get() {
        if at & 7 == 0 {
            play_chord(chord);
        }
    } else {
        // Up and down the chord: its first note, the second, the third, the second.
        let pitch = &chord[usize::from(if at & 1 == 1 { 1 } else { at & 2 })];
        play_psg(1, pitch.psg, tune().pad_psg);
    }
    // SAFETY: written only above.
    let degree = unsafe { (*TAPE_PART.0.get())[usize::from(at)] };
    if degree == REST {
        return;
    }
    let pitch = &tune().degrees[usize::from(degree)];
    if state.opll.get() {
        let old = state.melody.get();
        release(MELODY + old);
        state.melody.set(old ^ 1);
        press(MELODY + (old ^ 1), tune().melody, pitch.opll);
        state.held.set(tune().held);
    } else {
        play_psg(0, pitch.psg, tune().melody_psg);
    }
}

/// Lets the chord fade and starts another on the other channels.
#[optimize(size)]
#[inline(never)]
fn play_chord(chord: &[Pitch; 3]) {
    let old = state().pad.get();
    let new = 3 - old;
    state().pad.set(new);
    for (channel, pitch) in (0..).zip(chord) {
        release(old + channel);
        press(new + channel, tune().pad, pitch.opll);
    }
}

/// Starts a note on the OPLL, on a channel that has been let go.
#[optimize(size)]
#[inline(never)]
fn press(channel: u8, sound: u8, [low, high]: [u8; 2]) {
    opll(0x30 + channel, softer(sound));
    opll(0x10 + channel, low);
    opll(0x20 + channel, high | 0x10);
    state().highs[usize::from(channel)].set(high | 0x10);
}

/// Lets a note of the OPLL go: it fades.
#[optimize(size)]
#[inline(never)]
fn release(channel: u8) {
    let high = &state().highs[usize::from(channel)];
    if high.get() & 0x10 != 0 {
        high.set(high.get() & 0x0F);
        opll(0x20 + channel, high.get());
    }
}

#[optimize(size)]
#[inline(never)]
fn release_all() {
    for channel in 0..8 {
        release(channel);
    }
}

/// Everything stops at once.
#[optimize(size)]
#[inline(never)]
fn silence() {
    release_all();
    for channel in 0..3 {
        state().voices[usize::from(channel)].volume.set(0);
        psg(8 + channel, 0);
    }
    state().first.set(state().end.get());
    if state().opll.get() {
        for channel in 0..8 {
            opll(0x30 + channel, 0x0F);
        }
    }
}

/// The period of a channel of the PSG.
#[optimize(size)]
#[inline(never)]
fn tone(channel: u8, period: u16) {
    let [fine, coarse] = period.to_le_bytes();
    psg(channel * 2, fine);
    psg(channel * 2 + 1, coarse);
}
