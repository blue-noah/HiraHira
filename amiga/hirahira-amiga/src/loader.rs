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
use crate::memory::Memory;
use crate::sys::dos::Dos;
use crate::sys::{Ptr, exec, offsets, peek32, poke16, poke32};
use crate::unpack::unpack;
use crate::{pictures, trace};

const ACTION_READ: u32 = 82;
const ACTION_SEEK: u32 = 1008;
const ACTION_FINDINPUT: u32 = 1005;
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
    /// Opens the file: the result is 0 if it is not there.
    Open,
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
    packet: Option<Memory>,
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
            packet: Memory::new(offsets::STANDARD_PACKET_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR),
            step: Step::Idle,
        };
        (reader.file != 0 && !reader.port.is_null() && reader.packet.is_some()).then_some(reader)
    }

    /// Opens file `name` of the program's folder with a packet, [`Step::Open`], without waiting: a
    /// floppy takes up to half a second to find a file. None if the packet cannot be sent.
    #[optimize(size)]
    pub fn open(dos: Dos, name: &[u8]) -> Option<Self> {
        // The packet, then the file's name as a BCPL string, on a long word.
        const NAME: usize = offsets::STANDARD_PACKET_SIZE.next_multiple_of(4);
        let lock = dos.program_dir();
        if lock == 0 {
            return None;
        }
        let packet = Memory::new(NAME + 1 + name.len(), exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        let mut reader = Self { dos, file: 0, port: exec::create_msg_port(), packet, step: Step::Idle };
        let bytes = reader.packet.as_mut()?.bytes_mut();
        bytes[NAME] = u8::try_from(name.len()).ok()?;
        bytes[NAME + 1..].copy_from_slice(name);
        let packet = reader.packet.as_ref()?.start();
        let handle = dos.alloc_file_handle();
        if handle.is_null() || reader.port.is_null() {
            if !handle.is_null() {
                // SAFETY: just made, and nothing opened with it.
                unsafe { dos.free_file_handle(handle) };
            }
            return None;
        }
        reader.file = handle as u32 >> 2;
        // SAFETY: the lock is a FileLock, whose handler takes the packet; the packet, the name
        // after it and the handle are ours until it comes back.
        unsafe {
            let handler = peek32((lock << 2) as Ptr, offsets::FILE_LOCK_TASK);
            poke32(handle, offsets::FILE_HANDLE_TYPE, handler);
            let name = packet.add(NAME) as u32 >> 2;
            reader.post(Step::Open, ACTION_FINDINPUT, handler as Ptr, [reader.file, lock, name]);
        }
        Some(reader)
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
        let result = unsafe { peek32(self.packet.as_ref()?.start(), offsets::PACKET_RES1) };
        let step = core::mem::replace(&mut self.step, Step::Idle);
        if step == Step::Open && result == 0 {
            let handle = (core::mem::take(&mut self.file) << 2) as Ptr;
            // SAFETY: the handle of `open`, with which the handler has opened nothing.
            unsafe { self.dos.free_file_handle(handle) };
        }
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

    /// Sends the packet for step `step`, with the two arguments after the file. Nothing if the file
    /// did not open: with no packet in flight whoever waits for it knows that it cannot be read.
    fn send(&mut self, step: Step, second: u32, third: u32) {
        if self.file == 0 {
            return;
        }
        let action = if step == Step::Seek { ACTION_SEEK } else { ACTION_READ };
        // SAFETY: the file is open: from the BPTR the FileHandle, with the handler's port and its
        // argument.
        unsafe {
            let handle = (self.file << 2) as Ptr;
            let handler = peek32(handle, offsets::FILE_HANDLE_TYPE) as Ptr;
            self.post(step, action, handler, [peek32(handle, offsets::FILE_HANDLE_ARG1), second, third]);
        }
    }

    /// Sends the packet `action` to `handler` for step `step`, with its three arguments.
    ///
    /// # Safety
    ///
    /// `handler` is a filesystem's port, and the arguments are the packet's, valid until it comes
    /// back.
    unsafe fn post(&mut self, step: Step, action: u32, handler: Ptr, arguments: [u32; 3]) {
        let Some(packet) = self.packet.as_ref().map(Memory::start) else {
            return;
        };
        // SAFETY: the packet is ours and not in flight; the rest as the caller guarantees.
        unsafe {
            poke32(packet, offsets::MESSAGE_NAME, packet.add(offsets::PACKET) as u32);
            poke32(packet, offsets::MESSAGE_REPLY_PORT, self.port as u32);
            poke16(packet, offsets::MESSAGE_LENGTH, MESSAGE_LENGTH);
            poke32(packet, offsets::PACKET_LINK, packet as u32);
            poke32(packet, offsets::PACKET_PORT, self.port as u32);
            poke32(packet, offsets::PACKET_TYPE, action);
            for (offset, argument) in
                [offsets::PACKET_ARG1, offsets::PACKET_ARG2, offsets::PACKET_ARG3].into_iter().zip(arguments)
            {
                poke32(packet, offset, argument);
            }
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
    /// Arrived, still packed.
    Ready,
    /// Unpacked, when the service ema opened the first time.
    Open,
    /// They could not be read: the service ema does not open.
    Missing,
}

/// The data file, read with [`Reader`], and the season block; and the extras of the second disk,
/// if they were found ([`Loader::find_extras`]).
#[derive(Debug)]
pub struct Loader {
    reader: Reader,
    extras: Option<Extras>,
    /// The block, `size` bytes, then the head of the painting on screen ([`HEAD_BYTES`]).
    buffer: Memory,
    size: u32,
    /// The season in the block, or on its way, and whether all of it has arrived.
    season: Option<usize>,
    ready: bool,
    /// It is read ahead ([`Loader::start_ahead`]).
    ahead: bool,
    /// How many of its bytes have arrived: two pieces first ([`PIECES`]), from whose arrivals the
    /// loader tells how fast the disk reads without the wait for the first bytes, then all
    /// the rest with one packet, as fast as one read of the whole: smaller pieces cost a turn of
    /// the floppy each.
    arrived: u32,
    words: Words,
    /// Their memory, [`assets::SERVICE_BYTES`] long.
    words_at: Option<Memory>,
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
        let reader = Reader::open(dos, b"HiraHira.dat").ok_or(Problem::Open)?;
        let size = assets::SEASON_BYTES;
        let buffer = Memory::new((size + HEAD_BYTES) as usize, exec::MEMF_PUBLIC | exec::MEMF_CLEAR)
            .ok_or(Problem::Open)?;
        Ok(Self {
            reader,
            extras: None,
            buffer,
            size,
            season: None,
            ahead: false,
            ready: false,
            arrived: 0,
            words: Words::Later,
            words_at: None,
        })
    }

    /// Looks for the extras of the second disk ([`crate::extras`]), with `images` bytes of Chip
    /// RAM for their frames: after the first season of disk 1 has arrived.
    pub fn find_extras(&mut self, images: u32) -> Option<&mut Extras> {
        self.extras = Extras::find(self.reader.dos, images);
        self.extras.as_mut()
    }

    /// Reads each piece of `pieces`, from its byte of `loader.hhl` into its buffer: the loader's
    /// pictures ([`crate::fubuki`]), from the program, or from the disk through a second handle of the
    /// file, waiting for them ([`pictures`]). False if one of them cannot be read.
    pub fn read_pictures(&self, pieces: &mut [(u32, &mut [u8])]) -> bool {
        let dos = self.reader.dos;
        let Some(mut reader) = Reader::new(dos, dos.open_old(b"PROGDIR:HiraHira.dat\0")) else {
            return false;
        };
        pieces.iter_mut().all(|(offset, buffer)| {
            let Some(offset) = pictures::on_disk(*offset) else {
                return pictures::read(&mut [(*offset, &mut **buffer)]);
            };
            let Ok(length) = u32::try_from(buffer.len()) else {
                return false;
            };
            reader.seek(offset);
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
        self.words_at = Memory::new(assets::SERVICE_BYTES as usize, exec::MEMF_PUBLIC | exec::MEMF_REVERSE);
        if self.words_at.is_some() {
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
                Words::Later | Words::Ready | Words::Open | Words::Missing => break,
                Words::Wanted if self.reader.step() == Step::Idle => self.seek_words(),
                _ => match self.reader.wait() {
                    Some(done) => self.next(done),
                    None => self.words = Words::Missing,
                },
            }
        }
        if self.words == Words::Ready {
            let packed = self.words_at.as_ref()?.bytes();
            let (size, packed) = packed.split_first_chunk()?;
            let mut words = Memory::if_free(u32::from_be_bytes(*size) as usize, exec::MEMF_PUBLIC)?;
            unpack(packed, words.bytes_mut())?;
            self.words_at = Some(words);
            self.words = Words::Open;
        }
        let bytes = self.words_at.as_ref().filter(|_| self.words == Words::Open)?.bytes();
        // SAFETY: their memory, ours as long as the loader, all arrived; no packet writes there
        // again.
        Some(unsafe { core::slice::from_raw_parts(bytes.as_ptr(), bytes.len()) })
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
        // While the file is being opened the season waits for it ([`Loader::next`]).
        if !matches!(self.reader.step(), Step::Idle | Step::Open) || self.season == Some(season) {
            return;
        }
        self.season = Some(season);
        self.ahead = false;
        self.ready = false;
        self.arrived = 0;
        if self.reader.step() == Step::Idle {
            self.begin(season);
        }
    }

    /// Moves to season `season`, or to the words if they are wanted first.
    fn begin(&mut self, season: usize) {
        if self.words == Words::Wanted {
            self.seek_words();
        } else {
            self.reader.seek(assets::season_offset(season));
        }
    }

    /// Starts reading season `season` while the player is at the title screen, in small pieces: who
    /// leaves it early waits for one of them, and not for the whole season, before the disk reads
    /// the loader's pictures.
    pub fn start_ahead(&mut self, season: usize) {
        self.start(season);
        self.ahead = true;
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
        if step == Step::Open {
            match self.season {
                Some(season) if result != 0 => self.begin(season),
                _ => self.season = None,
            }
            return;
        }
        let season = self.season.unwrap_or(0);
        let total = assets::season_bytes(season);
        let piece = self.next_piece(total);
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
                    trace::mark(b"season-read", Some(total));
                    if self.ahead {
                        trace::flush();
                    }
                } else {
                    self.read_piece(self.next_piece(total));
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
            let Some(words) = &self.words_at else {
                return;
            };
            // SAFETY: their memory, SERVICE_BYTES long, written only by this packet, ours until it
            // comes back.
            unsafe { self.reader.read(words.start(), assets::SERVICE_BYTES) };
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

    /// The size of the next piece of a season of `total` bytes: small ones all along, if it is read
    /// ahead ([`Loader::start_ahead`]).
    fn next_piece(&self, total: u32) -> u32 {
        if self.ahead { PIECES[1].min(total - self.arrived) } else { Self::piece(self.arrived, total) }
    }

    /// Reads the next `length` bytes of the season, after those arrived.
    fn read_piece(&mut self, length: u32) {
        // SAFETY: the block holds the largest season and is not read until it arrives; the piece
        // ends inside the season.
        unsafe { self.reader.read(self.buffer.at(self.arrived as usize), length) };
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
        // No packet writes into the block: the season has arrived and has at least `length` bytes.
        let (block, head) = self.buffer.bytes_mut().split_at_mut(self.size as usize);
        head[..length].copy_from_slice(&block[..length]);
        head[PACKED_AT..PACKED_AT + 4].fill(0);
        true
    }

    /// The head of the painting on screen, from [`Loader::keep_head`].
    #[must_use]
    pub fn head(&self) -> &[u8] {
        &self.buffer.bytes()[self.size as usize..]
    }

    fn bytes(&self) -> &[u8] {
        let length = self.season.map_or(0, assets::season_bytes);
        &self.buffer.bytes()[..length.min(self.size) as usize]
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        // No packet in flight after this: then the memory goes back and the reader closes the file.
        self.finish();
    }
}
