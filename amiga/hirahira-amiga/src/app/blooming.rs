//! The bloom of a gust or of a wave, with its petals, the wind that crosses the garden and the light
//! of the rare blossoms.

use hirahira_core::{Cell, Column, Phase, Position, Row, VISIBLE_ROWS};
use hirahira_garden::Rgb;

use crate::bloom;
use crate::copper;
use crate::display::{Display, PETALS};
use crate::field::{self, COLUMNS, GAME_CELLS, SIDE, Stack, Wind};
use crate::game::cascade::Cascade;
use crate::gusts;
use crate::look::{CELL_HEIGHT, CELL_WIDTH, FIELD};
use crate::petals::{self, Kind};
use crate::sprites::{Content, Origin, SPARE, Write, single_colours};

use super::colours::{Colours, Fade};
use super::images::SETTLED;
use super::{FROST_KIND, KINDS, PLACES, RARE_KIND, World};

/// The rare blossom among the kinds of [`BloomRun::kinds`], and the grains of pollen it lets go of.
const RARE: u8 = RARE_KIND as u8 + 1;
const POLLEN: u8 = 4;
/// The petals' three colours in the sprite banks: the body, the light and the shadow.
const PETAL_TONES: core::ops::Range<usize> = {
    let first = SPARE + single_colours(petals::CHANNELS[0]) - copper::SPRITE_FIRST;
    first..first + 3
};

/// A bloom: which gust or wave of the core it belongs to, how many ticks ago it started and how
/// many it lasts, from which tick it has its colours, the link of the chain, the colours it starts
/// from, the kind of every cell the wind blows away (0 if none, otherwise the kind plus one) and
/// how many cells each kind has.
#[derive(Clone, Copy)]
pub(super) struct BloomRun {
    gust: u32,
    ticks: u16,
    total: u16,
    ready_at: u16,
    chain: u8,
    ready: bool,
    start: [Rgb; bloom::COUNT],
    kinds: [u8; field::CELLS],
    counts: [u8; KINDS],
    /// How far the preparation has got, one step per frame.
    step: Step,
    /// When the last blossom bursts, in ticks of the gust: the flash holds until then.
    last: u16,
    /// The petals each cell lets go of when it bursts, and the ticks of the gust up to which they
    /// have been let go.
    petals: [u8; field::CELLS],
    petals_until: u16,
    /// The sprite channel of the petals, once they have their colours.
    channel: Option<usize>,
    /// How many of the reserved colours it has: one less while a rare blossom has the last.
    slots: usize,
}

/// The steps of preparing the bloom.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The flowers blown away are counted, by kind.
    Scan,
    /// The colours and the bloom map are chosen.
    Map,
    /// The images of the flowers blown away, from the given half of a kind on: kind and half.
    Images(u8),
}

impl BloomRun {
    const fn new(gust: u32, total: u16, chain: u8) -> Self {
        Self {
            gust,
            ticks: 0,
            total,
            ready_at: 0,
            chain,
            ready: false,
            start: [[0; 3]; bloom::COUNT],
            kinds: [0; field::CELLS],
            counts: [0; KINDS],
            step: Step::Scan,
            last: 0,
            petals: [0; field::CELLS],
            petals_until: 0,
            channel: None,
            slots: bloom::COUNT,
        }
    }

    /// The bloom's time since it was ready, with the charge of its cascade, and how long it lasts
    /// from there.
    fn glow(&self, charge: u16) -> bloom::Glow {
        let from = |ticks: u16| ticks.saturating_sub(self.ready_at);
        bloom::Glow {
            ticks: from(self.ticks),
            charge: from(charge),
            hold: from(self.last),
            total: from(self.total).max(1),
        }
    }
}

/// The position in the core of visible cell `index`, counted from the top left as the stacks.
fn position_of(index: usize) -> Option<Position> {
    let row = VISIBLE_ROWS.checked_sub(1 + u8::try_from(index / COLUMNS).ok()?)?;
    let column = u8::try_from(index % COLUMNS).ok()?;
    Some(Position::new(Column::new(column)?, Row::new(row)?))
}

/// The centre on the screen of cell `index` of the field, from the top left.
fn centre_of(index: usize) -> (i16, i16) {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    (
        FIELD.x + i16::try_from(column).unwrap_or(0) * CELL_WIDTH + CELL_WIDTH / 2,
        FIELD.y + i16::try_from(row).unwrap_or(0) * CELL_HEIGHT + CELL_HEIGHT / 2,
    )
}

/// The colours the petals have.
fn tones(colours: &Colours) -> [Rgb; 3] {
    let [body, light, shadow] = [0, 1, 2].map(|tone| colours.sprites[PETAL_TONES.start + tone]);
    [body, light, shadow]
}

impl World {
    /// A tick of the bloom: its time, the core's from the start of the gust, and the petals of the
    /// cells that burst.
    pub(super) fn bloom_tick(&mut self) {
        if self.bloom.is_none() {
            return;
        }
        let gust = self.gust();
        let elapsed = self.game.progress().elapsed;
        let Some(run) = &mut self.bloom else {
            return;
        };
        if Some(run.gust) != gust {
            // The gust is over: the colours still fade towards the veil.
            run.ticks = run.ticks.saturating_add(1).min(run.total);
            return;
        }
        run.ticks = elapsed.min(run.total);
        if run.step != Step::Scan && run.ticks >= run.petals_until {
            self.blow_petals();
        }
    }

    /// The gust that crosses the garden bends the blossoms at the top and the plants. While the game
    /// has a gust of its own they stay as they are.
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn bend(&mut self) {
        let now = self.look.ticks();
        self.gust_at = gusts::next(now);
        let leans = gusts::leans(now);
        let canvas = &mut *self.canvas;
        canvas.plants.bend(leans);
        if canvas.cells.bend(leans, &mut canvas.frame_stacks, &mut canvas.unsettled) {
            canvas.settled = false;
        }
    }

    /// Something of the season sets out across the air, when it is time and the game is calm.
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn cross_air(&mut self) {
        let now = self.look.ticks();
        let (at, gust) = core::mem::replace(&mut self.crossing, gusts::crossing(now));
        if at == 0 || self.fade != Fade::Still || self.bloom.is_some() {
            return;
        }
        #[allow(clippy::cast_possible_truncation, reason = "from 0 to 3")]
        let season = (self.shown % 4) as u8;
        if self.petals.cross(season, gust) {
            self.colours.sprites[PETAL_TONES].copy_from_slice(&petals::AIR[usize::from(season)]);
            self.colours.copper = true;
            self.petal_wait = 4;
        }
    }

    /// The gust or wave in progress in the core, if any.
    pub(super) fn gust(&self) -> Option<u32> {
        matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping).then_some(self.gusts)
    }

    /// Which cells of a bloom let go of petals, and how many: of the kind with the most cells, two
    /// per cell, one if there are many cells, and with many more cells only some, evenly, so
    /// that they are never more than [`petals::MAX`].
    fn choose_petals(run: &mut BloomRun) {
        let Some(most) = (0..KINDS).filter(|&kind| run.counts[kind] > 0).max_by_key(|&kind| run.counts[kind])
        else {
            return;
        };
        let cells = usize::from(run.counts[most]);
        let each: u8 = if cells * 2 <= petals::MAX { 2 } else { 1 };
        let stride = (cells * usize::from(each)).div_ceil(petals::MAX).max(1);
        let wanted = u8::try_from(most + 1).unwrap_or(0);
        let chosen =
            run.kinds.iter().enumerate().filter(|(_, kind)| **kind == wanted).map(|(index, _)| index);
        for index in chosen.step_by(stride) {
            run.petals[index] = each;
        }
        // A rare blossom gathered lets go of its pollen.
        if run.counts[RARE_KIND] > 0 {
            for (petals, _) in run.petals.iter_mut().zip(&run.kinds).filter(|(_, kind)| **kind == RARE) {
                *petals = POLLEN;
            }
        }
    }

    /// The petals of the cells of the bloom that burst since the last time, following the cascade,
    /// on sprite 6 with the colours of the kind with the most cells, given at the first.
    fn blow_petals(&mut self) {
        let Some(run) = &mut self.bloom else {
            return;
        };
        let (from, to) = (run.petals_until, run.ticks);
        run.petals_until = to + 1;
        let channel = if let Some(channel) = run.channel {
            channel
        } else {
            let Some(most) =
                (0..KINDS).filter(|&kind| run.counts[kind] > 0).max_by_key(|&kind| run.counts[kind])
            else {
                return;
            };
            let kind = match most {
                FROST_KIND => Kind::Frost,
                RARE_KIND => Kind::Rare,
                place => Kind::Blossom(u8::try_from(place).unwrap_or(0)),
            };
            let (channel, recoloured) = self.petals.claim(kind);
            if recoloured {
                let canvas = &mut *self.canvas;
                let [light, body, shadow] = canvas.tones[most];
                for (rgb, tone) in self.colours.sprites[PETAL_TONES].iter_mut().zip([body, light, shadow]) {
                    *rgb = canvas.shifted[usize::from(tone) + 1];
                }
                self.colours.copper = true;
                self.petal_wait = 4;
            }
            run.channel = Some(channel);
            channel
        };
        let cascade = &self.canvas.cascade;
        for (index, &each) in run.petals.iter().enumerate().filter(|(_, each)| **each > 0) {
            let Some(position) = position_of(index) else {
                continue;
            };
            let start = cascade.burst(position).start;
            if start < from || start > to {
                continue;
            }
            if run.kinds[index] == RARE {
                self.petals.gild(tones(&self.colours));
                crate::living::gleam();
            }
            let centre = centre_of(index);
            for _ in 0..each {
                self.petals.spawn(channel, centre);
            }
        }
        self.stats.petals_most = self.stats.petals_most.max(self.petals.live());
    }

    /// How each core cell the wind carries away is drawn at this moment of the bloom: at rest
    /// until the wind reaches it and the colours of the bloom are ready, lit up until it bursts,
    /// then gone. Without a bloom of the gust in progress the gust's cells stay at rest.
    pub(super) fn winds(&self, gust: Option<u32>) -> [Wind; GAME_CELLS] {
        let mut winds = [Wind::Rest; GAME_CELLS];
        let Some(run) = self.bloom.as_ref().filter(|run| gust.is_some() && Some(run.gust) == gust) else {
            return winds;
        };
        // Only the cells with a flower the wind carries away: the others are drawn as they are.
        for (index, _) in run.kinds.iter().enumerate().filter(|(_, kind)| **kind > 0) {
            let Some(position) = position_of(index) else {
                continue;
            };
            let at = usize::from(position.row.index()) * COLUMNS + usize::from(position.column.index());
            let burst = self.canvas.cascade.burst(position);
            winds[at] = if run.ticks >= burst.start {
                Wind::Gone
            } else if run.ready && run.ticks >= burst.light {
                Wind::Lit
            } else {
                Wind::Rest
            };
        }
        winds
    }

    /// This frame's bloom: the previous one ends when no cell has its colours any more, one starts
    /// if the core has a gust, it is prepared, and the reserved colours go to the right point of
    /// the flash or of the fade.
    pub(super) fn update_bloom(&mut self) {
        let gust = self.gust();
        if let Some(run) = self.bloom
            && Some(run.gust) != gust
        {
            let canvas = &mut *self.canvas;
            let blown_left =
                (canvas.composed.iter().chain(&canvas.drawn.shown[0]).chain(&canvas.drawn.shown[1]))
                    .flatten()
                    .any(Stack::is_blown);
            if !blown_left {
                self.bloom = None;
            }
        }
        match (self.bloom, gust) {
            (None, Some(gust)) => {
                self.bloom = Some(BloomRun::new(gust, self.game.progress().total, self.game.chain()));
                return;
            }
            (Some(mut run), _) if !run.ready => {
                if Some(run.gust) == gust {
                    self.prepare_bloom(&mut run);
                    self.bloom = Some(run);
                } else {
                    self.bloom = None;
                }
                return;
            }
            _ => {}
        }
        let Some(run) = self.bloom else {
            return;
        };
        let canvas = &mut *self.canvas;
        let glow = run.glow(canvas.cascade.pace().charge);
        let shades = run.start.map(|start| bloom::shade(start, canvas.light, canvas.veil, glow, run.chain));
        if shades != self.bloom_shown {
            for (&slot, &rgb) in bloom::SLOTS.iter().zip(&shades).take(run.slots) {
                self.colours.screen[slot] = rgb;
            }
            self.forget_rare_light(run.slots);
            self.bloom_shown = shades;
            self.colours.copper = true;
        }
    }

    /// A bloom with all the reserved colours, `slots`, took the rare blossom's too: its light has to be written again.
    const fn forget_rare_light(&mut self, slots: usize) {
        if slots == bloom::COUNT {
            self.rare_light = u8::MAX;
        }
    }

    /// Which flowers the wind blows away, then the reserved colours and the colour table: two
    /// pieces, in two frames.
    fn prepare_bloom(&mut self, run: &mut BloomRun) {
        if run.step == Step::Scan {
            let phase = self.game.phase();
            let board = self.game.board();
            for position in Position::all().filter(|position| position.row.is_visible()) {
                let blown = match phase {
                    Phase::Clearing(mask) => mask.contains(position),
                    _ => true,
                };
                let kind = match board.cell(position) {
                    Cell::Blossom(variety) if blown => usize::from(variety.index()) % PLACES,
                    Cell::Frost if blown => FROST_KIND,
                    Cell::Rare if blown => RARE_KIND,
                    _ => continue,
                };
                let row = usize::from(VISIBLE_ROWS - 1 - position.row.index());
                run.kinds[row * COLUMNS + usize::from(position.column.index())] =
                    u8::try_from(kind + 1).unwrap_or(0);
                run.counts[kind] += 1;
            }
            // When each cell lights up and bursts: a clear from where a flower arrived last, the
            // wave from the top left.
            let timing = self.game.rules().timing;
            let canvas = &mut *self.canvas;
            canvas.cascade = match phase {
                Phase::Clearing(mask) => canvas.cells.origin(&mask).map_or_else(Cascade::default, |origin| {
                    Cascade::clear(
                        Position::all().filter(|position| mask.contains(*position)),
                        origin,
                        timing.clear_ticks,
                    )
                }),
                _ => Cascade::sweep(timing.sweep_ticks, timing.clear_ticks),
            };
            run.last =
                run.kinds.iter().enumerate().filter(|(_, kind)| **kind > 0).fold(0, |last, (index, _)| {
                    position_of(index).map_or(last, |position| last.max(canvas.cascade.burst(position).start))
                });
            Self::choose_petals(run);
            run.step = Step::Map;
            return;
        }
        let canvas = &mut *self.canvas;
        if run.step == Step::Map {
            run.slots = bloom::COUNT - usize::from(canvas.cells.rares());
            let mut usage = [0_u32; 64];
            for (&count, kind_usage) in run.counts.iter().zip(&canvas.open_usage) {
                for (total, pixels) in usage.iter_mut().zip(kind_usage) {
                    *total += u32::from(count) * pixels;
                }
            }
            let colours = bloom::Colours::choose(&usage, &canvas.distances, run.slots);
            run.start = colours.start.map(|colour| canvas.shifted[usize::from(colour) % 64]);
            canvas.bloom_map = core::array::from_fn(|index| u8::try_from(index).unwrap_or(0));
            for &(shifted, reserved) in colours.pairs() {
                if let Some(fixed) = shifted.checked_sub(1) {
                    canvas.bloom_map[usize::from(fixed)] = reserved;
                }
            }
            run.step = Step::Images(0);
            return;
        }
        // The flowers blown away, in the new colours: only the kinds of the gust, half an image per
        // frame. A whole one, with the rest of the frame, ran past the field on the stock A1200.
        // The blit queue is idle: they are drawn afterwards.
        while let Step::Images(next) = run.step
            && usize::from(next) < 2 * KINDS
        {
            let (kind, half) = (usize::from(next) / 2, usize::from(next) % 2);
            run.step = Step::Images(next + 1);
            if run.counts[kind] > 0 {
                self.build_cookies(
                    SETTLED + kind..SETTLED + kind + 1,
                    half * SIDE / 2..(half + 1) * SIDE / 2,
                );
                return;
            }
        }
        // The bloom's first frame is the flower as it was.
        for (&slot, &rgb) in bloom::SLOTS.iter().zip(&run.start).take(run.slots) {
            self.colours.screen[slot] = rgb;
        }
        self.forget_rare_light(run.slots);
        self.bloom_shown = run.start;
        self.colours.copper = true;
        run.ready = true;
        run.ready_at = run.ticks;
    }

    /// The petal chain, on sprite 6, for field `parity`: several pieces that change every field,
    /// the whole chain.
    pub(super) fn prepare_petals(&mut self, parity: u8) {
        let canvas = &mut *self.canvas;
        let origin = Origin::PAL;
        let flying = self.petal_wait == 0 && !self.petals.is_empty();
        if flying && self.drew && self.petals.quiet() {
            // What crosses the air moves in the loops that do not draw, one field in two: a chain in the
            // others too made the stock A1200 skip fields.
            canvas.writes[PETALS] = Write::Keep;
        } else if flying {
            let chain = &mut canvas.chains[PETALS];
            chain.begin();
            self.petals.chain(0, origin, parity, chain);
            chain.end();
            // In turn in the two variants: the one not shown can be written before the vertical blank.
            let variant = canvas.shown[PETALS].hidden_variant();
            canvas.writes[PETALS] = Write::Full { variant, content: None, control: (0, 0) };
        } else {
            canvas.writes[PETALS] = canvas.shown[PETALS].plan(None, Content { image: 0, lines: (0, 0) });
        }
    }

    /// The light of the rare blossoms: their gold breathes, one just born twinkles and lets go of
    /// some pollen, and the petals in flight turn to gold with it.
    #[inline(never)]
    #[optimize(size)]
    pub(super) fn light_rares(&mut self, display: &mut Display) {
        if let Some(at) = self.canvas.cells.born() {
            let centre = centre_of(at);
            self.petals.gild(tones(&self.colours));
            self.petals.sparkle(centre);
            for _ in 1..POLLEN {
                self.petals.spawn(0, centre);
            }
        } else if let Some(at) = self.canvas.cells.opening() {
            self.petals.follow(centre_of(at));
        }
        if let Some(gold) = self.petals.gilt() {
            self.colours.sprites[PETAL_TONES].copy_from_slice(&gold);
            // Straight into the lists: writing all the colours for each step cost the stock A1200 skipped fields.
            let written = self.fade == Fade::Still
                && PETAL_TONES.zip(gold).all(|(tone, rgb)| {
                    display.touch(&mut self.colours.program, copper::SPRITE_FIRST + tone, rgb)
                });
            self.colours.copper |= !written;
        }
        // A bloom that started without a rare blossom still has the colour, until its last cell is gone.
        let free = self.bloom.is_none_or(|run| run.slots < bloom::COUNT);
        let light = bloom::breath(self.look.ticks());
        if self.canvas.cells.rares() && free && light != self.rare_light {
            let gold = self.canvas.shifted[usize::from(bloom::RARE_GOLD) + 1];
            let rgb = bloom::gilded(gold, light);
            self.colours.screen[bloom::RARE_SLOT] = rgb;
            self.rare_light = light;
            // In a fade each step writes all the colours under its veil, this one too. On the 68030 the beam is
            // still at the top of the screen here: the colour goes with the swap.
            if self.fade == Fade::Still {
                self.colours.copper |= !display.touch(&mut self.colours.program, bloom::RARE_SLOT, rgb);
            }
        }
    }
}
