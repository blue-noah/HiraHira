//! The season assets from disk: the painting, the flower sheet and the flowers for the sprites of
//! one season, read from `HiraHira.dat` next to the executable ([`crate::assets`]).
//!
//! In the executable the four paintings and their sheets weighed 640 KB, and on the stock A1200,
//! without Fast RAM, they all sat in Chip RAM: with the screen open, 21 KB were left free. Now
//! there is a single block, as large as the largest season, which holds one season at a time: the
//! one to paint and, as soon as it is painted, the next one, read while the game runs.
//!
//! Reading the next one does not stop the game: the AmigaDOS packets, `ACTION_SEEK` and then
//! `ACTION_READ`, are sent to the file's handler without waiting for the reply, and every field
//! the game looks whether it has arrived ([`Loader::poll`]). The handler and trackdisk.device work
//! in their own tasks, and the game keeps almost all the CPU. Only at the start, or if the season
//! comes before it has been read, does the game wait ([`Loader::wait`]).
//!
//! After the block, the head of the painting on screen, with its sizes and its colours: it serves
//! the whole season, even when the next season is already arriving in the block
//! ([`Loader::keep_head`]).
//!
//! The words of the service ema are read once, into memory of their own, after the first painting
//! and before the next season ([`Loader::want_words`]).

use crate::assets;
use crate::extras::Extras;
use crate::sys::dos::Dos;
use crate::sys::{Ptr, exec, offsets, peek32, poke16, poke32};

const ACTION_READ: u32 = 82;
const ACTION_SEEK: u32 = 1008;
const OFFSET_BEGINNING: u32 = u32::MAX;
/// The size of the message in the packet, for `mn_Length`.
#[allow(clippy::cast_possible_truncation, reason = "68 bytes")]
const MESSAGE_LENGTH: u16 = offsets::STANDARD_PACKET_SIZE as u16;
/// The bytes of the head of a painting, sizes and colours without the pixels: 912 in the garden paintings.
const HEAD_BYTES: u32 = 1024;
/// Where, in the head, the size of the packed pixels is.
const PACKED_AT: usize = 20;

/// What the packet does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing in flight.
    Idle,
    /// Moves to the start of what is read.
    Seek,
    /// Reads.
    Read,
}

/// An open file read without waiting: a packet at a time, `ACTION_SEEK` and then `ACTION_READ`,
/// sent to the file's handler, and looked for every field ([`Reader::poll`]). The seasons of the
/// first disk ([`Loader`]) and the extras of the second ([`crate::extras`]) use it.
#[derive(Debug)]
pub struct Reader {
    dos: Dos,
    file: u32,
    port: Ptr,
    packet: Ptr,
    step: Step,
}

impl Reader {
    /// The reader of open file `file`, which from now on is its own: none if the port or the
    /// packet are missing, and then the file is closed.
    pub fn new(dos: Dos, file: u32) -> Option<Self> {
        let reader = Self {
            dos,
            file,
            port: exec::create_msg_port(),
            packet: exec::alloc_mem(offsets::STANDARD_PACKET_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR),
            step: Step::Idle,
        };
        (reader.file != 0 && !reader.port.is_null() && !reader.packet.is_null()).then_some(reader)
    }

    /// What is in flight.
    #[must_use]
    pub const fn step(&self) -> Step {
        self.step
    }

    /// Moves to byte `offset` of the file from its start.
    pub fn seek(&mut self, offset: u32) {
        self.send(Step::Seek, offset, OFFSET_BEGINNING);
    }

    /// Reads `length` bytes into `buffer`.
    ///
    /// # Safety
    ///
    /// `buffer` holds `length` bytes and is not touched until the packet comes back.
    pub unsafe fn read(&mut self, buffer: Ptr, length: u32) {
        self.send(Step::Read, buffer as u32, length);
    }

    /// If the packet has come back: the step it made and its result, and nothing is in flight.
    pub fn poll(&mut self) -> Option<(Step, u32)> {
        if self.step == Step::Idle {
            return None;
        }
        // SAFETY: our port; only our packet arrives there.
        if unsafe { exec::get_msg(self.port) }.is_null() {
            return None;
        }
        // SAFETY: the packet has come back: it is ours again.
        let result = unsafe { peek32(self.packet, offsets::PACKET_RES1) };
        let step = core::mem::replace(&mut self.step, Step::Idle);
        Some((step, result))
    }

    /// Waits for the packet in flight, if there is one: the step it made and its result.
    pub fn wait(&mut self) -> Option<(Step, u32)> {
        while self.step != Step::Idle {
            if let Some(done) = self.poll() {
                return Some(done);
            }
            // SAFETY: our port, with the packet in flight.
            unsafe { exec::wait_port(self.port) };
        }
        None
    }

    /// Sends the packet for step `step`, with the two arguments after the file.
    fn send(&mut self, step: Step, second: u32, third: u32) {
        let packet = self.packet;
        // SAFETY: the file is open: from the BPTR the FileHandle, with the handler's port and its
        // argument; the packet is ours and not in flight.
        unsafe {
            let handle = (self.file << 2) as Ptr;
            let handler = peek32(handle, offsets::FILE_HANDLE_TYPE) as Ptr;
            poke32(packet, offsets::MESSAGE_NAME, packet.add(offsets::PACKET) as u32);
            poke32(packet, offsets::MESSAGE_REPLY_PORT, self.port as u32);
            poke16(packet, offsets::MESSAGE_LENGTH, MESSAGE_LENGTH);
            poke32(packet, offsets::PACKET_LINK, packet as u32);
            poke32(packet, offsets::PACKET_PORT, self.port as u32);
            let action = if step == Step::Seek { ACTION_SEEK } else { ACTION_READ };
            poke32(packet, offsets::PACKET_TYPE, action);
            poke32(packet, offsets::PACKET_ARG1, peek32(handle, offsets::FILE_HANDLE_ARG1));
            poke32(packet, offsets::PACKET_ARG2, second);
            poke32(packet, offsets::PACKET_ARG3, third);
            self.step = step;
            exec::put_msg(handler, packet);
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.wait();
        // SAFETY: all ours, no packet in flight.
        unsafe {
            if self.file != 0 {
                self.dos.close(self.file);
            }
            if !self.packet.is_null() {
                exec::free_mem(self.packet, offsets::STANDARD_PACKET_SIZE);
            }
            if !self.port.is_null() {
                exec::delete_msg_port(self.port);
            }
        }
    }
}

/// The words of the service ema ([`assets::SERVICE_OFFSET`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Words {
    /// Not asked for yet, or no memory for them yet.
    Later,
    /// To be read as soon as the packet in flight comes back.
    Wanted,
    /// On their way, with the packet of this step.
    Seek,
    Read,
    /// Arrived.
    Ready,
    /// They could not be read: the service ema does not open.
    Missing,
}

/// The data file, read with [`Reader`], and the season block; and the extras of the second disk,
/// if they were found ([`Loader::find_extras`]).
#[derive(Debug)]
pub struct Loader {
    reader: Reader,
    extras: Option<Extras>,
    buffer: Ptr,
    size: u32,
    /// The season in the block, or on its way, and whether all of it has arrived.
    season: Option<usize>,
    ready: bool,
    /// How many of its bytes have arrived: two pieces first ([`PIECES`]), from whose arrivals the
    /// loader tells how fast the disk reads without the wait for the first bytes, then all
    /// the rest with one packet, as fast as one read of the whole: smaller pieces cost a turn of
    /// the floppy each.
    arrived: u32,
    words: Words,
    /// Their memory, [`assets::SERVICE_BYTES`] long, or null.
    words_at: Ptr,
}

/// The bytes of the first two pieces of a season: under a second each from a floppy.
const PIECES: [u32; 2] = [8 * 1024, 16 * 1024];

/// Why the seasons cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The file, or the memory, is missing.
    Open,
    /// The file is short or broken.
    Read,
}

impl Loader {
    /// Opens `HiraHira.dat` in the executable's folder and prepares the block, in the memory there
    /// is: Fast RAM if there is some, otherwise Chip RAM.
    pub fn open(dos: Dos) -> Result<Self, Problem> {
        let file = dos.open_old(b"PROGDIR:HiraHira.dat\0");
        let reader = Reader::new(dos, file).ok_or(Problem::Open)?;
        let size = assets::SEASON_BYTES;
        let buffer = exec::alloc_mem(size + HEAD_BYTES, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        if buffer.is_null() {
            return Err(Problem::Open);
        }
        Ok(Self {
            reader,
            extras: None,
            buffer,
            size,
            season: None,
            ready: false,
            arrived: 0,
            words: Words::Later,
            words_at: core::ptr::null_mut(),
        })
    }

    /// The loader's theme and all the game's sounds (ADR 0036): `HiraHira.snd`, next to the
    /// executable, read whole before anything else and handed to Paula, which starts the theme
    /// with seed `seed`. False if it is missing or does not play: the game is silent.
    pub fn start_sounds(&self, seed: u32) -> bool {
        const MOST: u32 = 16 * 1024;
        let dos = self.reader.dos;
        let file = dos.open_old(b"PROGDIR:HiraHira.snd\0");
        if file == 0 {
            return false;
        }
        let buffer = exec::alloc_if_free(MOST, exec::MEMF_PUBLIC);
        let mut on = false;
        if !buffer.is_null() {
            // SAFETY: the file is open, without packets in flight, and the buffer holds MOST bytes.
            let read = unsafe { dos.read(file, buffer, MOST) };
            if read > 0 && read < MOST {
                // SAFETY: the bytes just read.
                let bytes = unsafe { core::slice::from_raw_parts(buffer, read as usize) };
                on = crate::paula::start(bytes, seed);
            }
            // SAFETY: allocated above; Paula keeps its own copy, unpacked in Chip RAM.
            unsafe { exec::free_mem(buffer, MOST) };
        }
        // SAFETY: opened above, no longer used.
        unsafe { dos.close(file) };
        on
    }

    /// Looks for the extras of the second disk ([`crate::extras`]), with `images` bytes of Chip
    /// RAM for their frames: after the first season of disk 1 has arrived.
    pub fn find_extras(&mut self, images: u32) -> Option<&mut Extras> {
        self.extras = Extras::find(self.reader.dos, images);
        self.extras.as_mut()
    }

    /// Reads `buffer.len()` bytes of `HiraHira.dat` from byte `offset` into `buffer`, from a second
    /// handle of the file, waiting for them. False if they cannot be read. For the head of the
    /// loader's file ([`crate::fubuki`]), before a season is on its way: the file's handler serves
    /// one packet at a time, and a read here waits for the one in flight.
    pub fn read_at(&self, offset: u32, buffer: &mut [u8]) -> bool {
        self.read_pieces(&mut [(offset, buffer)])
    }

    /// Reads, as [`Loader::read_at`] does, each piece of `pieces`, from its byte of `HiraHira.dat`
    /// into its buffer, all from the same second handle: for the sections of the loader
    /// ([`crate::fubuki`]). False if one of them cannot be read.
    pub fn read_pieces(&self, pieces: &mut [(u32, &mut [u8])]) -> bool {
        let dos = self.reader.dos;
        let Some(mut reader) = Reader::new(dos, dos.open_old(b"PROGDIR:HiraHira.dat\0")) else {
            return false;
        };
        pieces.iter_mut().all(|(offset, buffer)| {
            let Ok(length) = u32::try_from(buffer.len()) else {
                return false;
            };
            reader.seek(*offset);
            if !matches!(reader.wait(), Some((Step::Seek, result)) if result != u32::MAX) {
                return false;
            }
            // SAFETY: `buffer` holds `length` bytes and is ours until the packet comes back, which
            // is waited for here.
            unsafe { reader.read(buffer.as_mut_ptr(), length) };
            matches!(reader.wait(), Some((Step::Read, result)) if result == length)
        })
    }

    /// The words of the service ema, into memory of their own: read before the next season
    /// ([`Loader::start`]), between two of its pieces ([`Loader::next`]), or when D wants them
    /// ([`Loader::words`]). Asked for once the first season has arrived, so that it does not wait
    /// for them, and again once the loader of ADR 0036 has closed, if there was no memory for
    /// them while it was open. Reading them when D was pressed, with a second handle of the file,
    /// waited for the season on its way: the file's handler serves one packet at a time, and from
    /// a floppy the rest of a season takes about 12 s, during which the game stood still. Asked
    /// for only after the loader had closed, they came behind the first pieces of the next
    /// season and the sway frames of the second disk, up to 5 s after the game appeared. Only if
    /// `spare` bytes stay free after them in the largest block: with the loader open, the stock
    /// A1200 with AROS has the least Chip RAM left (ADR 0036, 0037).
    pub fn want_words(&mut self, spare: u32) {
        if self.words != Words::Later
            || exec::avail_mem(exec::MEMF_PUBLIC | exec::MEMF_LARGEST) < assets::SERVICE_BYTES + spare
        {
            return;
        }
        // From the top, so that they do not split the loader's memory when it is given back.
        self.words_at = exec::alloc_mem(assets::SERVICE_BYTES, exec::MEMF_PUBLIC | exec::MEMF_REVERSE);
        if !self.words_at.is_null() {
            self.words = Words::Wanted;
        }
    }

    /// The words of the service ema ([`assets::SERVICE_OFFSET`]): waited for if they are on their
    /// way, which happens only in the first seconds of the game, or read now; none if they are
    /// not there.
    pub fn words(&mut self) -> Option<&'static [u8]> {
        self.want_words(0);
        loop {
            match self.words {
                Words::Later | Words::Ready | Words::Missing => break,
                Words::Wanted if self.reader.step() == Step::Idle => self.seek_words(),
                _ => match self.reader.wait() {
                    Some(done) => self.next(done),
                    None => self.words = Words::Missing,
                },
            }
        }
        // SAFETY: their memory, ours as long as the loader, all arrived; no packet writes there
        // again.
        (self.words == Words::Ready)
            .then(|| unsafe { core::slice::from_raw_parts(self.words_at, assets::SERVICE_BYTES as usize) })
    }

    /// The extras of the second disk, if they were found.
    pub const fn extras(&mut self) -> Option<&mut Extras> {
        self.extras.as_mut()
    }

    /// Season `season`, all of it in the block: the one arriving, or read now.
    pub fn wait(&mut self, season: usize) -> Result<&[u8], Problem> {
        if self.season != Some(season) {
            self.finish();
            self.start(season);
        }
        while !self.ready {
            if self.reader.step() == Step::Idle {
                return Err(Problem::Read);
            }
            if let Some(done) = self.reader.wait() {
                self.next(done);
            }
        }
        Ok(self.bytes())
    }

    /// Whether season `season` has all arrived, reading it if it is not on its way: false while it
    /// arrives, without waiting.
    ///
    /// # Errors
    ///
    /// [`Problem::Read`] if it cannot be read.
    pub fn arrived(&mut self, season: usize) -> Result<bool, Problem> {
        if self.season != Some(season) {
            self.finish();
            self.start(season);
        }
        self.poll();
        if !self.ready && self.reader.step() == Step::Idle {
            return Err(Problem::Read);
        }
        Ok(self.ready)
    }

    /// The bytes of the season on its way that have arrived, and how many it has.
    #[must_use]
    pub fn progress(&self) -> (u32, u32) {
        (self.arrived, self.season.map_or(0, assets::season_bytes))
    }

    /// True if a packet is in flight, of the seasons or of the extras: until it comes back the
    /// game keeps the system, which reads ([`crate::bare`]).
    #[must_use]
    pub fn reading(&self) -> bool {
        self.reader.step() != Step::Idle || self.extras.as_ref().is_some_and(Extras::reading)
    }

    /// Starts reading season `season`, if it is not there already and nothing else is being read;
    /// first the words of the service ema, if they are wanted ([`Loader::want_words`]).
    pub fn start(&mut self, season: usize) {
        if self.reader.step() != Step::Idle || self.season == Some(season) {
            return;
        }
        self.season = Some(season);
        self.ready = false;
        self.arrived = 0;
        if self.words == Words::Wanted {
            self.seek_words();
        } else {
            self.reader.seek(assets::season_offset(season));
        }
    }

    /// Moves to the words of the service ema, to read them: nothing else is in flight. Out of the
    /// seasons' code ([`Loader::words_next`]).
    #[cold]
    #[inline(never)]
    fn seek_words(&mut self) {
        self.words = Words::Seek;
        self.reader.seek(assets::SERVICE_OFFSET);
    }

    /// If the packet has come back, the next step.
    pub fn poll(&mut self) {
        if let Some(done) = self.reader.poll() {
            self.next(done);
        }
    }

    /// The piece to read after `arrived` bytes of `total`: the two small ones, then the rest.
    const fn piece(arrived: u32, total: u32) -> u32 {
        let piece = if arrived == 0 {
            PIECES[0]
        } else if arrived == PIECES[0] {
            PIECES[1]
        } else {
            total
        };
        if piece < total - arrived { piece } else { total - arrived }
    }

    /// After step `step` with result `result`: the pieces after the seek, one after the other, or
    /// the season arrived.
    fn next(&mut self, (step, result): (Step, u32)) {
        if matches!(self.words, Words::Seek | Words::Read) {
            self.words_next(step, result);
            return;
        }
        let season = self.season.unwrap_or(0);
        let total = assets::season_bytes(season);
        let piece = Self::piece(self.arrived, total);
        match step {
            Step::Seek if result != u32::MAX => self.read_piece(piece),
            Step::Read if result == piece => {
                self.arrived += piece;
                if self.words == Words::Wanted {
                    // The words between two pieces; then the season goes on.
                    self.ready = self.arrived == total;
                    self.seek_words();
                } else if self.arrived == total {
                    self.ready = true;
                } else {
                    self.read_piece(Self::piece(self.arrived, total));
                }
            }
            _ => self.season = None,
        }
    }

    /// After step `step` of the words with result `result`: the words read after the seek, then
    /// the season on its way from where it was, if one is.
    #[cold]
    #[inline(never)]
    fn words_next(&mut self, step: Step, result: u32) {
        if self.words == Words::Seek && step == Step::Seek && result != u32::MAX {
            self.words = Words::Read;
            // SAFETY: their memory, SERVICE_BYTES long, written only by this packet, ours until it
            // comes back.
            unsafe { self.reader.read(self.words_at, assets::SERVICE_BYTES) };
            return;
        }
        let read = self.words == Words::Read && step == Step::Read && result == assets::SERVICE_BYTES;
        self.words = if read { Words::Ready } else { Words::Missing };
        if let Some(season) = self.season
            && !self.ready
        {
            self.reader.seek(assets::season_offset(season) + self.arrived);
        }
    }

    /// Reads the next `length` bytes of the season, after those arrived.
    fn read_piece(&mut self, length: u32) {
        // SAFETY: the block holds the largest season and is not read until it arrives; the piece
        // ends inside the season.
        unsafe { self.reader.read(self.buffer.add(self.arrived as usize), length) };
    }

    /// Waits for the packet in flight to come back, without starting anything else.
    fn finish(&mut self) {
        while let Some(done) = self.reader.wait() {
            self.next(done);
        }
    }

    /// The bytes of the season in the block, without tying them to the loader's borrow.
    ///
    /// # Safety
    ///
    /// The season has arrived ([`Loader::wait`]) and the bytes are no longer used after the next
    /// [`Loader::start`] or [`Loader::wait`], which write into the block.
    pub unsafe fn season(&self) -> &'static [u8] {
        let bytes = self.bytes();
        // SAFETY: the block lives as long as the loader; the caller promises the rest.
        unsafe { core::slice::from_raw_parts(bytes.as_ptr(), bytes.len()) }
    }

    /// Copies the first `length` bytes of the season, the head of its painting, after the block,
    /// with the size of the pixels set to zero: the pixels do not come with it. False if the head
    /// does not fit.
    pub fn keep_head(&mut self, length: usize) -> bool {
        if length > HEAD_BYTES as usize || length < PACKED_AT + 4 || self.bytes().len() < length {
            return false;
        }
        // SAFETY: the block is ours, `size` long plus the head, and no packet writes into it: the
        // season has arrived and has at least `length` bytes.
        unsafe {
            let head = self.buffer.add(self.size as usize);
            core::ptr::copy_nonoverlapping(self.buffer, head, length);
            head.add(PACKED_AT).cast::<[u8; 4]>().write([0; 4]);
        }
        true
    }

    /// The head of the painting on screen, from [`Loader::keep_head`].
    #[must_use]
    pub fn head(&self) -> &[u8] {
        // SAFETY: the head after the block, ours; the packets write only into the block.
        unsafe { core::slice::from_raw_parts(self.buffer.add(self.size as usize), HEAD_BYTES as usize) }
    }

    fn bytes(&self) -> &[u8] {
        let length = self.season.map_or(0, assets::season_bytes);
        // SAFETY: the block is ours, `size` long, and no packet writes into it.
        unsafe { core::slice::from_raw_parts(self.buffer, length.min(self.size) as usize) }
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.finish();
        // SAFETY: ours, no packet in flight: the reader closes the file after this.
        unsafe {
            exec::free_mem(self.buffer, self.size + HEAD_BYTES);
            if !self.words_at.is_null() {
                exec::free_mem(self.words_at, assets::SERVICE_BYTES);
            }
        }
    }
}
