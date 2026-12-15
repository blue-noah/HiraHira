//! La coda dei blit: il gioco scrive i blit di un fotogramma ([`crate::blitter::Blit`]), li dà al
//! sistema con un solo `QBlit` e va avanti con la CPU. Il sistema chiama `hirahira_blit_next`
//! (`call.s`) nell'interrupt del blitter, che fa partire il blit dopo appena finisce quello prima;
//! alla fine `hirahira_blit_done` manda un segnale al task. Il task lo aspetta con `Wait` solo
//! quando gli serve il risultato, prima di cambiare buffer: nessuna attesa attiva.
//!
//! Perché `QBlit` e non `OwnBlitter` e i registri a mano: con `QBlit` il blitter passa da un blit
//! al successivo appena finisce, anche mentre la CPU fa altro, e il sistema lo divide con gli
//! altri programmi e con le sue funzioni di grafica come vuole lui.
//!
//! `BLTPRI` ("nasty"): con il bit acceso il blitter prende tutti i cicli della Chip RAM che il
//! video lascia, e la CPU, se lavora in Chip RAM come sull'A1200 di serie, aspetta. Si accende
//! solo se lo chiede la riga di comando, per misurarlo, e si spegne alla fine della coda.

use crate::blitter::Blit;
use crate::sys::graphics::Graphics;
use crate::sys::{Ptr, exec};

unsafe extern "C" {
    fn hirahira_blit_next();
    fn hirahira_blit_done();
}

/// Il nodo: la `bltnode` del sistema, 18 byte, e quattro parole lunghe nostre.
const NODE_SIZE: u32 = 34;
/// `CLEANUP`: chiama la pulizia alla fine.
const CLEANUP: u8 = 0x40;
/// Quanti blit sta in una coda: un fotogramma con tutto il campo da rifare ne chiede circa 150.
pub const MAX: usize = 256;
/// `DMACON`, e `BLTPRI` con il bit che lo accende.
const DMACON: u32 = 0x00DF_F096;
const BLTPRI_ON: u16 = 0x8400;
const BLTPRI_OFF: u16 = 0x0400;

/// La coda.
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
    /// Una coda vuota, con il blitter "nasty" se `nasty`; nulla se mancano memoria o segnale.
    #[must_use]
    pub fn new(gfx: Graphics, nasty: bool) -> Option<Self> {
        let node = exec::alloc_mem(NODE_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        let bytes = u32::try_from(MAX * size_of::<Blit>()).unwrap_or(u32::MAX);
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
        let blits = exec::alloc_mem(bytes, exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<Blit>();
        let signal = exec::alloc_signal();
        let queue = Self { gfx, node, blits, count: 0, pending: false, signal, nasty };
        (!node.is_null() && !blits.is_null() && signal >= 0).then_some(queue)
    }

    const fn mask(&self) -> u32 {
        1 << self.signal
    }

    /// Aggiunge un blit; se la coda sta lavorando, prima la aspetta.
    pub fn push(&mut self, blit: Blit) {
        self.wait();
        if self.count == MAX {
            self.start();
            self.wait();
        }
        // SAFETY: `count` < MAX, nella memoria della coda, che il sistema non legge adesso.
        unsafe { self.blits.add(self.count).write(blit) };
        self.count += 1;
    }

    /// Dà i blit al sistema, se ce ne sono, e torna subito.
    pub fn start(&mut self) {
        if self.pending || self.count == 0 {
            return;
        }
        let node = self.node;
        let first = self.blits as u32;
        let end = first + u32::try_from(self.count * size_of::<Blit>()).unwrap_or(0);
        // SAFETY: il nodo è nostro e lungo NODE_SIZE; il sistema non lo usa finché non chiamiamo
        // QBlit. Gli offset sono quelli di `struct bltnode` e di `call.s`.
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
            long(26, exec::this_task() as u32);
            long(30, self.mask());
        }
        exec::set_signal(0, self.mask());
        if self.nasty {
            // SAFETY: DMACON, scrivendo solo il bit di BLTPRI.
            unsafe { core::ptr::write_volatile(DMACON as *mut u16, BLTPRI_ON) };
        }
        self.pending = true;
        // SAFETY: il nodo è pronto e vive con la coda; [`Self::wait`] aspetta la pulizia.
        unsafe { self.gfx.q_blit(node) };
    }

    /// Aspetta che finisca l'ultimo blit dato al sistema. La coda torna vuota.
    pub fn wait(&mut self) {
        if !self.pending {
            return;
        }
        let _ = exec::wait(self.mask());
        if self.nasty {
            // SAFETY: come in `start`.
            unsafe { core::ptr::write_volatile(DMACON as *mut u16, BLTPRI_OFF) };
        }
        self.pending = false;
        self.count = 0;
    }

    /// Fa tutti i blit in coda e aspetta che finiscano.
    pub fn run(&mut self) {
        self.start();
        self.wait();
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.wait();
        // SAFETY: allocati in `new` con queste misure, e il sistema non li usa più.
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
