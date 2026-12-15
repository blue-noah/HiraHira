//! Lo schermo: Intuition PAL lowres 320 × 256 a 8 bitplane, con il doppio buffer di
//! `AllocScreenBuffer` e `ChangeScreenBuffer`, una finestra backdrop senza bordi per i tasti e il
//! puntatore nascosto. Solo chiamate di sistema (ADR 0024).

use crate::sys::exec;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::{self, Intuition};
use crate::sys::{Ptr, offsets, peek8, peek16, peek32, poke32};

/// Larghezza dello schermo.
pub const WIDTH: u32 = 320;
/// Altezza dello schermo.
pub const HEIGHT: u32 = 256;
/// Bitplane.
pub const DEPTH: u32 = 8;
/// Colori.
pub const COLOURS: usize = 1 << DEPTH;

/// Perché lo schermo non si apre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Manca il chipset AGA, o il modo PAL a 256 colori.
    NoAga,
    /// Lo schermo, la finestra o i buffer non si aprono.
    NoScreen,
}

/// La palette per `LoadRGB32`: quanti colori e da quale, tre long per colore, uno zero.
#[derive(Debug)]
pub struct Palette {
    table: [u32; 1 + COLOURS * 3 + 1],
}

impl Palette {
    /// Una palette nera.
    #[must_use]
    pub const fn new() -> Self {
        Self { table: [0; 1 + COLOURS * 3 + 1] }
    }

    /// Tutti i colori, da byte RGB: quelli da `dim_from` in poi più scuri, a `level` sedicesimi
    /// (16: pieni). Si carica sempre la palette intera: con la ROM AROS, `LoadRGB32` da un
    /// colore oltre lo zero lasciava neri i primi 64 nella lista del copper dell'altro buffer.
    pub fn fill(&mut self, rgb: &[u8], dim_from: usize, level: u32) {
        let count = (rgb.len() / 3).min(COLOURS);
        self.table[0] = u32::try_from(count).unwrap_or(0) << 16;
        for (index, (slots, bytes)) in
            self.table[1..].as_chunks_mut::<3>().0.iter_mut().zip(rgb.as_chunks::<3>().0).enumerate()
        {
            let level = if index < dim_from { 16 } else { level.min(16) };
            for (slot, &byte) in slots.iter_mut().zip(bytes) {
                *slot = (u32::from(byte) * level / 16) * 0x0101_0101;
            }
        }
        self.table[1 + count * 3] = 0;
    }

    fn as_ptr(&self) -> *const u32 {
        self.table.as_ptr()
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::new()
    }
}

/// Una RastPort: 100 byte, allineati.
#[derive(Debug)]
#[repr(C, align(4))]
pub struct RastPort([u8; offsets::RAST_PORT_SIZE]);

impl RastPort {
    /// Una RastPort da inizializzare.
    #[must_use]
    pub const fn new() -> Self {
        Self([0; offsets::RAST_PORT_SIZE])
    }

    /// Il puntatore per le funzioni di graphics.library.
    pub fn as_ptr(&mut self) -> Ptr {
        self.0.as_mut_ptr()
    }

    /// Inizializza la RastPort per disegnare su `bit_map`.
    pub fn init(&mut self, gfx: Graphics, bit_map: Ptr) {
        // SAFETY: 100 byte nostri, la misura di una RastPort; la BitMap è valida.
        unsafe {
            gfx.init_rast_port(self.as_ptr());
            poke32(self.as_ptr(), offsets::RAST_PORT_BIT_MAP, bit_map as u32);
        }
    }
}

impl Default for RastPort {
    fn default() -> Self {
        Self::new()
    }
}

/// Lo schermo aperto, con i suoi due buffer.
#[derive(Debug)]
pub struct Display {
    gfx: Graphics,
    intuition: Intuition,
    screen: Ptr,
    window: Ptr,
    pointer: Ptr,
    buffers: [Ptr; 2],
    safe_port: Ptr,
    shown_port: Ptr,
    /// Il buffer su cui si disegna; l'altro è sullo schermo.
    back: usize,
    safe_to_write: bool,
    safe_to_change: bool,
    rast_ports: [RastPort; 2],
}

/// Il puntatore vuoto: controllo, una riga trasparente e fine, in Chip RAM.
const POINTER_BYTES: u32 = 12;

impl Display {
    /// Accende AGA se serve, apre lo schermo dietro gli altri con questa palette, la finestra e
    /// i buffer.
    ///
    /// # Errors
    ///
    /// [`Problem`] se manca AGA o lo schermo non si apre; quello che si era aperto si chiude.
    pub fn open(gfx: Graphics, intuition: Intuition, palette: &Palette) -> Result<Self, Problem> {
        if !aga(gfx) {
            return Err(Problem::NoAga);
        }
        let mut display = Self {
            gfx,
            intuition,
            screen: core::ptr::null_mut(),
            window: core::ptr::null_mut(),
            pointer: core::ptr::null_mut(),
            buffers: [core::ptr::null_mut(); 2],
            safe_port: core::ptr::null_mut(),
            shown_port: core::ptr::null_mut(),
            back: 1,
            safe_to_write: true,
            safe_to_change: true,
            rast_ports: [RastPort::new(), RastPort::new()],
        };
        if display.open_all(palette) { Ok(display) } else { Err(Problem::NoScreen) }
    }

    fn open_all(&mut self, palette: &Palette) -> bool {
        use intuition::{
            CUSTOM_SCREEN, IDCMP_RAWKEY, SA_BEHIND, SA_COLORS32, SA_DEPTH, SA_DISPLAY_ID, SA_DRAGGABLE,
            SA_EXCLUSIVE, SA_HEIGHT, SA_QUIET, SA_SHOW_TITLE, SA_TITLE, SA_TYPE, SA_WIDTH, TAG_DONE,
            WA_ACTIVATE, WA_BACKDROP, WA_BORDERLESS, WA_CUSTOM_SCREEN, WA_HEIGHT, WA_IDCMP, WA_LEFT,
            WA_NO_CARE_REFRESH, WA_RMB_TRAP, WA_SIMPLE_REFRESH, WA_TOP, WA_WIDTH,
        };
        let title = b"HiraHira\0";
        let screen_tags = [
            SA_DISPLAY_ID,
            graphics::PAL_LORES,
            SA_WIDTH,
            WIDTH,
            SA_HEIGHT,
            HEIGHT,
            SA_DEPTH,
            DEPTH,
            SA_COLORS32,
            palette.as_ptr() as u32,
            SA_TYPE,
            CUSTOM_SCREEN,
            SA_QUIET,
            1,
            SA_SHOW_TITLE,
            0,
            SA_DRAGGABLE,
            0,
            SA_EXCLUSIVE,
            1,
            SA_BEHIND,
            1,
            SA_TITLE,
            title.as_ptr() as u32,
            TAG_DONE,
        ];
        // SAFETY: le tag finiscono con TAG_DONE; palette e titolo vivono più della chiamata.
        self.screen = unsafe { self.intuition.open_screen(&screen_tags) };
        if self.screen.is_null() {
            return false;
        }
        let window_tags = [
            WA_CUSTOM_SCREEN,
            self.screen as u32,
            WA_LEFT,
            0,
            WA_TOP,
            0,
            WA_WIDTH,
            WIDTH,
            WA_HEIGHT,
            HEIGHT,
            WA_BORDERLESS,
            1,
            WA_BACKDROP,
            1,
            WA_ACTIVATE,
            1,
            WA_RMB_TRAP,
            1,
            WA_NO_CARE_REFRESH,
            1,
            WA_SIMPLE_REFRESH,
            1,
            WA_IDCMP,
            IDCMP_RAWKEY,
            TAG_DONE,
        ];
        // SAFETY: le tag finiscono con TAG_DONE e lo schermo è aperto.
        self.window = unsafe { self.intuition.open_window(&window_tags) };
        self.pointer = exec::alloc_mem(POINTER_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        self.safe_port = exec::create_msg_port();
        self.shown_port = exec::create_msg_port();
        if self.window.is_null()
            || self.pointer.is_null()
            || self.safe_port.is_null()
            || self.shown_port.is_null()
        {
            return false;
        }
        // SAFETY: la finestra è aperta e il puntatore sta in Chip RAM finché la finestra vive.
        unsafe { self.intuition.set_pointer(self.window, self.pointer, 1, 16) };
        for (index, flags) in [(0, intuition::SB_SCREEN_BITMAP), (1, 0)] {
            // SAFETY: lo schermo è aperto.
            let buffer = unsafe { self.intuition.alloc_screen_buffer(self.screen, flags) };
            if buffer.is_null() {
                return false;
            }
            self.buffers[index] = buffer;
            // SAFETY: un ScreenBuffer appena allocato, con il suo DBufInfo.
            unsafe {
                let info = peek32(buffer, offsets::BUFFER_DBUF_INFO) as Ptr;
                poke32(info, offsets::DBUF_SAFE_REPLY_PORT, self.safe_port as u32);
                poke32(info, offsets::DBUF_DISP_REPLY_PORT, self.shown_port as u32);
            }
            let bit_map = self.bit_map(index);
            self.rast_ports[index].init(self.gfx, bit_map);
        }
        true
    }

    /// Porta lo schermo davanti a tutti.
    pub fn show(&self) {
        // SAFETY: lo schermo è aperto.
        unsafe { self.intuition.screen_to_front(self.screen) };
    }

    /// La BitMap del buffer `index`.
    #[must_use]
    pub fn bit_map(&self, index: usize) -> Ptr {
        // SAFETY: il buffer è allocato.
        unsafe { peek32(self.buffers[index], offsets::BUFFER_BIT_MAP) as Ptr }
    }

    /// Il buffer su cui si disegna ora.
    #[must_use]
    pub const fn back(&self) -> usize {
        self.back
    }

    /// La RastPort del buffer su cui si disegna.
    pub fn back_rast_port(&mut self) -> Ptr {
        self.rast_ports[self.back].as_ptr()
    }

    /// La RastPort dello schermo, per la BitMap amica.
    #[must_use]
    pub fn screen_bit_map(&self) -> Ptr {
        self.bit_map(0)
    }

    /// Carica una palette nel ViewPort dello schermo.
    pub fn load(&self, palette: &Palette) {
        // SAFETY: lo schermo è aperto e la palette finisce con uno zero.
        unsafe { self.gfx.load_rgb32(self.screen.add(offsets::SCREEN_VIEW_PORT), palette.as_ptr()) };
    }

    /// Aspetta che il buffer di dietro non sia più sullo schermo.
    pub fn wait_safe(&mut self) {
        if !self.safe_to_write {
            wait_message(self.safe_port);
            self.safe_to_write = true;
        }
    }

    /// Mostra il buffer di dietro al prossimo vertical blank, e passa all'altro.
    pub fn swap(&mut self) {
        if !self.safe_to_change {
            wait_message(self.shown_port);
            self.safe_to_change = true;
        }
        // SAFETY: il buffer è dello schermo.
        if unsafe { self.intuition.change_screen_buffer(self.screen, self.buffers[self.back]) } {
            self.safe_to_change = false;
            self.safe_to_write = false;
            self.back ^= 1;
        } else {
            // Il cambio non è partito: si ridisegna lo stesso buffer al prossimo giro.
            self.gfx.wait_tof();
        }
    }

    /// Il prossimo codice raw della tastiera, con il bit del rilascio; nulla se non ce ne sono.
    pub fn next_key(&mut self) -> Option<u16> {
        // SAFETY: la finestra è aperta.
        let port = unsafe { peek32(self.window, offsets::WINDOW_USER_PORT) as Ptr };
        loop {
            // SAFETY: la porta IDCMP della finestra.
            let message = unsafe { exec::get_msg(port) };
            if message.is_null() {
                return None;
            }
            // SAFETY: un IntuiMessage appena ricevuto: si legge e si risponde.
            let (class, code) =
                unsafe { (peek32(message, offsets::MESSAGE_CLASS), peek16(message, offsets::MESSAGE_CODE)) };
            // SAFETY: il messaggio non si usa più.
            unsafe { exec::reply_msg(message) };
            if class == intuition::IDCMP_RAWKEY {
                return Some(code);
            }
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        // Prima di liberare i buffer, il sistema deve aver finito con tutti e due.
        if !self.safe_to_change && !self.shown_port.is_null() {
            wait_message(self.shown_port);
        }
        if !self.safe_to_write && !self.safe_port.is_null() {
            wait_message(self.safe_port);
        }
        self.gfx.wait_blit();
        // SAFETY: ogni risorsa si libera una volta sola, se è stata presa, in ordine inverso.
        unsafe {
            for buffer in self.buffers {
                if !buffer.is_null() {
                    self.intuition.free_screen_buffer(self.screen, buffer);
                }
            }
            if !self.window.is_null() {
                self.intuition.clear_pointer(self.window);
                // Le risposte ai messaggi rimasti.
                while self.next_key().is_some() {}
                self.intuition.close_window(self.window);
            }
            for port in [self.shown_port, self.safe_port] {
                if !port.is_null() {
                    exec::delete_msg_port(port);
                }
            }
            if !self.pointer.is_null() {
                exec::free_mem(self.pointer, POINTER_BYTES);
            }
            if !self.screen.is_null() {
                self.intuition.close_screen(self.screen);
            }
        }
    }
}

/// Aspetta un messaggio su una porta e lo toglie.
fn wait_message(port: Ptr) {
    // SAFETY: una porta nostra; i messaggi del doppio buffer non chiedono risposta.
    unsafe {
        while exec::get_msg(port).is_null() {
            let _ = exec::wait(1 << peek8(port, offsets::PORT_SIG_BIT));
        }
    }
}

/// Il chipset AGA acceso, e il modo PAL lowres che arriva a 8 bitplane. Con la ROM AROS avviata
/// senza disco di sistema il chipset resta in modo ECS: `SetChipRev` è la funzione pubblica che
/// C:SetPatch chiama all'avvio.
fn aga(gfx: Graphics) -> bool {
    // SAFETY: GfxBase è aperta.
    let enabled = || unsafe { peek8(gfx.0, offsets::GFX_CHIP_REV_BITS) } & graphics::AA_ALICE != 0;
    if !enabled() {
        gfx.set_chip_rev(graphics::CHIP_REV_BEST);
    }
    if !enabled() {
        return false;
    }
    let handle = gfx.find_display_info(graphics::PAL_LORES);
    if handle.is_null() {
        return false;
    }
    // DimensionInfo: dopo l'intestazione di 16 byte, MaxDepth.
    let mut dimensions = [0_u32; 32];
    let buffer = dimensions.as_mut_ptr().cast::<u8>();
    // SAFETY: il buffer è di 128 byte, più di una DimensionInfo.
    let written = unsafe { gfx.get_dimensions(handle, buffer, 128, graphics::PAL_LORES) };
    // SAFETY: MaxDepth sta nei byte scritti.
    written > 18 && u32::from(unsafe { peek16(buffer, 16) }) >= DEPTH
}
