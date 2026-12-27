//! The AmigaOS bindings, written by hand: only the functions the game needs.
//!
//! Every library function is called with the library base in a6 and the arguments in data and
//! address registers, at a negative offset from the base (LVO). The offsets and registers are
//! those of the NDK 3.2 `.fd` files; the structure offsets, those of the NDK headers, measured
//! with amiga-gcc. The actual call is made by `amiga_call`, in `call.s`.

use core::ptr;

/// The registers of a call: d0–d7 and a0–a5. a6 is the library base.
#[repr(C)]
#[derive(Debug, Default)]
pub struct Regs {
    /// d0–d7.
    pub d: [u32; 8],
    /// a0–a5.
    pub a: [u32; 6],
}

unsafe extern "C" {
    fn amiga_call(regs: *mut Regs, base: *mut u8, offset: i32) -> u32;
    fn hirahira_call4(base: *mut u8, offset: i32, d0: u32, d1: u32, a0: u32, a1: u32) -> u32;
}

/// An AmigaOS pointer: library, screen, window, port, BitMap.
pub type Ptr = *mut u8;

/// An address the way the registers want it.
fn reg<T>(pointer: *const T) -> u32 {
    pointer as u32
}

/// Calls the function at `offset` of the library `base`.
///
/// # Safety
///
/// `base` is an open library, `offset` one of its functions and the registers its arguments.
unsafe fn call(base: Ptr, offset: i32, regs: &mut Regs) -> u32 {
    // SAFETY: the caller guarantees it.
    unsafe { amiga_call(regs, base, offset) }
}

/// Like [`call`] for a function that takes at most d0, d1, a0 and a1, in this order in `args`:
/// without [`Regs`], for the calls of every loop.
///
/// # Safety
///
/// As for [`call`]; the function reads no other registers and, as AmigaOS requires, changes only
/// d0, d1, a0 and a1.
unsafe fn call4(base: Ptr, offset: i32, [d0, d1, a0, a1]: [u32; 4]) -> u32 {
    // SAFETY: the caller guarantees it.
    unsafe { hirahira_call4(base, offset, d0, d1, a0, a1) }
}

/// Reads a `u32` at `offset` bytes from `base`.
///
/// # Safety
///
/// The address is valid and aligned to 2.
#[allow(clippy::cast_ptr_alignment, reason = "on the 68k a u32 is aligned to 2, as the caller requires")]
pub unsafe fn peek32(base: Ptr, offset: usize) -> u32 {
    // SAFETY: the caller guarantees it; the 68020 reads longs aligned to 2.
    unsafe { ptr::read_volatile(base.add(offset).cast::<u32>()) }
}

/// Reads a `u16` at `offset` bytes from `base`.
///
/// # Safety
///
/// The address is valid and aligned to 2.
#[allow(clippy::cast_ptr_alignment, reason = "the caller guarantees the alignment")]
pub unsafe fn peek16(base: Ptr, offset: usize) -> u16 {
    // SAFETY: the caller guarantees it.
    unsafe { ptr::read_volatile(base.add(offset).cast::<u16>()) }
}

/// Reads a byte at `offset` from `base`.
///
/// # Safety
///
/// The address is valid.
pub unsafe fn peek8(base: Ptr, offset: usize) -> u8 {
    // SAFETY: the caller guarantees it.
    unsafe { ptr::read_volatile(base.add(offset)) }
}

/// Writes a `u32` at `offset` bytes from `base`.
///
/// # Safety
///
/// The address is valid, aligned to 2, and nobody else is using it.
#[allow(clippy::cast_ptr_alignment, reason = "on the 68k a u32 is aligned to 2, as the caller requires")]
pub unsafe fn poke32(base: Ptr, offset: usize, value: u32) {
    // SAFETY: the caller guarantees it.
    unsafe { ptr::write_volatile(base.add(offset).cast::<u32>(), value) }
}

/// Writes a `u16` at `offset` bytes from `base`.
///
/// # Safety
///
/// The address is valid, aligned to 2, and nobody else is using it.
#[allow(clippy::cast_ptr_alignment, reason = "the caller guarantees the alignment")]
pub unsafe fn poke16(base: Ptr, offset: usize, value: u16) {
    // SAFETY: the caller guarantees it.
    unsafe { ptr::write_volatile(base.add(offset).cast::<u16>(), value) }
}

/// The AmigaOS structures, by offset.
pub mod offsets {
    /// `struct Window`: the IDCMP message port.
    pub const WINDOW_USER_PORT: usize = 86;
    /// `struct ViewPort`: the system's instructions for the ViewPort, `DspIns`.
    pub const VIEW_PORT_DSP_INS: usize = 8;
    /// `struct CopList`: where the instructions start in the copper lists of the long and short
    /// fields.
    pub const COP_LIST_L_START: usize = 20;
    pub const COP_LIST_S_START: usize = 24;
    /// `struct ViewPort`: our own copper list, `UCopIns`.
    pub const VIEW_PORT_U_COP_INS: usize = 20;
    /// `struct UCopList`: how big it is.
    pub const U_COP_LIST_SIZE: usize = 12;
    /// `struct SimpleSprite`: how big it is.
    pub const SIMPLE_SPRITE_SIZE: usize = 12;
    /// `struct Screen`: the ViewPort.
    pub const SCREEN_VIEW_PORT: usize = 44;
    /// `struct GfxBase`: the bits of the enabled chipset.
    pub const GFX_CHIP_REV_BITS: usize = 236;
    /// `struct IntuiMessage`: the class and the code.
    pub const MESSAGE_CLASS: usize = 20;
    /// `struct IntuiMessage`: the key code.
    pub const MESSAGE_CODE: usize = 24;
    /// `struct IntuiMessage`: the qualifier, with `IEQUALIFIER_REPEAT` for the keyboard's repeats.
    pub const MESSAGE_QUALIFIER: usize = 26;
    /// `struct ScreenBuffer`: the BitMap.
    pub const BUFFER_BIT_MAP: usize = 0;
    /// `struct BitMap`: bytes per row.
    pub const BIT_MAP_BYTES_PER_ROW: usize = 0;
    /// `struct BitMap`: the planes.
    pub const BIT_MAP_PLANES: usize = 8;
    /// `struct Task`: the stack bounds.
    pub const TASK_SP_LOWER: usize = 58;
    /// `struct Task`: the upper bound of the stack.
    pub const TASK_SP_UPPER: usize = 62;
    /// `struct Process`: the message port, where the Workbench's message arrives.
    pub const PROCESS_MSG_PORT: usize = 92;
    /// `struct Process`: the CLI, zero if the program starts from the Workbench.
    pub const PROCESS_CLI: usize = 172;
    /// `pr_WindowPtr`: where the process's requesters go; -1 for none.
    pub const PROCESS_WINDOW_PTR: usize = 184;
    /// `struct IORequest`: the open device.
    pub const IO_DEVICE: usize = 20;
    /// `struct timerequest`: how big it is.
    pub const TIME_REQUEST_SIZE: usize = 40;
    /// `struct FileHandle`: the port of the file's handler, and its argument for the packets.
    pub const FILE_HANDLE_TYPE: usize = 8;
    /// `struct FileLock`: the handler's port, `fl_Task`.
    pub const FILE_LOCK_TASK: usize = 12;
    pub const FILE_HANDLE_ARG1: usize = 36;
    /// `struct StandardPacket`: the message, then the packet. Of the message the name, which points
    /// to the packet, the reply port and the length; of the packet the message, the reply port,
    /// the action, the two results and the first three arguments.
    pub const STANDARD_PACKET_SIZE: usize = 68;
    pub const MESSAGE_NAME: usize = 10;
    pub const MESSAGE_REPLY_PORT: usize = 14;
    pub const MESSAGE_LENGTH: usize = 18;
    pub const PACKET: usize = 20;
    pub const PACKET_LINK: usize = 20;
    pub const PACKET_PORT: usize = 24;
    pub const PACKET_TYPE: usize = 28;
    pub const PACKET_RES1: usize = 32;
    pub const PACKET_ARG1: usize = 40;
    pub const PACKET_ARG2: usize = 44;
    pub const PACKET_ARG3: usize = 48;
}

/// exec.library: the base is at address 4.
pub mod exec {
    use super::{Ptr, Regs, call, reg};

    /// Memory the chipset reads.
    pub const MEMF_CHIP: u32 = 1 << 1;
    /// Cleared memory.
    pub const MEMF_CLEAR: u32 = 1 << 16;
    /// `MEMF_FAST`: for `AvailMem`.
    pub const MEMF_FAST: u32 = 1 << 2;
    /// Any memory, shared.
    pub const MEMF_PUBLIC: u32 = 1;
    /// From the top of the free memory down (exec V39 and AROS): for blocks kept for long, away
    /// from those that come and go.
    pub const MEMF_REVERSE: u32 = 1 << 18;

    /// The base of exec.library.
    #[must_use]
    pub fn base() -> Ptr {
        // SAFETY: AbsExecBase, at address 4, exists on every Amiga.
        unsafe { core::ptr::read_volatile(4 as *const Ptr) }
    }

    /// True with a 68030 or later, from `AttnFlags` of ExecBase: the stock A1200 has a 68020.
    #[must_use]
    pub fn has_68030() -> bool {
        const ATTN_FLAGS: usize = 296;
        const AFF_68030: u16 = 1 << 2;
        // SAFETY: ExecBase is always there.
        unsafe { super::peek16(base(), ATTN_FLAGS) & AFF_68030 != 0 }
    }

    /// The version of exec.library: 51 with the AROS ROM, at most 47 with a Kickstart.
    #[must_use]
    pub fn version() -> u32 {
        #[allow(clippy::cast_ptr_alignment, reason = "exec's base sits on a long word")]
        // SAFETY: lib_Version, a word of the library node, always there.
        u32::from(unsafe { base().cast::<u16>().add(10).read_volatile() })
    }

    fn exec(offset: i32, regs: &mut Regs) -> u32 {
        // SAFETY: exec is always open; every function below passes its arguments.
        unsafe { call(base(), offset, regs) }
    }

    /// Like `exec` with [`call4`](super::call4).
    fn exec4(offset: i32, args: [u32; 4]) -> u32 {
        // SAFETY: exec is always open; every function below passes its arguments, at most d0, d1,
        // a0 and a1.
        unsafe { super::call4(base(), offset, args) }
    }

    /// `OpenLibrary(name, version)`: null if it is missing. `name` ends with a zero.
    #[must_use]
    pub fn open_library(name: &[u8], version: u32) -> Ptr {
        let mut regs = Regs::default();
        regs.a[1] = reg(name.as_ptr());
        regs.d[0] = version;
        exec(-552, &mut regs) as Ptr
    }

    /// `CloseLibrary(library)`.
    ///
    /// # Safety
    ///
    /// `library` is open and no longer used.
    pub unsafe fn close_library(library: Ptr) {
        let mut regs = Regs::default();
        regs.a[1] = reg(library);
        exec(-414, &mut regs);
    }

    /// `AllocMem(size, flags)`: null if there is no memory.
    #[must_use]
    pub fn alloc_mem(size: u32, flags: u32) -> Ptr {
        let mut regs = Regs::default();
        regs.d[0] = size;
        regs.d[1] = flags;
        exec(-198, &mut regs) as Ptr
    }

    /// The largest free block, for [`avail_mem`].
    pub const MEMF_LARGEST: u32 = 1 << 17;

    /// `AllocMem(size, flags)` only if a block that big is free: null otherwise, without asking.
    /// With AROS an `AllocMem` that fails calls the low-memory handlers, and one of them frees a
    /// block twice: the system stops with an alert. What may not fit is allocated through here.
    #[must_use]
    pub fn alloc_if_free(size: u32, flags: u32) -> Ptr {
        if avail_mem(flags & !MEMF_CLEAR | MEMF_LARGEST) < size {
            return core::ptr::null_mut();
        }
        alloc_mem(size, flags)
    }

    /// `AvailMem(flags)`: the free memory of that kind, or the largest block.
    #[must_use]
    pub fn avail_mem(flags: u32) -> u32 {
        let mut regs = Regs::default();
        regs.d[1] = flags;
        exec(-216, &mut regs)
    }

    /// `RawPutChar(character)`: to the serial port, at 9600 baud, waiting for it.
    pub fn raw_put_char(character: u8) {
        let mut regs = Regs::default();
        regs.d[0] = u32::from(character);
        exec(-516, &mut regs);
    }

    /// The long word that the boot block left after the public port `name` (`boot.s`), if it is there.
    #[must_use]
    pub fn public_mark(name: &'static [u8]) -> Option<u32> {
        let mut regs = Regs::default();
        regs.a[1] = name.as_ptr() as u32;
        let port = exec(-390, &mut regs) as Ptr;
        // SAFETY: the port, if it is there, is the boot block's: 34 bytes, then the mark; nobody
        // ever takes it away.
        (!port.is_null()).then(|| unsafe { super::peek32(port, 34) })
    }

    /// `FreeMem(memory, size)`.
    ///
    /// # Safety
    ///
    /// `memory` comes from [`alloc_mem`] with the same size, and is no longer used.
    pub unsafe fn free_mem(memory: Ptr, size: u32) {
        let mut regs = Regs::default();
        regs.a[1] = reg(memory);
        regs.d[0] = size;
        exec(-210, &mut regs);
    }

    /// `FindTask(NULL)`: the running process.
    #[must_use]
    pub fn this_task() -> Ptr {
        exec4(-294, [0; 4]) as Ptr
    }

    /// `SetTaskPri(task, priority)`: the task's new priority, and returns the previous one.
    pub fn set_task_pri(task: Ptr, priority: i8) -> i8 {
        let mut regs = Regs::default();
        regs.a[1] = reg(task);
        regs.d[0] = i32::from(priority).cast_unsigned();
        // The previous value is a BYTE in d0: only the low 8 bits count.
        exec(-300, &mut regs).to_le_bytes()[0].cast_signed()
    }

    /// `Wait(signals)`: waits for one of the signals.
    #[must_use]
    pub fn wait(signals: u32) -> u32 {
        exec4(-318, [signals, 0, 0, 0])
    }

    /// `AllocSignal(-1)`: a free signal of the task, or −1 if there are none.
    #[must_use]
    pub fn alloc_signal() -> i32 {
        let mut regs = Regs::default();
        regs.d[0] = u32::MAX;
        exec(-330, &mut regs).cast_signed()
    }

    /// `FreeSignal(signal)`.
    pub fn free_signal(signal: i32) {
        let mut regs = Regs::default();
        regs.d[0] = signal.cast_unsigned();
        exec(-336, &mut regs);
    }

    /// `SetSignal(new, mask)`: changes the signals in `mask` and gives the previous ones.
    #[allow(clippy::must_use_candidate, reason = "also called just to change the signals")]
    pub fn set_signal(new: u32, mask: u32) -> u32 {
        exec4(-306, [new, mask, 0, 0])
    }

    /// `GetMsg(port)`: the next message, null if there are none.
    ///
    /// # Safety
    ///
    /// `port` is a valid port.
    pub unsafe fn get_msg(port: Ptr) -> Ptr {
        exec4(-372, [0, 0, reg(port), 0]) as Ptr
    }

    /// `ReplyMsg(message)`.
    ///
    /// # Safety
    ///
    /// `message` arrived through [`get_msg`] and is no longer used.
    pub unsafe fn reply_msg(message: Ptr) {
        exec4(-378, [0, 0, 0, reg(message)]);
    }

    /// `PutMsg(port, message)`: sends `message` to `port`.
    ///
    /// # Safety
    ///
    /// `port` is a valid port and `message` a message of ours, which lives until it comes back.
    pub unsafe fn put_msg(port: Ptr, message: Ptr) {
        let mut regs = Regs::default();
        regs.a[0] = reg(port);
        regs.a[1] = reg(message);
        exec(-366, &mut regs);
    }

    /// `WaitPort(port)`: waits for a message without removing it.
    ///
    /// # Safety
    ///
    /// `port` is a valid port.
    pub unsafe fn wait_port(port: Ptr) {
        let mut regs = Regs::default();
        regs.a[0] = reg(port);
        exec(-384, &mut regs);
    }

    /// `OpenResource(name)`: the resource, or null.
    #[must_use]
    pub fn open_resource(name: &[u8]) -> Ptr {
        exec4(-498, [0, 0, 0, reg(name.as_ptr())]) as Ptr
    }

    /// `Forbid()`: no task switches until the exit, to reply to the Workbench.
    pub fn forbid() {
        exec4(-132, [0; 4]);
    }

    /// `Permit()`: task switches again, after [`forbid`].
    pub fn permit() {
        exec4(-138, [0; 4]);
    }

    /// The 68030 data cache, in the bits of `CacheControl`.
    pub const CACRF_ENABLE_D: u32 = 1 << 8;
    /// The burst fill of the data cache.
    pub const CACRF_DBE: u32 = 1 << 12;

    /// `CacheControl(bits, mask)`: changes the cache bits in `mask` and gives the previous ones.
    ///
    /// On the 1200's accelerators the board tells the 68030 not to cache Chip RAM and the chip
    /// registers, with the CIIN signal: the data cache only applies to Fast RAM.
    #[must_use]
    pub fn cache_control(bits: u32, mask: u32) -> u32 {
        let mut regs = Regs::default();
        regs.d[0] = bits;
        regs.d[1] = mask;
        exec(-648, &mut regs)
    }

    /// `CacheClearU()`: after new code has been written in memory.
    pub fn cache_clear() {
        exec(-636, &mut Regs::default());
    }

    /// `CreateMsgPort()`: null if memory or a signal is missing.
    #[must_use]
    pub fn create_msg_port() -> Ptr {
        exec(-666, &mut Regs::default()) as Ptr
    }

    /// `DeleteMsgPort(port)`.
    ///
    /// # Safety
    ///
    /// `port` comes from [`create_msg_port`], is empty and is no longer used.
    pub unsafe fn delete_msg_port(port: Ptr) {
        let mut regs = Regs::default();
        regs.a[0] = reg(port);
        exec(-672, &mut regs);
    }

    /// `OpenDevice(name, unit, request, flags)`: true if it opened.
    ///
    /// # Safety
    ///
    /// `request` is an I/O request big enough for the device.
    pub unsafe fn open_device(name: &[u8], unit: u32, request: Ptr, flags: u32) -> bool {
        let mut regs = Regs::default();
        regs.a[0] = reg(name.as_ptr());
        regs.d[0] = unit;
        regs.a[1] = reg(request);
        regs.d[1] = flags;
        // The low byte counts, io_Error.
        exec(-444, &mut regs).to_be_bytes()[3] == 0
    }

    /// `CloseDevice(request)`.
    ///
    /// # Safety
    ///
    /// `request` opened the device with [`open_device`].
    pub unsafe fn close_device(request: Ptr) {
        let mut regs = Regs::default();
        regs.a[1] = reg(request);
        exec(-450, &mut regs);
    }
}

/// graphics.library.
pub mod graphics {
    use super::{Ptr, Regs, call, call4, reg};

    /// The PAL lowres mode.
    pub const PAL_LORES: u32 = 0x0002_1000;
    /// `PAL_MONITOR_ID | HIRESLACE_KEY`: hires interlaced, 640 × 512.
    pub const PAL_HIRES_LACE: u32 = 0x0002_9004;
    /// `SETCHIPREV_BEST`: the best chipset available.
    pub const CHIP_REV_BEST: u32 = 0xFFFF_FFFF;
    /// `GFXF_AA_ALICE`: AGA enabled.
    pub const AA_ALICE: u8 = 4;
    /// `BMF_CLEAR`.
    pub const BMF_CLEAR: u32 = 1;
    /// The plain copy, `ABC|ABNC`.
    pub const MINTERM_COPY: u32 = 0xC0;

    /// graphics.library, open.
    #[derive(Clone, Copy, Debug)]
    pub struct Graphics(pub Ptr);

    impl Graphics {
        fn call(self, offset: i32, regs: &mut Regs) -> u32 {
            // SAFETY: the library is open for the whole life of the value; the functions below
            // pass their arguments.
            unsafe { call(self.0, offset, regs) }
        }

        /// `WaitTOF()`: waits for the next vertical blank.
        pub fn wait_tof(self) {
            if crate::bare::active() {
                crate::bare::wait_field();
                return;
            }
            // SAFETY: the library is open for the whole life of the value; WaitTOF has no arguments.
            unsafe { call4(self.0, -270, [0; 4]) };
        }

        /// `OwnBlitter()`: the blitter is ours until [`Graphics::disown_blitter`]; it waits for the
        /// others, such as `trackdisk.device`, which decodes the tracks with it on Kickstart 3.1.
        pub fn own_blitter(self) {
            // SAFETY: as above; no arguments.
            unsafe { call4(self.0, -456, [0; 4]) };
        }

        /// `DisownBlitter()`: gives the blitter back.
        pub fn disown_blitter(self) {
            // SAFETY: as above; no arguments.
            unsafe { call4(self.0, -462, [0; 4]) };
        }

        /// `WaitBlit()`: waits for the blitter to finish.
        pub fn wait_blit(self) {
            if crate::bare::active() {
                crate::chipset::wait_blitter();
                return;
            }
            // SAFETY: as above.
            unsafe { call4(self.0, -228, [0; 4]) };
        }

        /// `SetChipRev(want)`.
        pub fn set_chip_rev(self, want: u32) {
            let mut regs = Regs::default();
            regs.d[0] = want;
            self.call(-888, &mut regs);
        }

        /// `AllocBitMap(width, height, depth, flags, friend)`: null if there is no memory.
        #[must_use]
        pub fn alloc_bit_map(self, size: (u32, u32), depth: u32, flags: u32, friend: Ptr) -> Ptr {
            let mut regs = Regs::default();
            regs.d[0] = size.0;
            regs.d[1] = size.1;
            regs.d[2] = depth;
            regs.d[3] = flags;
            regs.a[0] = reg(friend);
            self.call(-918, &mut regs) as Ptr
        }

        /// `FreeBitMap(bit_map)`.
        ///
        /// # Safety
        ///
        /// `bit_map` comes from [`Graphics::alloc_bit_map`], and no blit uses it any more.
        pub unsafe fn free_bit_map(self, bit_map: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(bit_map);
            self.call(-924, &mut regs);
        }

        /// `BltBitMap(source, sx, sy, destination, dx, dy, width, height, minterm, 0xFF, NULL)`.
        ///
        /// # Safety
        ///
        /// The two BitMaps are valid and the rectangles fit inside them.
        pub unsafe fn blt_bit_map(
            self,
            source: Ptr,
            from: (u32, u32),
            destination: Ptr,
            to: (u32, u32),
            size: (u32, u32),
            minterm: u32,
        ) {
            let mut regs = Regs::default();
            regs.a[0] = reg(source);
            regs.d[0] = from.0;
            regs.d[1] = from.1;
            regs.a[1] = reg(destination);
            regs.d[2] = to.0;
            regs.d[3] = to.1;
            regs.d[4] = size.0;
            regs.d[5] = size.1;
            regs.d[6] = minterm;
            regs.d[7] = 0xFF;
            self.call(-30, &mut regs);
        }

        /// `LoadRGB32(view_port, table)`.
        ///
        /// # Safety
        ///
        /// `view_port` is valid and `table` is a `LoadRGB32` table ending with a zero.
        pub unsafe fn load_rgb32(self, view_port: Ptr, table: *const u32) {
            let mut regs = Regs::default();
            regs.a[0] = reg(view_port);
            regs.a[1] = reg(table);
            self.call(-882, &mut regs);
        }

        /// `UCopperListInit(list, instructions)`: prepares a copper list of our own.
        ///
        /// # Safety
        ///
        /// `list` is a cleared `UCopList`.
        pub unsafe fn u_copper_list_init(self, list: Ptr, instructions: u32) -> Ptr {
            let mut regs = Regs::default();
            regs.a[0] = reg(list);
            regs.d[0] = instructions;
            self.call(-594, &mut regs) as Ptr
        }

        /// `CWait(list, v, h)` and `CBump(list)`: waits for line `v` of the ViewPort.
        ///
        /// # Safety
        ///
        /// `list` comes from [`Graphics::u_copper_list_init`] and has room.
        pub unsafe fn c_wait(self, list: Ptr, v: u32, h: u32) {
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            regs.d[0] = v;
            regs.d[1] = h;
            self.call(-378, &mut regs);
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            self.call(-366, &mut regs);
        }

        /// `CMove(list, register, value)` and `CBump(list)`: writes a chipset register.
        ///
        /// # Safety
        ///
        /// `list` comes from [`Graphics::u_copper_list_init`] and has room.
        pub unsafe fn c_move(self, list: Ptr, register: u32, value: u32) {
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            regs.d[0] = register;
            regs.d[1] = value;
            self.call(-372, &mut regs);
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            self.call(-366, &mut regs);
        }

        /// The `CMove`s that jump to the copper list at `target`, through `COP2LC`.
        ///
        /// # Safety
        ///
        /// As [`Graphics::c_move`].
        pub unsafe fn c_jump(self, list: Ptr, target: u32) {
            use crate::chipset::{CUSTOM, halves, registers};
            let [high, low] = halves(target);
            for (register, value) in
                [(registers::COP2LCH, high), (registers::COP2LCL, low), (registers::COPJMP2, 0)]
            {
                // SAFETY: as the caller guarantees.
                unsafe { self.c_move(list, CUSTOM + u32::from(register), u32::from(value)) };
            }
        }

        /// `GetSprite(sprite, number)`: the number taken, or −1 if someone else already has it.
        ///
        /// # Safety
        ///
        /// `sprite` is a `SimpleSprite` of ours, which lives as long as the sprite is taken.
        pub unsafe fn get_sprite(self, sprite: Ptr, number: u32) -> i32 {
            let mut regs = Regs::default();
            regs.a[0] = reg(sprite);
            regs.d[0] = number;
            self.call(-408, &mut regs).cast_signed()
        }

        /// `FreeSprite(number)`.
        pub fn free_sprite(self, number: u32) {
            let mut regs = Regs::default();
            regs.d[0] = number;
            self.call(-414, &mut regs);
        }

        /// `QBlit(node)`: queues a blit node, which the system runs when the blitter is free.
        ///
        /// # Safety
        ///
        /// `node` is a valid `bltnode`, which lives until the system calls its cleanup.
        pub unsafe fn q_blit(self, node: Ptr) {
            if crate::bare::active() {
                // SAFETY: the caller's node.
                unsafe { crate::bare::q_blit(node) };
                return;
            }
            // SAFETY: the library is open; the caller guarantees the node, in a1.
            unsafe { call4(self.0, -276, [0, 0, 0, reg(node)]) };
        }

        /// `FindDisplayInfo(mode)`: null if the mode does not exist.
        #[must_use]
        pub fn find_display_info(self, mode: u32) -> Ptr {
            let mut regs = Regs::default();
            regs.d[0] = mode;
            self.call(-726, &mut regs) as Ptr
        }

        /// `GetDisplayInfoData(handle, buffer, size, DTAG_DIMS, mode)`: the bytes written.
        ///
        /// # Safety
        ///
        /// `handle` comes from [`Graphics::find_display_info`] and `buffer` is `size` bytes.
        pub unsafe fn get_dimensions(self, handle: Ptr, buffer: Ptr, size: u32, mode: u32) -> u32 {
            let mut regs = Regs::default();
            regs.a[0] = reg(handle);
            regs.a[1] = reg(buffer);
            regs.d[0] = size;
            regs.d[1] = 0x8000_1000;
            regs.d[2] = mode;
            self.call(-756, &mut regs)
        }
    }
}

/// intuition.library.
pub mod intuition {
    use super::{Ptr, Regs, call, reg};

    /// `TAG_DONE`.
    pub const TAG_DONE: u32 = 0;
    const SA: u32 = 0x8000_0000 + 32;
    /// `SA_Width`.
    pub const SA_WIDTH: u32 = SA + 0x03;
    /// `SA_Height`.
    pub const SA_HEIGHT: u32 = SA + 0x04;
    /// `SA_Depth`.
    pub const SA_DEPTH: u32 = SA + 0x05;
    /// `SA_Title`.
    pub const SA_TITLE: u32 = SA + 0x08;
    /// `SA_Type`.
    pub const SA_TYPE: u32 = SA + 0x0D;
    /// `SA_BitMap`: the screen shows our own BitMap.
    pub const SA_BIT_MAP: u32 = SA + 0x0E;
    /// `SA_DisplayID`.
    pub const SA_DISPLAY_ID: u32 = SA + 0x12;
    /// `SA_ShowTitle`.
    pub const SA_SHOW_TITLE: u32 = SA + 0x16;
    /// `SA_Behind`.
    pub const SA_BEHIND: u32 = SA + 0x17;
    /// `SA_Quiet`.
    pub const SA_QUIET: u32 = SA + 0x18;
    /// `SA_Draggable`.
    pub const SA_DRAGGABLE: u32 = SA + 0x1E;
    /// `SA_Exclusive`.
    pub const SA_EXCLUSIVE: u32 = SA + 0x1F;
    /// `SA_Colors32`.
    pub const SA_COLORS32: u32 = SA + 0x23;
    /// `SA_Interleaved`: the rows of the planes one after another, in a single BitMap.
    pub const SA_INTERLEAVED: u32 = SA + 0x22;
    /// `CUSTOMSCREEN`.
    pub const CUSTOM_SCREEN: u32 = 0x000F;
    const WA: u32 = 0x8000_0000 + 99;
    /// `WA_Left`.
    pub const WA_LEFT: u32 = WA + 0x01;
    /// `WA_Top`.
    pub const WA_TOP: u32 = WA + 0x02;
    /// `WA_Width`.
    pub const WA_WIDTH: u32 = WA + 0x03;
    /// `WA_Height`.
    pub const WA_HEIGHT: u32 = WA + 0x04;
    /// `WA_IDCMP`.
    pub const WA_IDCMP: u32 = WA + 0x07;
    /// `WA_CustomScreen`.
    pub const WA_CUSTOM_SCREEN: u32 = WA + 0x0D;
    /// `WA_Backdrop`.
    pub const WA_BACKDROP: u32 = WA + 0x22;
    /// `WA_NoCareRefresh`.
    pub const WA_NO_CARE_REFRESH: u32 = WA + 0x24;
    /// `WA_Borderless`.
    pub const WA_BORDERLESS: u32 = WA + 0x25;
    /// `WA_Activate`.
    pub const WA_ACTIVATE: u32 = WA + 0x26;
    /// `WA_RMBTrap`.
    pub const WA_RMB_TRAP: u32 = WA + 0x27;
    /// `WA_SimpleRefresh`.
    pub const WA_SIMPLE_REFRESH: u32 = WA + 0x29;
    /// `WA_Pointer`.
    pub const WA_POINTER: u32 = WA + 0x34;
    const POINTERA: u32 = 0x8000_0000 + 0x39000;
    /// `POINTERA_BitMap`.
    pub const POINTERA_BIT_MAP: u32 = POINTERA + 0x01;
    /// `POINTERA_WordWidth`.
    pub const POINTERA_WORD_WIDTH: u32 = POINTERA + 0x04;
    /// `POINTERA_XResolution`.
    pub const POINTERA_X_RESOLUTION: u32 = POINTERA + 0x05;
    /// `POINTERXRESN_LORES`.
    pub const POINTERXRESN_LORES: u32 = 5;
    /// `IDCMP_RAWKEY`.
    pub const IDCMP_RAWKEY: u32 = 0x0400;
    /// `IEQUALIFIER_REPEAT`: the key is held down and the keyboard repeats it.
    pub const IEQUALIFIER_REPEAT: u16 = 0x0200;
    /// `SB_SCREEN_BITMAP`: the buffer with the screen's BitMap.
    pub const SB_SCREEN_BITMAP: u32 = 1;

    /// intuition.library, open.
    #[derive(Clone, Copy, Debug)]
    pub struct Intuition(pub Ptr);

    impl Intuition {
        fn call(self, offset: i32, regs: &mut Regs) -> u32 {
            // SAFETY: the library is open for the whole life of the value; the functions below
            // pass their arguments.
            unsafe { call(self.0, offset, regs) }
        }

        /// `EasyRequestArgs`: a requester titled `title` that says `text`, both ending with a zero,
        /// until the player closes it.
        pub fn tell(self, title: &[u8], text: &[u8]) {
            let easy: [u32; 5] = [20, 0, reg(title.as_ptr()), reg(text.as_ptr()), reg(c"OK".as_ptr())];
            let mut regs = Regs::default();
            regs.a[1] = reg(easy.as_ptr());
            self.call(-588, &mut regs);
        }

        /// `OpenScreenTagList(NULL, tags)`: null if it does not open.
        ///
        /// # Safety
        ///
        /// `tags` ends with [`TAG_DONE`] and its pointers are valid.
        #[must_use]
        pub unsafe fn open_screen(self, tags: &[u32]) -> Ptr {
            let mut regs = Regs::default();
            regs.a[1] = reg(tags.as_ptr());
            self.call(-612, &mut regs) as Ptr
        }

        /// `CloseScreen(screen)`.
        ///
        /// # Safety
        ///
        /// `screen` is open, without windows.
        pub unsafe fn close_screen(self, screen: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            self.call(-66, &mut regs);
        }

        /// `OpenWindowTagList(NULL, tags)`: null if it does not open.
        ///
        /// # Safety
        ///
        /// `tags` ends with [`TAG_DONE`] and its pointers are valid.
        #[must_use]
        pub unsafe fn open_window(self, tags: &[u32]) -> Ptr {
            let mut regs = Regs::default();
            regs.a[1] = reg(tags.as_ptr());
            self.call(-606, &mut regs) as Ptr
        }

        /// `CloseWindow(window)`.
        ///
        /// # Safety
        ///
        /// `window` is open; its messages have been replied to.
        pub unsafe fn close_window(self, window: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            self.call(-72, &mut regs);
        }

        /// `ScreenToFront(screen)`.
        ///
        /// # Safety
        ///
        /// `screen` is open.
        pub unsafe fn screen_to_front(self, screen: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            self.call(-252, &mut regs);
        }

        /// `SetPointer(window, data, height, width, x, y)`.
        ///
        /// # Safety
        ///
        /// `window` is open and `data` stays in Chip RAM for the whole life of the window.
        pub unsafe fn set_pointer(self, window: Ptr, data: Ptr, height: u32, width: u32) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            regs.a[1] = reg(data);
            regs.d[0] = height;
            regs.d[1] = width;
            self.call(-270, &mut regs);
        }

        /// `ClearPointer(window)`.
        ///
        /// # Safety
        ///
        /// `window` is open.
        pub unsafe fn clear_pointer(self, window: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            self.call(-60, &mut regs);
        }

        /// `RethinkDisplay()`: rebuilds the copper lists of all the screens.
        pub fn rethink_display(self) {
            self.call(-390, &mut Regs::default());
        }

        /// `MakeScreen(screen)`: rebuilds the screen's copper list.
        ///
        /// # Safety
        ///
        /// `screen` is open.
        pub unsafe fn make_screen(self, screen: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            self.call(-378, &mut regs);
        }

        /// `NewObjectA(NULL, class, tags)`: a BOOPSI object of a public class, null if it is not
        /// created.
        ///
        /// # Safety
        ///
        /// `class` ends with a zero, `tags` with [`TAG_DONE`], and its pointers are valid.
        #[must_use]
        pub unsafe fn new_object(self, class: &[u8], tags: &[u32]) -> Ptr {
            let mut regs = Regs::default();
            regs.a[1] = reg(class.as_ptr());
            regs.a[2] = reg(tags.as_ptr());
            self.call(-636, &mut regs) as Ptr
        }

        /// `DisposeObject(object)`.
        ///
        /// # Safety
        ///
        /// `object` comes from [`Intuition::new_object`] and is no longer used.
        pub unsafe fn dispose_object(self, object: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(object);
            self.call(-642, &mut regs);
        }
        /// `SetWindowPointerA(window, tags)`.
        ///
        /// # Safety
        ///
        /// `window` is open and `tags` ends with [`TAG_DONE`].
        pub unsafe fn set_window_pointer(self, window: Ptr, tags: &[u32]) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            regs.a[1] = reg(tags.as_ptr());
            self.call(-816, &mut regs);
        }
        /// `AllocScreenBuffer(screen, NULL, flags)`: null if there is no memory.
        ///
        /// # Safety
        ///
        /// `screen` is open.
        pub unsafe fn alloc_screen_buffer(self, screen: Ptr, flags: u32) -> Ptr {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            regs.d[0] = flags;
            self.call(-768, &mut regs) as Ptr
        }

        /// `FreeScreenBuffer(screen, buffer)`.
        ///
        /// # Safety
        ///
        /// `buffer` comes from [`Intuition::alloc_screen_buffer`] and is not on screen.
        pub unsafe fn free_screen_buffer(self, screen: Ptr, buffer: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            regs.a[1] = reg(buffer);
            self.call(-774, &mut regs);
        }
    }
}

/// dos.library.
pub mod dos {
    use super::{Ptr, Regs, call, reg};

    /// dos.library, open.
    #[derive(Clone, Copy, Debug)]
    pub struct Dos(pub Ptr);

    impl Dos {
        fn call(self, offset: i32, regs: &mut Regs) -> u32 {
            // SAFETY: the library is open for the whole life of the value; the functions below
            // pass their arguments.
            unsafe { call(self.0, offset, regs) }
        }

        /// `PutStr(text)`: writes to the console, if there is one. `text` ends with a zero.
        pub fn put_str(self, text: &[u8]) {
            let mut regs = Regs::default();
            regs.d[1] = reg(text.as_ptr());
            self.call(-948, &mut regs);
        }

        /// `Open(name, MODE_OLDFILE)`: the existing file `name`, which ends with a zero, as a BPTR;
        /// zero if it does not exist.
        #[must_use]
        pub fn open_old(self, name: &[u8]) -> u32 {
            const MODE_OLDFILE: u32 = 1005;
            self.open(name, MODE_OLDFILE)
        }

        /// `Open(name, MODE_NEWFILE)`: the file `name`, which ends with a zero, made again empty; zero
        /// if it cannot be, as on a protected disk.
        #[must_use]
        pub fn open_new(self, name: &[u8]) -> u32 {
            const MODE_NEWFILE: u32 = 1006;
            self.open(name, MODE_NEWFILE)
        }

        fn open(self, name: &[u8], mode: u32) -> u32 {
            let mut regs = Regs::default();
            regs.d[1] = reg(name.as_ptr());
            regs.d[2] = mode;
            self.call(-30, &mut regs)
        }

        /// `GetProgramDir()`: the lock of the program's folder, a BPTR, or 0.
        #[must_use]
        pub fn program_dir(self) -> u32 {
            self.call(-600, &mut Regs::default())
        }

        /// `AllocDosObject(DOS_FILEHANDLE)`: a file handle to open with a packet, or null.
        #[must_use]
        pub fn alloc_file_handle(self) -> Ptr {
            self.call(-228, &mut Regs::default()) as Ptr
        }

        /// `FreeDosObject(DOS_FILEHANDLE, handle)`.
        ///
        /// # Safety
        ///
        /// `handle` comes from [`Dos::alloc_file_handle`], and no file was opened with it.
        pub unsafe fn free_file_handle(self, handle: Ptr) {
            let mut regs = Regs::default();
            regs.d[2] = reg(handle);
            self.call(-234, &mut regs);
        }

        /// `Write(file, bytes, length)`: the bytes written, or -1 on an error.
        ///
        /// # Safety
        ///
        /// `file` comes from [`Dos::open_new`].
        pub unsafe fn write(self, file: u32, bytes: &[u8]) -> u32 {
            let mut regs = Regs::default();
            regs.d[1] = file;
            regs.d[2] = reg(bytes.as_ptr());
            regs.d[3] = bytes.len() as u32;
            self.call(-48, &mut regs)
        }

        /// `Read(file, buffer, length)`: the bytes read, or -1 on an error.
        ///
        /// # Safety
        ///
        /// `file` comes from [`Dos::open_old`], with no packets in flight, and `buffer` holds
        /// `length` bytes.
        pub unsafe fn read(self, file: u32, buffer: *mut u8, length: u32) -> u32 {
            let mut regs = Regs::default();
            regs.d[1] = file;
            regs.d[2] = reg(buffer);
            regs.d[3] = length;
            self.call(-42, &mut regs)
        }

        /// `Close(file)`.
        ///
        /// # Safety
        ///
        /// `file` comes from [`Dos::open_old`] or [`Dos::open_new`], with no packets in flight, and is
        /// no longer used.
        pub unsafe fn close(self, file: u32) {
            let mut regs = Regs::default();
            regs.d[1] = file;
            self.call(-36, &mut regs);
        }

        /// `DateStamp()`: days since 1 January 1978, minutes of the day, fiftieths of a second
        /// within the minute.
        #[must_use]
        pub fn date_stamp(self) -> [u32; 3] {
            let mut stamp = [0_u32; 3];
            let mut regs = Regs::default();
            regs.d[1] = reg(stamp.as_mut_ptr());
            self.call(-192, &mut regs);
            stamp
        }
    }
}

/// lowlevel.library: the joystick.
pub mod lowlevel {
    use super::{Ptr, call4};

    /// lowlevel.library, open.
    #[derive(Clone, Copy, Debug)]
    pub struct LowLevel(pub Ptr);

    impl LowLevel {
        /// `ReadJoyPort(port)`.
        #[must_use]
        pub fn read_joy_port(self, port: u32) -> u32 {
            // SAFETY: the library is open for the whole life of the value; the port goes in d0.
            unsafe { call4(self.0, -30, [port, 0, 0, 0]) }
        }
    }
}

/// battclock.resource: the battery-backed clock, which a stock A1200 does not have.
pub mod battclock {
    use super::{call4, exec};

    /// `ReadBattClock()`: the seconds since the first of January 1978, if there is a clock that runs.
    #[must_use]
    pub fn read() -> Option<u32> {
        let resource = exec::open_resource(b"battclock.resource\0");
        if resource.is_null() {
            return None;
        }
        // SAFETY: the resource stays where it is; the call takes nothing.
        let seconds = unsafe { call4(resource, -12, [0; 4]) };
        (seconds != 0).then_some(seconds)
    }
}

/// ciaa.resource: who serves the interrupts of CIA-A, one bit of its ICR at a time.
pub mod cia {
    use super::{Ptr, call4, reg};

    /// `AddICRVector(resource, bit, interrupt)`: the interrupt serves the bit, if it is free;
    /// otherwise nothing changes and the interrupt that serves it comes back.
    ///
    /// # Safety
    ///
    /// `resource` is ciaa.resource and `interrupt` a `struct Interrupt` that lives while it serves.
    pub unsafe fn add_icr_vector(resource: Ptr, bit: u32, interrupt: Ptr) -> Ptr {
        // SAFETY: the caller guarantees it; the bit in d0, the interrupt in a1.
        unsafe { call4(resource, -6, [bit, 0, 0, reg(interrupt)]) as Ptr }
    }

    /// `RemICRVector(resource, bit, interrupt)`: the interrupt no longer serves the bit.
    ///
    /// # Safety
    ///
    /// As for [`add_icr_vector`], with `interrupt` the one that serves the bit.
    pub unsafe fn rem_icr_vector(resource: Ptr, bit: u32, interrupt: Ptr) {
        // SAFETY: as above.
        unsafe { call4(resource, -12, [bit, 0, 0, reg(interrupt)]) };
    }
}

/// timer.device: the EClock, to measure the frames.
pub mod timer {
    use super::Ptr;

    unsafe extern "C" {
        fn hirahira_read_eclock(base: Ptr, value: *mut u32) -> u32;
    }

    /// `UNIT_ECLOCK`.
    pub const UNIT_ECLOCK: u32 = 2;

    /// The base of timer.device, open.
    #[derive(Clone, Copy, Debug)]
    pub struct Timer(pub Ptr);

    impl Timer {
        /// `ReadEClock(value)`: the low 32 bits of the EClock ticks and their frequency. Enough to
        /// measure short intervals with `wrapping_sub`: at 709 kHz they wrap every 100 minutes.
        #[must_use]
        pub fn read_e_clock(self) -> (u32, u32) {
            if crate::bare::active() {
                return (crate::bare::clock(), 709_379);
            }
            let (raw, frequency) = self.raw_e_clock();
            (crate::bare::eclock(raw), frequency)
        }

        /// `ReadEClock` itself.
        #[must_use]
        pub fn raw_e_clock(self) -> (u32, u32) {
            let mut value = [0_u32; 2];
            // SAFETY: the device is open for the whole life of the value; `value` is an EClockVal.
            // The function in `call.s` touches only d0, d1, a0 and a1, like a C function.
            let frequency = unsafe { hirahira_read_eclock(self.0, value.as_mut_ptr()) };
            (value[1], frequency)
        }
    }
}

/// The uaelib trap and the debug port of WinUAE and Copperline: lines on the host's console,
/// only in the emulators.
pub mod debug {
    use core::ptr;

    const UAELIB: *const u16 = 0x00F0_FF60 as *const u16;
    const ARGUMENT: *mut u32 = 0x00BF_FF00 as *mut u32;
    const FORMAT: *mut u32 = 0x00BF_FF04 as *mut u32;

    /// True in an emulator with the uaelib trap.
    #[must_use]
    pub fn in_emulator() -> bool {
        // SAFETY: $F0FF60 is in the extended ROM space, readable on every Amiga.
        let word = unsafe { ptr::read_volatile(UAELIB) };
        word == 0x4EB9 || word == 0xA00E
    }

    /// Prints `text`, which ends with a zero and has no `%`.
    pub fn text(text: &[u8]) {
        if in_emulator() && text.contains(&0) {
            // SAFETY: as in `print`; the emulator reads the text at once.
            unsafe { ptr::write_volatile(FORMAT, text.as_ptr() as u32) };
        }
    }

    /// Prints `format`, printf style with `%ld` and `%08lx`, with up to four arguments.
    /// On a real Amiga those addresses are CIA-B registers: nothing is written.
    pub fn print(format: &'static [u8], arguments: &[u32]) {
        if !in_emulator() {
            return;
        }
        // SAFETY: the emulator's debug port; the format ends with a zero.
        unsafe {
            for &argument in arguments {
                ptr::write_volatile(ARGUMENT, argument);
            }
            ptr::write_volatile(FORMAT, format.as_ptr() as u32);
        }
    }
}
