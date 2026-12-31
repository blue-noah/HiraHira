//! The measures of the game: how long the parts of a loop take and how many fields are skipped, moment
//! by moment, and the report on the emulator's console.

use hirahira_core::Phase;

use crate::debug::{self as overlay, PARTS, Part as Cost, Sample};
use crate::start::{STACK, stack};
use crate::sys::timer::Timer;
use crate::sys::{debug, exec};

use super::World;
use super::colours::Fade;

/// How the pair took its colours, in prepared fields, and how many pairs had the merged bank: the
/// fallback, the only moment when colours are chosen during the game.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Merges {
    /// Pairs of two different kinds, for which the merged bank was chosen.
    pub(super) pairs: u32,
    /// Fields with the pair.
    pub(super) fields: u32,
    /// Fields with two banks, and those with a mid-line switch.
    pub(super) split: u32,
    pub(super) mid_line: u32,
    /// Fields with the merged bank, because in a line two different flowers left no point.
    pub(super) merged: u32,
    /// Fields in which the merged bank was needed but its colours had not arrived yet: the line
    /// without a point stays with the left flower.
    pub(super) early: u32,
    /// The lines without a point, in all.
    pub(super) blind: u32,
    /// Fields in which, by the timing count, the copper is late for at least one switch, and the switches.
    /// The switches in the blocks, in all and at most in one field.
    pub(super) blocks: u32,
    pub(super) most: u32,
}

/// The field counts, for measuring the speed.
#[derive(Default)]
pub(super) struct Stats {
    /// The loading of the last painting: unpacking and conversion to planes together, then the copy
    /// into the other buffer, in µs.
    pub(super) unpack: u32,
    pub(super) c2p: u32,
    /// The UCopList instructions that differ from the program.
    pub(super) copper_wrong: u32,
    /// The measures per moment of the game: calm, bloom, petals, season change.
    moments: [Moment; 4],
    /// The work of the calm loops, in milliseconds, those that draw and those that do not: for the
    /// median and the 90th percentile.
    calm_rounds: [[u32; ROUND_MS]; 2],
    /// The bare machine's bookkeeping.
    pub(super) bare: BareStats,
    /// The most petals in flight at once.
    pub(super) petals_most: usize,
    /// The service ema: drawing a page when it opens, and its values twice a second, in µs.
    pub(super) tablet_open: Part,
    pub(super) tablet_update: Part,
}

/// The bare machine's bookkeeping ([`crate::bare`]).
#[derive(Clone, Copy, Default)]
pub(super) struct BareStats {
    /// The loops played with the machine taken, per moment.
    loops: [u32; 4],
    /// When the reads that follow a painting started, in EClock ticks, until they are over; then
    /// how long they took, in ms: the most and the sum, and how many.
    pub(super) reads_from: Option<u32>,
    reads_most: u32,
    reads_total: u32,
    reads: u32,
}

/// One loop, in µs, for the report on the console: the parts as they were before the service ema
/// (ADR 0035), so that the measures can be compared with those of before.
#[derive(Clone, Copy)]
pub(super) struct Round {
    /// The whole work, from the vertical blank.
    work: u32,
    /// The game's ticks, with the chains put in place.
    ticks: u32,
    /// The drawing, in the loops that draw.
    draw: Option<u32>,
    /// The colours and the buffer swap, in the loops that draw.
    colours: u32,
    /// The sprites.
    sprites: u32,
    /// The wait for the blits, the sound and the sway frames, in the loops that draw.
    blits: Option<u32>,
    /// The fields that passed without a loop, by the core's count.
    skipped: u32,
    /// The sprites that reached Chip RAM late.
    late: bool,
}

impl Round {
    /// The loop between `points`, which drew if `drawing`, after `skipped` fields without a loop,
    /// with the sprites `late` or not.
    pub(super) fn of(points: &Points, drawing: bool, (skipped, late): (u32, bool), frequency: u32) -> Self {
        let micros = |from: u32, to: u32| micros(to.wrapping_sub(from), frequency);
        Self {
            work: micros(points.begin, points.end),
            ticks: micros(points.begin, points.ticked),
            draw: drawing.then(|| micros(points.ticked, points.drawn)),
            colours: micros(points.drawn, points.coloured),
            sprites: micros(points.coloured, points.prepared),
            blits: drawing.then(|| micros(points.prepared, points.end)),
            skipped,
            late,
        }
    }
}

/// The EClock at the edges of the parts of a loop, beside those the loop takes anyway
/// ([`Points`]): taken only while the service ema is open.
#[derive(Clone, Copy, Default)]
pub(super) struct Stamps {
    /// The chains in Chip RAM, Paula's registers written, the core's ticks done, the buffers
    /// swapped, the sound moved on.
    pub(super) committed: u32,
    pub(super) written: u32,
    pub(super) ticked: u32,
    pub(super) swapped: u32,
    pub(super) sounded: u32,
}

/// The EClock at the edges the loop takes anyway.
#[derive(Clone, Copy)]
pub(super) struct Points {
    pub(super) begin: u32,
    pub(super) ticked: u32,
    pub(super) drawn: u32,
    pub(super) coloured: u32,
    pub(super) prepared: u32,
    pub(super) end: u32,
}

impl Stamps {
    /// The loop for the service ema, every part in every loop: the chains, the banks, the next
    /// chains and the sway frames are the sprites; Paula's registers and the engine the sound; the
    /// drawing has its waits for the buffer and the blitter, and at the season change the new
    /// painting.
    pub(super) fn parts(&self, points: &Points, frequency: u32, copies: u32, late: bool) -> Sample {
        let span = |from: u32, to: u32| to.wrapping_sub(from);
        let mut parts = [0; PARTS];
        parts[Cost::Game as usize] = span(self.written, self.ticked);
        parts[Cost::Sprites as usize] = span(points.begin, self.committed)
            + span(self.ticked, points.ticked)
            + span(points.coloured, points.prepared)
            + span(self.sounded, points.end);
        parts[Cost::Sound as usize] = span(self.committed, self.written) + span(self.swapped, self.sounded);
        parts[Cost::Draw as usize] = span(points.ticked, points.drawn) + span(points.prepared, self.swapped);
        parts[Cost::Colours as usize] = span(points.drawn, points.coloured);
        Sample {
            work: micros(span(points.begin, points.end), frequency),
            parts: parts.map(|ticks| micros(ticks, frequency)),
            late,
            copies,
        }
    }
}

/// The EClock of `timer`, if `measuring`: the parts of the service ema cost nothing while it is
/// closed.
pub(super) fn mark(timer: Option<Timer>, measuring: bool) -> u32 {
    match timer {
        Some(timer) if measuring => timer.read_e_clock().0,
        _ => 0,
    }
}

/// The milliseconds of the histogram of the loops: the last one holds those above.
const ROUND_MS: usize = 32;

/// The millisecond under which `share` thousandths of the loops of histogram `rounds` fall.
#[inline(never)]
#[optimize(size)]
fn percentile(rounds: &[u32], share: u32) -> u32 {
    let total: u32 = rounds.iter().sum();
    let mut seen = 0;
    for (ms, count) in rounds.iter().enumerate() {
        seen += count;
        if seen * 1000 >= total * share {
            return u32::try_from(ms).unwrap_or(0);
        }
    }
    0
}

/// The measures of a moment of the game, loop by loop.
#[derive(Clone, Copy, Default)]
struct Moment {
    /// The loop runs: one per field, if none is skipped.
    fields: u32,
    /// The fields that passed without a loop.
    skipped: u32,
    /// The fields in which the sprites reached Chip RAM after the dummy line.
    late: u32,
    /// The chains prepared for the wrong parity, redone in a hurry.
    reprepared: u32,
    /// The chains prepared for the wrong parity, shown as they are because there was no time to
    /// redo them before the sprites start.
    crossed: u32,
    /// The work of a loop, after the vertical blank; then its parts, in µs.
    work: Part,
    ticks: Part,
    draw: Part,
    colours: Part,
    sprites: Part,
    /// The wait for the frame's blits, before the buffer swap.
    blits: Part,
}

/// The time of one part of the work, in µs.
#[derive(Clone, Copy, Default)]
pub(super) struct Part {
    total: u32,
    max: u32,
    count: u32,
}

impl Part {
    fn average(&self) -> u32 {
        self.total / self.count.max(1)
    }
}

impl Part {
    pub(super) fn add(&mut self, micros: u32) {
        self.total = self.total.saturating_add(micros);
        self.max = self.max.max(micros);
        self.count += 1;
    }
}

/// The free Chip RAM and the largest block, on the emulator's console.
pub(super) fn memory_report(format: &'static [u8]) {
    debug::print(
        format,
        &[exec::avail_mem(exec::MEMF_CHIP), exec::avail_mem(exec::MEMF_CHIP | exec::MEMF_LARGEST)],
    );
}

/// The millionths of a second of `ticks` of the EClock at `frequency`: thousandths and remainder
/// apart, because multiplying by a thousand first overflowed after six seconds.
pub(super) fn micros(ticks: u32, frequency: u32) -> u32 {
    let per_milli = (frequency / 1000).max(1);
    (ticks / per_milli).saturating_mul(1000) + ticks % per_milli * 1000 / per_milli
}

impl World {
    /// The EClock, if `measuring`.
    pub(super) fn mark(&self, measuring: bool) -> u32 {
        mark(self.timer, measuring)
    }

    pub(super) fn eclock(&self) -> u32 {
        self.timer.map_or(0, |timer| timer.read_e_clock().0)
    }

    /// The time, in ms from the EClock's start, on the emulator's console with `format`.
    pub(super) fn stamp(&self, format: &'static [u8]) {
        debug::print(format, &[self.micros(self.eclock()) / 1000]);
    }

    pub(super) fn micros(&self, ticks: u32) -> u32 {
        micros(ticks, self.timer.map_or(709_379, |timer| timer.read_e_clock().1))
    }

    /// If the reads that followed the painting are over: how long they took.
    pub(super) fn reads_over(&mut self) {
        let Some(from) = self.stats.bare.reads_from else {
            return;
        };
        if self.loader.reading() {
            return;
        }
        let ms = self.micros(self.eclock().wrapping_sub(from)) / 1000;
        let bare = &mut self.stats.bare;
        bare.reads_from = None;
        bare.reads_most = bare.reads_most.max(ms);
        bare.reads_total = bare.reads_total.saturating_add(ms);
        bare.reads += 1;
    }

    /// The measures of a loop, in the game's moment, for the report.
    pub(super) fn record(&mut self, round: &Round, (reprepared, crossed): (bool, bool)) {
        self.stats.bare.loops[self.moment() as usize] += u32::from(crate::bare::active());
        let moment = &mut self.stats.moments[self.moment() as usize];
        moment.fields += 1;
        moment.skipped += round.skipped;
        moment.late += u32::from(round.late);
        moment.reprepared += u32::from(reprepared);
        moment.crossed += u32::from(crossed);
        moment.work.add(round.work);
        moment.ticks.add(round.ticks);
        if let Some(draw) = round.draw {
            moment.draw.add(draw);
            moment.colours.add(round.colours);
        }
        moment.sprites.add(round.sprites);
        if self.moment() == overlay::Moment::Calm {
            let ms = usize::try_from(round.work / 1000).unwrap_or(ROUND_MS).min(ROUND_MS - 1);
            self.stats.calm_rounds[usize::from(round.draw.is_none())][ms] += 1;
        }
        let moment = &mut self.stats.moments[self.moment() as usize];
        if let Some(blits) = round.blits {
            moment.blits.add(blits);
        }
    }

    /// The moment of the game, for the measures.
    pub(super) fn moment(&self) -> overlay::Moment {
        if self.fade != Fade::Still {
            overlay::Moment::Change
        } else if self.bloom.is_some() || matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping) {
            overlay::Moment::Bloom
        } else if !self.petals.quiet() {
            overlay::Moment::Petals
        } else {
            overlay::Moment::Calm
        }
    }

    /// The speed measures, on the emulator's console.
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn report(&self) {
        if self.timer.is_none() {
            return;
        }
        let stats = &self.stats;
        let canvas = &*self.canvas;
        debug::print(b"stack used %ld of %ld\n\0", &[stack::used(), STACK]);
        debug::print(b"copper mismatches %ld\n\0", &[stats.copper_wrong]);
        // The living colours: a colour clock is 281.94 ns.
        let (fields, by, [written, deferred]) = crate::living::measures();
        let nanos = |clocks: u32, count: u32| {
            u32::try_from(u64::from(clocks) * 28_194 / 100 / u64::from(count.max(1))).unwrap_or(u32::MAX)
        };
        let all = by[0][1].saturating_add(by[1][1]);
        debug::print(
            b"living: fields %ld, %ld ns a field on average; sets written %ld, deferred %ld\n\0",
            &[fields, nanos(all, fields), written, deferred],
        );
        for ([served, clocks, most], name) in by.into_iter().zip([
            &b"living: by the interrupt %ld fields, %ld ns each on average, %ld ns at most\n\0"[..],
            b"living: by the loop %ld fields, %ld ns each on average, %ld ns at most\n\0",
        ]) {
            debug::print(name, &[served, nanos(clocks, served), nanos(most, 1)]);
        }
        for (index, moment) in stats.moments.iter().enumerate() {
            let name: &[u8] = match index {
                0 => b"calm   %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
                1 => b"bloom  %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
                2 => b"petals %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
                _ => b"change %ld fields, skipped %ld, late %ld, reprepared %ld, crossed %ld\n\0",
            };
            debug::print(
                name,
                &[moment.fields, moment.skipped, moment.late, moment.reprepared, moment.crossed],
            );
            debug::print(
                b"  work avg %ld max %ld; ticks %ld %ld\n\0",
                &[moment.work.average(), moment.work.max, moment.ticks.average(), moment.ticks.max],
            );
            debug::print(b"  blits %ld %ld\n\0", &[moment.blits.average(), moment.blits.max]);
            debug::print(
                b"  draw %ld %ld; colours %ld %ld; sprites %ld %ld\n\0",
                &[
                    moment.draw.average(),
                    moment.draw.max,
                    moment.colours.average(),
                    moment.colours.max,
                    moment.sprites.average(),
                    moment.sprites.max,
                ],
            );
        }
        for (rounds, name) in stats.calm_rounds.iter().zip([
            &b"calm loop that draws: %ld, median %ld ms, 90th percentile %ld, above 19 ms %ld per mille\n\0"[..],
            b"calm loop that does not draw: %ld, median %ld ms, 90th percentile %ld, above 19 ms %ld per mille\n\0",
        ]) {
            let total: u32 = rounds.iter().sum();
            let slow: u32 = rounds[19..].iter().sum();
            let shares = [total, percentile(rounds, 500), percentile(rounds, 900), slow * 1000 / total.max(1)];
            debug::print(name, &shares);
        }
        debug::print(
            b"service ema: opened %ld times, in %ld us, at most %ld; bands %ld, drawn in %ld us, at most %ld\n\0",
            &[
                stats.tablet_open.count,
                stats.tablet_open.average(),
                stats.tablet_open.max,
                stats.tablet_update.count,
                stats.tablet_update.average(),
                stats.tablet_update.max,
            ],
        );
        debug::print(
            b"petals: most in flight %ld\n\0",
            &[u32::try_from(stats.petals_most).unwrap_or(u32::MAX)],
        );
        debug::print(
            b"sway: frames unpacked %ld, flowers shown swaying %ld; pieces of the pair without a chain %ld\n\0",
            &[canvas.swaying.unpacked, canvas.swaying.shown, canvas.direct],
        );
        let bare = &stats.bare;
        debug::print(
            b"bare: loops calm %ld, bloom %ld, petals %ld, change %ld; taken %ld\n\0",
            &[bare.loops[0], bare.loops[1], bare.loops[2], bare.loops[3], crate::bare::taken()],
        );
        debug::print(
            b"bare: reads after a painting %ld, average %ld ms, most %ld ms\n\0",
            &[bare.reads, bare.reads_total / bare.reads.max(1), bare.reads_most],
        );
    }
}
