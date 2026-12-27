//! The game: a state machine that advances one tick at a time.

use crate::board::{Board, CellMask, Search};
use crate::events::{Event, Events};
use crate::geometry::{COLUMNS, Column, Position, Row};
use crate::input::{Buttons, Commands, InputTracker};
use crate::pair::{Pair, PairKinds};
use crate::random::Random;
use crate::rules::{Rules, RulesError};
use crate::variety::{Cell, Variety};

/// The phase of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// On the next tick a new pair comes in.
    Spawning,
    /// The player controls the pair.
    Playing(Pair),
    /// The floating blossoms are falling.
    Settling,
    /// A gust is carrying these cells away.
    Clearing(CellMask),
    /// The field is full: a gust sweeps it and the season ends.
    Sweeping,
}

/// The progress of the current step, to animate between one tick and the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Ticks elapsed.
    pub elapsed: u16,
    /// Total ticks of the step.
    pub total: u16,
}

/// The waiting pairs: the next one and those visible in the preview.
const QUEUE_LEN: usize = 3;

/// An endless single-player game.
#[derive(Clone, Debug)]
pub struct Game {
    rules: Rules,
    board: Board,
    search: Search,
    random: Random,
    input: InputTracker,
    phase: Phase,
    queue: [PairKinds; QUEUE_LEN],
    timer: u16,
    lock_timer: u16,
    lock_resets: u8,
    chain: u8,
    score: u32,
    seasons_passed: u16,
    chains_this_season: u16,
    pieces: u32,
    /// The ticks per row at this number of pieces: they change only when a pair locks, and each
    /// time they cost a 32-bit division, a call on the Z80 of the MSX.
    ticks_per_row: u16,
    /// How much the garden has grown this season.
    grown: u16,
    frost_pending: bool,
    /// Where the gust in progress leaves a rare blossom.
    meeting: Option<Position>,
    events: Events,
}

impl Game {
    /// A new game with these rules; the seed decides the sequence of blossoms.
    ///
    /// # Errors
    ///
    /// [`RulesError`] if the rules are inconsistent.
    pub fn new(rules: Rules, seed: u32) -> Result<Self, RulesError> {
        rules.validate()?;
        let mut random = Random::new(seed);
        let varieties = rules.varieties.active(0);
        let queue = [(); QUEUE_LEN].map(|()| random_kinds(&mut random, varieties));
        Ok(Self {
            ticks_per_row: rules.speed.ticks_per_row(0),
            rules,
            board: Board::empty(),
            search: Search::default(),
            random,
            input: InputTracker::default(),
            phase: Phase::Spawning,
            queue,
            timer: 0,
            lock_timer: 0,
            lock_resets: 0,
            chain: 0,
            score: 0,
            seasons_passed: 0,
            chains_this_season: 0,
            pieces: 0,
            grown: 0,
            frost_pending: false,
            meeting: None,
            events: Events::default(),
        })
    }

    /// Advances one tick with these buttons pressed and returns what happened.
    pub fn step(&mut self, buttons: Buttons) -> &Events {
        self.events.clear();
        let commands = self.input.commands(buttons, self.rules.auto_repeat);
        match self.phase {
            Phase::Spawning => self.spawn(),
            Phase::Playing(pair) => self.play(pair, commands),
            Phase::Settling => self.settle(),
            Phase::Clearing(mask) => self.clear(&mask),
            Phase::Sweeping => self.sweep(),
        }
        &self.events
    }

    /// The rules of the game.
    #[must_use]
    pub const fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The field.
    #[must_use]
    pub const fn board(&self) -> &Board {
        &self.board
    }

    /// The current phase.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// The next pairs; the first is the one that will come in.
    #[must_use]
    pub const fn next_pairs(&self) -> &[PairKinds] {
        &self.queue
    }

    /// The score.
    #[must_use]
    pub const fn score(&self) -> u32 {
        self.score
    }

    /// How many seasons have passed since the start of the game. The core does not know which season
    /// is shown: the presentation chooses it, from the arena and from this count (ADR 0022).
    #[must_use]
    pub const fn seasons_passed(&self) -> u16 {
        self.seasons_passed
    }

    /// The link of the current chain, zero if there is no chain.
    #[must_use]
    pub const fn chain(&self) -> u8 {
        self.chain
    }

    /// The pairs locked since the start of the game.
    #[must_use]
    pub const fn pieces(&self) -> u32 {
        self.pieces
    }

    /// Where the gust in progress leaves a rare blossom when it ends, if it does.
    #[must_use]
    pub const fn meeting(&self) -> Option<Position> {
        self.meeting
    }

    /// How much the garden of this season has grown, at most [`Rules::garden`].
    #[must_use]
    pub const fn grown(&self) -> u16 {
        self.grown
    }

    /// How many blossom varieties are in play now.
    #[must_use]
    pub fn varieties(&self) -> u8 {
        self.rules.varieties.active(self.seasons_passed)
    }

    /// The progress of the current step: the pair's descent by one row, the blossoms' fall
    /// by one row, the gust.
    #[must_use]
    pub fn progress(&self) -> Progress {
        let timing = self.rules.timing;
        let total = match self.phase {
            Phase::Spawning => 1,
            Phase::Playing(_) => self.fall_ticks_per_row(self.input_soft_drop()),
            Phase::Settling => timing.settle_ticks_per_row,
            Phase::Clearing(_) => timing.clear_ticks,
            Phase::Sweeping => timing.sweep_ticks,
        };
        Progress { elapsed: self.timer.min(total), total }
    }

    fn spawn(&mut self) {
        // A game with an end: after its last pair the field is swept as if it were full.
        if self.rules.pairs != 0 && self.pieces >= self.rules.pairs {
            return self.end_season();
        }
        let kinds = self.queue[0];
        self.queue.rotate_left(1);
        let varieties = self.varieties();
        self.queue[QUEUE_LEN - 1] = random_kinds(&mut self.random, varieties);
        if let Some(pair) = Pair::spawn(kinds).filter(|pair| pair.fits(&self.board)) {
            self.enter(Phase::Playing(pair));
            self.lock_timer = 0;
            self.lock_resets = 0;
            self.events.push(Event::PairSpawned);
        } else {
            self.end_season();
        }
    }

    fn end_season(&mut self) {
        self.enter(Phase::Sweeping);
        self.events.push(Event::SeasonOver);
    }

    fn play(&mut self, mut pair: Pair, commands: Commands) {
        let mut touched = false;
        if commands.shift != 0
            && let Some(shifted) = pair.shifted(commands.shift, 0, &self.board)
        {
            pair = shifted;
            touched = true;
            self.events.push(Event::PairShifted);
        }
        if let Some(rotation) = commands.rotation
            && let Some(rotated) = pair.rotated(rotation, &self.board)
        {
            pair = rotated;
            touched = true;
            self.events.push(Event::PairRotated);
        }
        if pair.rests(&self.board) {
            self.rest(pair, touched, commands.soft_drop);
        } else {
            self.fall(pair, commands.soft_drop);
        }
    }

    fn fall(&mut self, pair: Pair, soft_drop: bool) {
        self.lock_timer = 0;
        self.timer += 1;
        if self.timer >= self.fall_ticks_per_row(soft_drop) {
            self.timer = 0;
            self.phase = Phase::Playing(pair.shifted(0, -1, &self.board).unwrap_or(pair));
        } else {
            self.phase = Phase::Playing(pair);
        }
    }

    fn rest(&mut self, pair: Pair, touched: bool, soft_drop: bool) {
        self.timer = 0;
        if touched && self.lock_resets < self.rules.timing.max_lock_resets {
            self.lock_resets += 1;
            self.lock_timer = 0;
        }
        self.lock_timer += 1;
        if soft_drop || self.lock_timer > self.rules.timing.lock_delay_ticks {
            self.lock(pair);
        } else {
            self.phase = Phase::Playing(pair);
        }
    }

    fn lock(&mut self, pair: Pair) {
        pair.place(&mut self.board);
        let ticks_before = self.ticks_per_row;
        self.pieces += 1;
        self.ticks_per_row = self.rules.speed.ticks_per_row(self.pieces);
        self.events.push(Event::PairLocked);
        if self.ticks_per_row < ticks_before {
            self.events.push(Event::SpeedIncreased);
        }
        self.frost_pending = self.rules.frost.is_due(self.pieces);
        self.chain = 0;
        self.enter(Phase::Settling);
    }

    fn settle(&mut self) {
        self.timer += 1;
        if self.timer < self.rules.timing.settle_ticks_per_row {
            self.search.advance(&self.board);
            return;
        }
        self.timer = 0;
        if !self.search.at_rest() && self.board.drop_one_row() {
            self.search.restart();
        } else {
            self.resolve();
        }
    }

    fn resolve(&mut self) {
        let clears = self.search.finish(&self.board, self.rules.group_size);
        if !clears.mask.is_empty() {
            self.chain = self.chain.saturating_add(1);
            let points = self.rules.scoring.points(&clears, self.chain, self.rules.group_size);
            self.score = self.score.saturating_add(points);
            let rare = u16::from(clears.rare) * self.rules.rare;
            let growth = (u16::from(clears.blossoms) + rare) * u16::from(self.chain);
            if self.rules.rare != 0 {
                self.meeting = self.search.pollinated(&self.board, &clears.mask, self.rules.group_size);
            }
            self.grown = self.grown.saturating_add(growth).min(self.rules.garden);
            self.events.push(Event::Cleared {
                chain: self.chain,
                blossoms: clears.blossoms,
                frost: clears.frost,
                points,
            });
            if clears.rare > 0 {
                self.events.push(Event::RareGathered { count: clears.rare });
            }
            self.enter(Phase::Clearing(clears.mask));
            return;
        }
        if self.chain > 0 {
            self.end_chain();
        }
        if self.frost_pending {
            self.frost_pending = false;
            if self.drop_frost() > 0 {
                return;
            }
        }
        self.enter(Phase::Spawning);
    }

    fn end_chain(&mut self) {
        self.events.push(Event::ChainEnded { length: self.chain });
        self.chain = 0;
        self.chains_this_season += 1;
        let in_flower = self.rules.garden != 0 && self.grown == self.rules.garden;
        if in_flower || self.chains_this_season == self.rules.seasons.chains_per_season {
            self.advance_season();
        }
    }

    /// Puts the buds with frost in the hidden row, in random free columns.
    fn drop_frost(&mut self) -> u8 {
        let mut dropped = 0;
        for _ in 0..self.rules.frost.count {
            let free = free_hidden_columns(&self.board);
            let Some(column) = nth_column(&free, self.random.below(count(&free))) else {
                break;
            };
            self.board.set(hidden(column), Cell::Frost);
            dropped += 1;
        }
        if dropped > 0 {
            self.search.restart();
            self.events.push(Event::FrostDropped { count: dropped });
        }
        dropped
    }

    fn clear(&mut self, mask: &CellMask) {
        self.timer += 1;
        if self.timer >= self.rules.timing.clear_ticks {
            self.board.remove(mask);
            if let Some(position) = self.meeting.take() {
                self.board.set(position, Cell::Rare);
                self.events.push(Event::RareBorn);
            }
            self.enter(Phase::Settling);
        }
    }

    fn sweep(&mut self) {
        self.timer += 1;
        if self.timer >= self.rules.timing.sweep_ticks {
            self.board.clear();
            self.frost_pending = false;
            if self.rules.garden == 0 {
                self.advance_season();
            } else {
                self.grown /= 2;
            }
            self.enter(Phase::Spawning);
        }
    }

    fn advance_season(&mut self) {
        self.seasons_passed = self.seasons_passed.saturating_add(1);
        self.chains_this_season = 0;
        self.grown = 0;
        self.events.push(Event::SeasonChanged);
    }

    const fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.timer = 0;
        self.search.restart();
    }

    fn fall_ticks_per_row(&self, soft_drop: bool) -> u16 {
        let normal = self.ticks_per_row;
        if soft_drop { normal.min(self.rules.timing.soft_drop_ticks_per_row) } else { normal }
    }

    const fn input_soft_drop(&self) -> bool {
        self.input.is_held(Buttons::SOFT_DROP)
    }
}

fn random_kinds(random: &mut Random, varieties: u8) -> PairKinds {
    let pivot = Variety::from_index(random.below(varieties)).unwrap_or(Variety::First);
    let satellite = Variety::from_index(random.below(varieties)).unwrap_or(Variety::First);
    PairKinds { pivot, satellite }
}

const COLUMN_SLOTS: usize = COLUMNS as usize;

fn free_hidden_columns(board: &Board) -> [Option<Column>; COLUMN_SLOTS] {
    let mut free = [None; COLUMN_SLOTS];
    for (slot, index) in free.iter_mut().zip(0..COLUMNS) {
        *slot = Column::new(index).filter(|column| board.is_free(hidden(*column)));
    }
    free
}

#[allow(clippy::cast_possible_truncation, reason = "there are six columns")]
fn count(columns: &[Option<Column>]) -> u8 {
    columns.iter().flatten().count() as u8
}

fn nth_column(columns: &[Option<Column>], index: u8) -> Option<Column> {
    columns.iter().flatten().nth(usize::from(index)).copied()
}

const fn hidden(column: Column) -> Position {
    Position::new(column, Row::HIDDEN)
}

#[cfg(test)]
mod tests;
