//! The extras of the optional second disk, `HiraHira.ext` ([`crate::formats::Extras`]): today the
//! sway frames of the falling pair ([`crate::sway`]) and the sounds ([`crate::paula`]).
//!
//! **Where.** After the first season of disk 1 has arrived, the game looks for the file next to the
//! executable, `PROGDIR:`, as on a hard disk where both disks are copied into the same drawer, and
//! then on the volume `HiraHiraExtra:`, the second disk in any drive, DF1: for example. While it
//! looks, the process's requesters are off (`pr_WindowPtr` at -1, then put back): without the disk
//! AmigaDOS does not ask for it, the file is simply not there, and the game plays as with disk 1
//! alone. Then it reads the head and the table, a few hundred bytes, and keeps the sections it
//! knows whose base is the fingerprint of its own `.hhb` of that season. The sounds, about 7 KB,
//! it starts reading at once, while the screen opens, and they come first: the game opens Paula
//! when they have arrived, a few seconds later from the floppy. Without the second disk the game is
//! silent.
//!
//! **When.** A season's section is read while the game runs, like the seasons of disk 1
//! ([`crate::loader`]): at the season change the game asks for the new season's, and it arrives a
//! few seconds later from the floppy, at once from a hard disk. Until it has arrived, or if it never
//! arrives, the season has no sway: the game never waits for it. A single block, as big as the
//! largest section, holds one season at a time.
//!
//! **A drive with no disk.** Disk 1 stays in its drive, the game reads it during play: on a machine
//! with one floppy drive the second disk can be used only copied to a hard disk. While a packet of
//! the extras is in flight the requesters stay off, so that a second disk taken out of its drive
//! makes the read fail instead of asking for it behind the game's screen: then the seasons that
//! follow have no sway.

use crate::assets;
use crate::formats::{Entry, Extras as Head, Sway};
use crate::loader::{Reader, Step};
use crate::sys::dos::Dos;
use crate::sys::{Ptr, exec, offsets, peek32, poke32};

/// Where the game looks for the extras, in order.
const PLACES: [&[u8]; 2] = [b"PROGDIR:HiraHira.ext\0", b"HiraHiraExtra:HiraHira.ext\0"];
/// The bytes of the head and the table the game reads at most.
const TABLE_BYTES: usize = Head::HEAD + Head::ENTRY * Head::MOST as usize;
/// The most bytes of a section: more than the 47 KB of the sway frames of a season.
const MOST_BYTES: u32 = 256 * 1024;
/// What is being read when it is not a season's sway frames: the sounds.
const SOUNDS: usize = 4;

/// The requesters of the game's process, off while the extras are being looked for or read.
struct Quiet {
    process: Ptr,
    before: Option<u32>,
}

impl Quiet {
    const fn new() -> Self {
        Self { process: core::ptr::null_mut(), before: None }
    }

    /// No requesters from now on.
    fn on(&mut self) {
        if self.before.is_some() {
            return;
        }
        self.process = exec::this_task();
        // SAFETY: the game's task is a process, started from the shell or the Workbench.
        unsafe {
            self.before = Some(peek32(self.process, offsets::PROCESS_WINDOW_PTR));
            poke32(self.process, offsets::PROCESS_WINDOW_PTR, u32::MAX);
        }
    }

    /// The requesters as they were.
    fn off(&mut self) {
        if let Some(before) = self.before.take() {
            // SAFETY: the same process as in `on`.
            unsafe { poke32(self.process, offsets::PROCESS_WINDOW_PTR, before) };
        }
    }
}

/// The extras found: the file, the sway section of each season, the block of the one being read,
/// and the Chip RAM where the game unpacks its frames ([`Extras::images`]).
pub struct Extras {
    reader: Reader,
    sections: [Option<Entry>; 4],
    buffer: Ptr,
    size: u32,
    images: Ptr,
    images_size: u32,
    /// The season in the block, or on its way, and whether all of it has arrived.
    season: Option<usize>,
    ready: bool,
    /// The season of the packet in flight.
    flying: Option<usize>,
    quiet: Quiet,
    /// Where the file was found: 0 next to the executable, 1 on the volume.
    pub place: u32,
    /// The sounds' section and their block, until [`Extras::free_sounds`]; whether all of it has
    /// arrived.
    sounds_entry: Option<Entry>,
    sounds: Ptr,
    sounds_arrived: bool,
}

impl Extras {
    /// Looks for the extras and reads their table, and takes `images` bytes of Chip RAM for the
    /// frames: none if they are not there, are of another version, have no section for this
    /// game's seasons, or there is no memory for the blocks.
    pub fn find(dos: Dos, images: u32) -> Option<Self> {
        let mut quiet = Quiet::new();
        quiet.on();
        let found = PLACES.iter().zip(0..).find_map(|(name, place)| {
            let file = dos.open_old(name);
            (file != 0).then_some((file, place))
        });
        let extras = found.and_then(|(file, place)| Self::table(dos, file, place, images));
        quiet.off();
        extras
    }

    /// The extras in open file `file`, found in place `place`, from their table.
    fn table(dos: Dos, file: u32, place: u32, images_size: u32) -> Option<Self> {
        let mut table = [0_u8; TABLE_BYTES];
        // SAFETY: the file is ours and the buffer holds the bytes asked for.
        let read = unsafe { dos.read(file, table.as_mut_ptr(), u32::try_from(TABLE_BYTES).unwrap_or(0)) };
        let reader = Reader::new(dos, file)?;
        let table = table.get(..usize::try_from(read).ok()?)?;
        let head = Head::parse(table)?;
        let mut sections = [None; 4];
        let mut sounds = None;
        for index in 0..usize::from(head.entries) {
            let entry = head.entry(table, index)?;
            let season = usize::from(entry.season);
            if entry.kind == Entry::SOUNDS && entry.length <= MOST_BYTES {
                sounds = Some(entry);
            }
            if entry.kind == Entry::SWAY
                && season < 4
                && entry.base == assets::banks_print(season)
                && entry.length <= MOST_BYTES
            {
                sections[season] = Some(entry);
            }
        }
        let size = sections.iter().flatten().map(|entry| entry.length).max()?;
        let buffer = exec::alloc_mem(size, exec::MEMF_PUBLIC);
        if buffer.is_null() {
            return None;
        }
        let images = exec::alloc_mem(images_size, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if images.is_null() {
            // SAFETY: just allocated, with this size.
            unsafe { exec::free_mem(buffer, size) };
            return None;
        }
        let mut extras = Self {
            reader,
            sections,
            buffer,
            size,
            images,
            images_size,
            season: None,
            ready: false,
            flying: None,
            quiet: Quiet::new(),
            place,
            sounds_entry: sounds,
            sounds: core::ptr::null_mut(),
            sounds_arrived: false,
        };
        // The sounds first, while the game opens its screen: they arrive while it plays.
        if let Some(entry) = sounds {
            extras.sounds = exec::alloc_mem(entry.length, exec::MEMF_PUBLIC);
            extras.send();
        }
        Some(extras)
    }

    /// The sounds, `sounds.hha`, once they have all arrived.
    #[must_use]
    pub fn sounds(&self) -> Option<&[u8]> {
        let entry = self.sounds_entry?;
        // SAFETY: the block is ours, read whole, until `free_sounds`, which needs the borrow.
        (self.sounds_arrived && !self.sounds.is_null())
            .then(|| unsafe { core::slice::from_raw_parts(self.sounds, entry.length as usize) })
    }

    /// The sounds' block given back, once Paula has them, or if they cannot be read: none comes
    /// after.
    #[optimize(size)]
    pub fn free_sounds(&mut self) {
        if let Some(entry) = self.sounds_entry.take()
            && !self.sounds.is_null()
            && self.flying != Some(SOUNDS)
        {
            // SAFETY: ours, with this size, and no packet reads into it; nothing borrows it.
            unsafe { exec::free_mem(self.sounds, entry.length) };
            self.sounds = core::ptr::null_mut();
        }
    }

    /// The section of what `wanted` stands for: a season's sway frames, or the sounds.
    fn entry(&self, wanted: usize) -> Option<Entry> {
        if wanted == SOUNDS { self.sounds_entry } else { self.sections.get(wanted).copied().flatten() }
    }

    /// True if a packet is in flight.
    #[must_use]
    pub fn reading(&self) -> bool {
        self.reader.step() != Step::Idle
    }

    /// The bytes of the block.
    #[must_use]
    pub const fn size(&self) -> u32 {
        self.size
    }

    /// The Chip RAM for the frames, and its bytes.
    #[must_use]
    pub fn images(&self) -> (u32, u32) {
        (self.images as u32, self.images_size)
    }

    /// Starts reading the sway frames of season `season`: those in the block are no longer there.
    /// If a packet is still in flight, the season is read as soon as it comes back.
    pub fn start(&mut self, season: usize) {
        let season = season % 4;
        self.season = Some(season);
        self.ready = false;
        if self.reader.step() == Step::Idle {
            self.send();
        }
    }

    /// The first packet of what is wanted: the sounds, until they have arrived, then the season's
    /// sway frames, if it has a section.
    fn send(&mut self) {
        let sounds = !self.sounds.is_null() && !self.sounds_arrived && self.sounds_entry.is_some();
        let wanted = if sounds { Some(SOUNDS) } else { self.season };
        let Some(entry) = wanted.and_then(|wanted| self.entry(wanted)) else {
            return;
        };
        self.quiet.on();
        self.flying = wanted;
        self.reader.seek(entry.offset);
    }

    /// If the packet has come back, the next step: the read after the seek, the sounds or the
    /// season arrived, or the season asked for meanwhile.
    #[inline(never)]
    pub fn poll(&mut self) {
        let Some((step, result)) = self.reader.poll() else {
            return;
        };
        if self.flying == Some(SOUNDS) {
            match self.sounds_entry {
                Some(entry) if step == Step::Seek && result != u32::MAX => {
                    // SAFETY: the block holds the section and is not read until it arrives.
                    unsafe { self.reader.read(self.sounds, entry.length) };
                }
                Some(entry) if step == Step::Read && result == entry.length => self.sounds_arrived = true,
                // A read error, or a short file: no sound.
                _ => {
                    self.flying = None;
                    self.free_sounds();
                }
            }
            // Then the season's sway frames, if the game has asked for them.
            if self.reader.step() == Step::Idle {
                self.flying = None;
                self.send();
            }
        } else {
            let entry = self.season.and_then(|season| self.sections[season]);
            match entry {
                // The season changed while the packet was in flight: start again for the new one.
                Some(_) if self.flying != self.season => self.send(),
                Some(entry) if step == Step::Seek && result != u32::MAX => {
                    // SAFETY: the block holds the largest section and is not read until it arrives.
                    unsafe { self.reader.read(self.buffer, entry.length) };
                }
                Some(entry) if step == Step::Read && result == entry.length => self.ready = true,
                // A read error, or a short file: the disk is gone. No more sway.
                _ => self.season = None,
            }
        }
        if self.reader.step() == Step::Idle {
            self.flying = None;
            self.quiet.off();
        }
    }

    /// The sway frames of season `season`, if they have all arrived.
    #[must_use]
    #[inline(never)]
    pub fn sway(&self, season: usize) -> Option<Sway<'_>> {
        let entry = self.sections[season % 4]?;
        if !self.ready || self.season != Some(season % 4) {
            return None;
        }
        // SAFETY: the block is ours and the section has arrived whole; nothing writes into it until
        // the next `start`, which needs the borrow.
        let bytes = unsafe { core::slice::from_raw_parts(self.buffer, entry.length as usize) };
        Sway::parse(bytes)
    }
}

impl Drop for Extras {
    fn drop(&mut self) {
        // One packet at most is in flight: after it nothing else starts.
        let _ = self.reader.wait();
        self.flying = None;
        self.quiet.off();
        // SAFETY: ours, no packet in flight: the reader closes the file after this. The game no
        // longer shows the frames: the display is closed before.
        unsafe {
            exec::free_mem(self.buffer, self.size);
            exec::free_mem(self.images, self.images_size);
        }
        self.free_sounds();
    }
}
