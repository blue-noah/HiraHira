//! What the cartridge keeps when the MSX is off (ADR 0047): the settings and the best scores, in the flash
//! of an ASCII16-X. On any other cartridge nothing is ever written.
//!
//! The last 128 KB of the game's own ROM are two sectors of 64 KB. A [`Record`] has 256 bytes, and each save
//! writes a new one after the last: a flash cannot write twice in the same place without erasing the whole
//! sector. Only when a sector is full the other one is erased and goes on from there, so the newest record is
//! never at risk, even if the power goes at the worst moment. All of it is in the far bank.

use crate::vdp::Part;

unsafe extern "C" {
    /// Whether the ROM is in an ASCII16-X (flash.s).
    fn flash_found() -> u8;
    /// Does `job` with the interrupts off: whether the flash has done it.
    fn flash_run(job: *const Job) -> u8;
}

#[repr(C)]
struct Job {
    bank: u8,
    erases: u8,
    to: u16,
    from: *const u8,
}

/// The first bank of the two sectors, four banks each (the Makefile leaves them blank).
const FIRST_BANK: u8 = 56;
/// The records of a sector: those in the first half of each bank. A write to the second half would change
/// the banks too.
const PLACES: u8 = 128;
/// After so many records that do not read back as written, the flash is not to be trusted.
const TRIES: u8 = 4;
const SIGNATURE: [u8; 2] = *b"HH";
const LENGTH: usize = size_of::<Record>();

/// What is kept. `player/index.html` reads its first eight bytes.
#[repr(C)]
#[derive(Clone)]
pub struct Record {
    signature: [u8; 2],
    /// Of all that comes after it.
    sum: [u8; 2],
    /// Grows by one at each record.
    turn: u32,
    /// The settings: the varieties, the pace, whether the sound is off and whether the music is alone.
    pub blossoms: u8,
    pub pace: u8,
    pub muted: bool,
    pub alone: bool,
    /// The day of the table of today's garden.
    pub day: u8,
    pub month: u8,
    pub year: u16,
    pub scores: [[u32; 10]; 6],
}
const _: () = assert!(LENGTH == 256);

impl Record {
    /// One that no cartridge has, for the settings and the scores.
    pub const EMPTY: Self = Self {
        signature: SIGNATURE,
        sum: [0; 2],
        turn: 0,
        blossoms: 0,
        pace: 0,
        muted: false,
        alone: false,
        day: 0,
        month: 0,
        year: 0,
        scores: [[0; 10]; 6],
    };

    fn bytes(&self) -> &[u8; LENGTH] {
        // SAFETY: as long as the record, which has no padding: its fields fill the 256 bytes.
        unsafe { &*core::ptr::from_ref(self).cast() }
    }

    /// Two sums, of the bytes and of the first sum, which a change of place changes too.
    fn summed(&self) -> [u8; 2] {
        let (mut one, mut two) = (0x5A_u8, 0_u8);
        for &byte in &self.bytes()[4..] {
            one = one.wrapping_add(byte);
            two = two.wrapping_add(one);
        }
        [one, two]
    }
}

/// Where the next record goes, if the cartridge keeps them.
pub struct Cartridge {
    keeps: bool,
    sector: u8,
    place: u8,
    turn: u32,
}

impl Cartridge {
    pub const fn new() -> Self {
        Self { keeps: false, sector: 0, place: 0, turn: 0 }
    }

    /// Whether what is saved stays when the MSX is off.
    pub const fn keeps(&self) -> bool {
        self.keeps
    }

    /// Looks at the cartridge, and puts the newest good record in `record`: whether there is one.
    pub fn open(&mut self, record: &mut Record) -> bool {
        // SAFETY: a routine of page 1, which puts the code's bank back.
        self.keeps = unsafe { flash_found() } != 0;
        let mut found = false;
        if !self.keeps {
            return found;
        }
        for sector in 0..2 {
            // From the last one back: the first good one is the sector's newest.
            let mut after = PLACES;
            let mut place = PLACES;
            while place > 0 {
                place -= 1;
                if is_blank(sector, place) {
                    after = place;
                    continue;
                }
                let read = read(sector, place);
                if read.signature != SIGNATURE || read.sum != read.summed() {
                    continue;
                }
                if !found || read.turn > self.turn {
                    found = true;
                    (self.sector, self.place, self.turn) = (sector, after, read.turn);
                    record.clone_from(&read);
                }
                break;
            }
            if !found && sector == 0 {
                self.place = after;
            }
        }
        found
    }

    /// Writes `record` after the last one and reads it back. If the flash fails, nothing is kept from now on.
    pub fn save(&mut self, record: &mut Record) {
        if !self.keeps {
            return;
        }
        self.turn += 1;
        record.signature = SIGNATURE;
        record.turn = self.turn;
        record.sum = record.summed();
        for _ in 0..TRIES {
            if self.place >= PLACES {
                self.sector ^= 1;
                self.place = 0;
                if !run(&Job { erases: 1, ..job(self.sector, 0, record) }) {
                    break;
                }
            }
            let place = self.place;
            self.place += 1;
            if run(&job(self.sector, place, record)) && read(self.sector, place).bytes() == record.bytes() {
                return;
            }
        }
        self.keeps = false;
    }
}

fn run(job: &Job) -> bool {
    // SAFETY: a bank of the two sectors, on a cartridge where `flash_found` has found the flash; the record is
    // in the RAM, and so is the routine while the flash works.
    unsafe { flash_run(job) != 0 }
}

/// The job that writes `record`.
fn job(sector: u8, place: u8, record: &Record) -> Job {
    let Part { bank, address, .. } = part(sector, place);
    Job { bank, erases: 0, to: address, from: record.bytes().as_ptr() }
}

/// Where a record is: 32 in the first half of each bank.
fn part(sector: u8, place: u8) -> Part {
    Part {
        bank: FIRST_BANK + 4 * sector + (place >> 5),
        address: 0x8000 | u16::from(place & 31) << 8,
        length: LENGTH as u16,
    }
}

/// Whether nothing has been written in a place: a record's first byte is written first.
fn is_blank(sector: u8, place: u8) -> bool {
    let mut start = [0; 32];
    part(sector, place).read(&mut start);
    start[0] == 0xFF
}

fn read(sector: u8, place: u8) -> Record {
    let mut record = Record::EMPTY;
    let from = part(sector, place);
    for at in 0..8 {
        // SAFETY: 32 bytes of the record, of which any value is good but for the two `bool`s, which come from
        // a record whose sums are right, or are not looked at.
        let to = unsafe { &mut *core::ptr::from_mut(&mut record).cast::<[u8; 32]>().add(at) };
        Part { address: from.address + 32 * at as u16, ..from }.read(to);
    }
    record
}
