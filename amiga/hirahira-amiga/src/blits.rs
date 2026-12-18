//! The blit queue: the game writes the blits of a frame ([`crate::blitter::Blit`]), hands them to
//! the system with a single `QBlit` and carries on with the CPU. The system calls
//! `hirahira_blit_next` (`call.s`) in the blitter interrupt, which starts the next blit as soon as
//! the previous one ends; at the end `hirahira_blit_done` sends a signal to the task. The task
//! waits for it with `Wait` only when it needs the result, before swapping buffers: no busy
//! waiting.
//!
//! Why `QBlit` and not `OwnBlitter` and the registers by hand: with `QBlit` the blitter moves from
//! one blit to the next as soon as it finishes, even while the CPU does something else, and the
//! system shares it with the other programs and with its own graphics functions as it sees fit.
//!
//! `BLTPRI` ("nasty"): with the bit set the blitter takes every Chip RAM cycle the video leaves,
//! and the CPU, if it works in Chip RAM as on the stock A1200, waits. It is set only if the
//! command line asks for it, to measure it, and cleared at the end of the queue.

use crate::blitter::Blit;
use crate::sys::graphics::Graphics;
use crate::sys::{Ptr, exec};

unsafe extern "C" {
    fn hirahira_blit_next();
    fn hirahira_blit_done();
}

/// The node: the system's `bltnode`, 18 bytes, and four long words of our own.
const NODE_SIZE: u32 = 34;
/// `CLEANUP`: call the cleanup at the end.
const CLEANUP: u8 = 0x40;
/// How many blits a queue holds: a frame that redoes the whole field asks for about 150.
pub const MAX: usize = 256;
/// `DMACON`, and `BLTPRI` with the bit that sets it.
const DMACON: u32 = 0x00DF_F096;
const BLTPRI_ON: u16 = 0x8400;
const BLTPRI_OFF: u16 = 0x0400;

/// The queue.
#[derive(Debug)]
pub struct Queue {
    gfx: Graphics,
    node: Ptr,
    blits: *mut Blit,
    count: usize,
    pending: bool,
    signal: i32,
    nasty: bool,
}

impl Queue {
    /// An empty queue, with the "nasty" blitter if `nasty`; none if memory or a signal is missing.
    #[must_use]
    pub fn new(gfx: Graphics, nasty: bool) -> Option<Self> {
        let node = exec::alloc_mem(NODE_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        let bytes = u32::try_from(MAX * size_of::<Blit>()).unwrap_or(u32::MAX);
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes")]
        let blits = exec::alloc_mem(bytes, exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<Blit>();
        let signal = exec::alloc_signal();
        let queue = Self { gfx, node, blits, count: 0, pending: false, signal, nasty };
        (!node.is_null() && !blits.is_null() && signal >= 0).then_some(queue)
    }

    const fn mask(&self) -> u32 {
        1 << self.signal
    }

    /// Adds a blit; if the queue is working, waits for it first.
    pub fn push(&mut self, blit: Blit) {
        self.wait();
        if self.count == MAX {
            self.start();
            self.wait();
        }
        // SAFETY: `count` < MAX, in the queue's memory, which the system is not reading now.
        unsafe { self.blits.add(self.count).write(blit) };
        self.count += 1;
    }

    /// Hands the blits to the system, if there are any, and returns at once.
    pub fn start(&mut self) {
        if self.pending || self.count == 0 {
            return;
        }
        let node = self.node;
        let first = self.blits as u32;
        let end = first + u32::try_from(self.count * size_of::<Blit>()).unwrap_or(0);
        // SAFETY: the node is ours and NODE_SIZE long; the system does not use it until we call
        // QBlit. The offsets are those of `struct bltnode` and of `call.s`.
        unsafe {
            let long = |offset: usize, value: u32| node.add(offset).cast::<u32>().write_unaligned(value);
            long(0, 0);
            long(4, hirahira_blit_next as *const () as u32);
            node.add(8).write(CLEANUP);
            node.add(10).cast::<u16>().write_unaligned(0);
            node.add(12).cast::<u16>().write_unaligned(0);
            long(14, hirahira_blit_done as *const () as u32);
            long(18, first);
            long(22, end);
            long(26, if crate::bare::active() { 0 } else { exec::this_task() as u32 });
            long(30, self.mask());
        }
        if !crate::bare::active() {
            exec::set_signal(0, self.mask());
        }
        if self.nasty {
            // SAFETY: DMACON, writing only the BLTPRI bit.
            unsafe { core::ptr::write_volatile(DMACON as *mut u16, BLTPRI_ON) };
        }
        self.pending = true;
        // SAFETY: the node is ready and lives with the queue; [`Self::wait`] waits for the cleanup.
        unsafe { self.gfx.q_blit(node) };
    }

    /// Waits for the last blit handed to the system to finish. The queue is empty again.
    pub fn wait(&mut self) {
        if !self.pending {
            return;
        }
        if crate::bare::active() {
            crate::bare::wait_blits();
        } else {
            let _ = exec::wait(self.mask());
        }
        if self.nasty {
            // SAFETY: as in `start`.
            unsafe { core::ptr::write_volatile(DMACON as *mut u16, BLTPRI_OFF) };
        }
        self.pending = false;
        self.count = 0;
    }

    /// Runs every queued blit and waits for them to finish.
    pub fn run(&mut self) {
        self.start();
        self.wait();
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.wait();
        // SAFETY: allocated in `new` with these sizes, and the system no longer uses them.
        unsafe {
            if !self.node.is_null() {
                exec::free_mem(self.node, NODE_SIZE);
            }
            if !self.blits.is_null() {
                exec::free_mem(self.blits.cast(), u32::try_from(MAX * size_of::<Blit>()).unwrap_or(0));
            }
        }
        if self.signal >= 0 {
            exec::free_signal(self.signal);
        }
    }
}
