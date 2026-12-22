//! The living colours (ADR 0037): the light that runs slowly over the painting.
//!
//! The converter has worked out when each colour of the palette changes and to what
//! (`crates/hirahira_assets/src/msx/living.rs`, where the format is): here the changes are only read
//! and sent when their time comes. Only the frames with little else to do
//! send them: when the game is busy the wave slows down, and then catches up.

use crate::screen::assets;
use crate::vdp;

const CHUNK: usize = 32;
/// The bytes of a change, and where the last of a chunk begins.
const CHANGE: usize = 5;
const LAST: usize = (CHUNK / CHANGE - 1) * CHANGE;
/// The changes of a frame at most.
const MOST: u8 = 2;

pub struct Living {
    season: u8,
    /// The changes in hand, the number of their chunk, and where the next one is.
    chunk: [u8; CHUNK],
    number: u8,
    at: usize,
    /// The ticks since the last change.
    ticks: u8,
}

impl Living {
    pub const fn new() -> Self {
        Self { season: 0, chunk: [0; CHUNK], number: 0, at: 0, ticks: 0 }
    }

    /// The palette is that of `season`, as it was painted: the wave starts.
    pub fn start(&mut self, season: u8) {
        self.season = season;
        self.number = 0;
        self.ticks = 0;
        self.read();
    }

    #[optimize(size)]
    #[inline(never)]
    fn read(&mut self) {
        let blocks = (assets::LIVING.length >> 8) as u8;
        let mut part = assets::LIVING.block(self.season * blocks + (self.number >> 3));
        part.address += u16::from(self.number & 7) * CHUNK as u16;
        part.read(&mut self.chunk);
        self.at = 0;
    }

    /// `ticks` more have passed.
    pub const fn pass(&mut self, ticks: u8) {
        self.ticks = self.ticks.saturating_add(ticks);
    }

    /// Changes the colours whose time has come: whether there were any.
    #[inline(never)]
    pub fn step(&mut self) -> bool {
        let mut any = false;
        for _ in 0..MOST {
            let wait = self.chunk[self.at];
            if self.ticks < wait {
                break;
            }
            any = true;
            self.ticks -= wait;
            let entry = self.chunk[self.at + 1];
            if entry == 0 {
                self.number = 0;
                self.read();
                break;
            }
            vdp::colour(entry, &self.chunk[self.at + 2..]);
            self.at += CHANGE;
            if self.at > LAST {
                self.number += 1;
                self.read();
                break;
            }
        }
        any
    }
}
