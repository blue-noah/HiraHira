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
pub struct Record {
    pub signature: [u8; 2],
    /// Of all that comes after it.
    pub sum: [u8; 2],
    /// Grows by one at each record.
    pub turn: u32,
    /// The settings: the varieties, the pace, whether the sound is off and whether the music is alone.
    pub blossoms: u8,
    pub pace: u8,
    pub muted: u8,
    pub alone: u8,
    /// The day of the table of today's garden.
    pub day: u8,
    pub month: u8,
    pub year: u16,
    pub scores: [[u32; 10]; 6],
}
const _: () = assert!(LENGTH == 256);

impl Record {
    /// One without scores, all zeros: it needs no room in the ROM.
    pub const EMPTY: Self = Self {
        signature: [0; 2],
        sum: [0; 2],
        turn: 0,
        blossoms: 0,
        pace: 0,
        muted: 0,
        alone: 0,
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

    /// Looks at the cartridge, and puts the newest good record in `record`, which is of no use without one:
    /// whether there is.
    pub fn open(&mut self, record: &mut Record) -> bool {
        // SAFETY: a routine of page 1, which puts the code's bank back.
        self.keeps = unsafe { flash_found() } != 0;
        if !self.keeps {
            return false;
        }
        let mut newest = None;
        for sector in 0..2 {
            // From the last one back: the first good one is the sector's newest.
            let mut after = PLACES;
            for place in (0..PLACES).rev() {
                if is_blank(sector, place) {
                    after = place;
                } else if is_good(sector, place, record) {
                    if newest.is_none() || record.turn > self.turn {
                        newest = Some((sector, place));
                        (self.sector, self.place, self.turn) = (sector, after, record.turn);
                    }
                    break;
                }
            }
            if newest.is_none() && sector == 0 {
                self.place = after;
            }
        }
        // The other sector's may have come after it.
        newest.is_some_and(|(sector, place)| is_good(sector, place, record))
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
            if run(&job(self.sector, place, record)) && is_written(self.sector, place, record) {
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

/// Block `block` of 32 bytes of a record in the cartridge.
#[inline(never)]
fn read(sector: u8, place: u8, block: u8) -> [u8; 32] {
    let mut bytes = [0; 32];
    let from = part(sector, place);
    Part { address: from.address | u16::from(block) << 5, ..from }.read(&mut bytes);
    bytes
}

/// Whether nothing has been written in a place: a record's first byte is written first.
fn is_blank(sector: u8, place: u8) -> bool {
    read(sector, place, 0)[0] == 0xFF
}

/// Reads a record: whether it is whole.
#[inline(never)]
fn is_good(sector: u8, place: u8, record: &mut Record) -> bool {
    for block in 0..8 {
        // SAFETY: 32 of the record's 256 bytes, all numbers: any value is good.
        let to = unsafe { &mut *core::ptr::from_mut(record).cast::<[u8; 32]>().add(usize::from(block)) };
        *to = read(sector, place, block);
    }
    record.signature == SIGNATURE && record.sum == record.summed()
}

/// Whether the cartridge has `record` in a place.
fn is_written(sector: u8, place: u8, record: &Record) -> bool {
    (0..).zip(record.bytes().chunks_exact(32)).all(|(block, bytes)| read(sector, place, block) == *bytes)
}
