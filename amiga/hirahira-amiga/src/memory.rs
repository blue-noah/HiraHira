//! The memory the game asks exec for, with one owner: [`Memory`] is a block, which knows its size
//! and goes back when it is dropped; [`Owned`] is a value too big for the stack in a block of its
//! own. The kind is that of `AllocMem`: `MEMF_CHIP` for what the chipset reads, `MEMF_PUBLIC` for
//! the rest, in Fast RAM if there is some.

use core::marker::PhantomData;
use core::ops::{Deref, DerefMut};
use core::ptr::NonNull;

use crate::sys::{Ptr, exec};

/// A block of memory, given back when it is dropped. What the chipset or a packet still reads or
/// writes must be stopped before.
#[derive(Debug)]
pub struct Memory {
    start: NonNull<u8>,
    size: u32,
}

impl Memory {
    /// `size` bytes of the kind `flags`: none if they are not there.
    pub fn new(size: usize, flags: u32) -> Option<Self> {
        let size = u32::try_from(size).ok()?;
        let memory = NonNull::new(exec::alloc_mem(size, flags)).map(|start| Self { start, size });
        crate::trace::low();
        memory
    }

    /// The same for what may not fit ([`exec::alloc_if_free`]).
    pub fn if_free(size: usize, flags: u32) -> Option<Self> {
        let size = u32::try_from(size).ok()?;
        let memory = NonNull::new(exec::alloc_if_free(size, flags)).map(|start| Self { start, size });
        crate::trace::low();
        memory
    }

    /// Where it starts.
    pub const fn start(&self) -> Ptr {
        self.start.as_ptr()
    }

    /// The `T` at byte `at`, a multiple of its alignment.
    #[allow(clippy::cast_ptr_alignment, reason = "AllocMem aligns to 8 bytes, the caller the rest")]
    pub const fn at<T>(&self, at: usize) -> *mut T {
        self.start().wrapping_add(at).cast()
    }

    /// Its bytes.
    pub const fn bytes(&self) -> &[u8] {
        // SAFETY: ours, `size` long, until the drop.
        unsafe { core::slice::from_raw_parts(self.start(), self.size as usize) }
    }

    /// Its bytes, to write.
    pub const fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as in `bytes`.
        unsafe { core::slice::from_raw_parts_mut(self.start(), self.size as usize) }
    }

    /// Leaves the block to the system, which frees it.
    pub const fn leave(self) -> Ptr {
        let start = self.start();
        core::mem::forget(self);
        start
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: allocated by `new` or `if_free` with this size.
        unsafe { exec::free_mem(self.start(), self.size) };
    }
}

/// A `T` in a block of its own, dropped with it.
#[derive(Debug)]
pub struct Owned<T> {
    memory: Memory,
    value: PhantomData<T>,
}

impl<T> Owned<T> {
    /// Cleared memory for a `T`: none if it is not there.
    pub fn room() -> Option<Memory> {
        Memory::new(size_of::<T>(), exec::MEMF_PUBLIC | exec::MEMF_CLEAR)
    }

    /// The `T` in `memory`.
    ///
    /// # Safety
    ///
    /// `memory` starts with a valid `T`, written there or right as it is, cleared.
    pub const unsafe fn new(memory: Memory) -> Self {
        Self { memory, value: PhantomData }
    }
}

impl<T> Deref for Owned<T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: a valid `T` since `new`, ours until the drop.
        unsafe { &*self.memory.at(0) }
    }
}

impl<T> DerefMut for Owned<T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as in `deref`.
        unsafe { &mut *self.memory.at(0) }
    }
}

impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        // SAFETY: as in `deref`; the memory goes back after it.
        unsafe { core::ptr::drop_in_place(self.memory.at::<T>(0)) };
    }
}
