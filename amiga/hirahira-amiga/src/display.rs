//! Lo schermo: Intuition PAL lowres 320 × 256 a 8 bitplane, con il doppio buffer di
//! `AllocScreenBuffer` e `ChangeScreenBuffer`, una finestra backdrop senza bordi per i tasti e il
//! puntatore nascosto, e gli sprite dell'hardware per ciò che si muove. Chiamate di sistema
//! (ADR 0024), con quello che si è dovuto fare a mano per gli sprite descritto in [`Sprites`].

use crate::sprites::{BANK, Chain, DUMMY_LINE, Origin, SPARE};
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

    /// Tutti i colori fino a quelli del gioco, da byte RGB: quelli da `dim_from` in poi più scuri,
    /// a `level` sedicesimi (16: pieni). I colori del gioco e il banco degli sprite restano come
    /// sono: li cambia [`Palette::set`]. Si carica sempre la palette intera: con la ROM AROS, `LoadRGB32` da un
    /// colore oltre lo zero lasciava neri i primi 64 nella lista del copper dell'altro buffer.
    pub fn fill(&mut self, rgb: &[u8], dim_from: usize, level: u32) {
        self.table[0] = u32::try_from(COLOURS).unwrap_or(0) << 16;
        for (index, (slots, bytes)) in self.table[1..]
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .zip(rgb.as_chunks::<3>().0)
            .enumerate()
            .take(SPARE)
        {
            let level = if index < dim_from { 16 } else { level.min(16) };
            for (slot, &byte) in slots.iter_mut().zip(bytes) {
                *slot = (u32::from(byte) * level / 16) * 0x0101_0101;
            }
        }
        self.table[1 + COLOURS * 3] = 0;
    }

    /// Il colore `index`, da byte RGB.
    pub fn set(&mut self, index: usize, rgb: [u8; 3]) {
        for (channel, value) in rgb.into_iter().enumerate() {
            if let Some(slot) = self.table.get_mut(1 + index * 3 + channel).filter(|_| index < COLOURS) {
                *slot = u32::from(value) * 0x0101_0101;
            }
        }
    }

    /// I colori `range` fusi da quelli di `from` a quelli di `to`, byte RGB, per `share`
    /// sedicesimi.
    pub fn blend(&mut self, from: &[u8], to: &[u8], range: core::ops::Range<usize>, share: u32) {
        let share = share.min(16);
        for index in range.filter(|index| *index < COLOURS) {
            for channel in 0..3 {
                let at = index * 3 + channel;
                let (Some(&from), Some(&to)) = (from.get(at), to.get(at)) else {
                    continue;
                };
                let value = (u32::from(from) * (16 - share) + u32::from(to) * share) / 16;
                self.table[1 + at] = value * 0x0101_0101;
            }
        }
    }

    fn as_ptr(&self) -> *const u32 {
        self.table.as_ptr()
    }

    /// Solo i 16 colori da `first`, nel formato di `LoadRGB32`.
    fn bank(&self, first: usize) -> [u32; 1 + 16 * 3 + 1] {
        let mut table = [0; 1 + 16 * 3 + 1];
        table[0] = 16 << 16 | u32::try_from(first).unwrap_or(0);
        let at = 1 + first.min(COLOURS - 16) * 3;
        table[1..=48].copy_from_slice(&self.table[at..at + 48]);
        table
    }
}

impl Default for Palette {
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
    /// Il puntatore vuoto: largo 64 se c'è `pointerclass`, se no quello di prima.
    pointer: Pointer,
    sprites: Option<Sprites>,
    buffers: [Ptr; 2],
    safe_port: Ptr,
    shown_port: Ptr,
    /// Il buffer su cui si disegna; l'altro è sullo schermo.
    back: usize,
    safe_to_write: bool,
    safe_to_change: bool,
}

/// Il puntatore vuoto di prima di `pointerclass`: controllo, una riga trasparente e fine, in
/// Chip RAM.
const POINTER_BYTES: u32 = 12;

/// Il puntatore vuoto.
#[derive(Debug)]
enum Pointer {
    /// Nessuno ancora.
    None,
    /// Un oggetto di `pointerclass` largo 64 pixel, con la sua BitMap vuota. Così il sistema
    /// mette gli sprite larghi 64 in `FMODE` per tutto lo schermo.
    Wide { object: Ptr, bit_map: Ptr },
    /// I dati di `SetPointer`, largo 16: allora gli sprite dell'hardware non si usano.
    Narrow(Ptr),
}

/// I canali degli sprite del gioco, nell'ordine delle catene: 2 e 3 uniti per la coppia, 5 da solo
/// per i quadrati di atterraggio, 4 e 6 per i petali. Lo 0 è del puntatore; 1 e 7 restano liberi:
/// da soli leggerebbero i colori della coppia.
pub const NUMBERS: [u32; CHANNELS] = [2, 3, 5, 4, 6];
/// Quanti canali usa il gioco.
pub const CHANNELS: usize = 5;
const _: () = assert!(
    NUMBERS[PETALS] as usize == crate::petals::CHANNELS[0]
        && NUMBERS[PETALS + 1] as usize == crate::petals::CHANNELS[1]
);
/// Le catene, per nome.
pub const PAIR_EVEN: usize = 0;
/// La metà dispari della coppia.
pub const PAIR_ODD: usize = 1;
/// I quadrati di atterraggio.
pub const LANDING: usize = 2;
/// La prima delle due catene dei petali.
pub const PETALS: usize = 3;
/// Le parole di una catena di un canale in Chip RAM.
pub const CHAIN_WORDS: usize = 2048;
/// Le catene dei canali, in memoria nostra.
pub type Chains = [Chain<CHAIN_WORDS>; CHANNELS];
/// I registri del chipset per la `UCopList`, come indirizzi.
const BPLCON4: u32 = 0x00DF_F10C;
const SPR0PTH: u32 = 0x00DF_F120;
const SPR0POS: u32 = 0x00DF_F140;

/// Gli sprite dell'hardware del gioco, con le chiamate di sistema dove funzionano e a mano dove
/// no. Provato in Copperline con la ROM AROS:
///
/// - **I canali** si prenotano con `GetSprite`, come chiede il sistema, così nessun altro li usa.
/// - **La larghezza** di 64 pixel la mette il sistema: il puntatore vuoto è un oggetto di
///   `pointerclass` largo 64 (`POINTERA_WordWidth` 4), e da lì il sistema scrive i bit degli
///   sprite in `FMODE` per tutto lo schermo, senza toccare quelli dei bitplane.
/// - **I dati** no: con la ROM AROS `AllocSpriteDataA` dà un `ExtSprite` senza dati e rifiuta
///   `SPRITEA_Attached`, `ChangeExtSpriteA` con quello sprite blocca la macchina qualche
///   fotogramma dopo, e `MoveSprite` scrive le posizioni nei registri invece che nei dati. Così
///   le catene di dati degli sprite, con le parole di controllo, le scrive il gioco nella sua
///   Chip RAM ([`crate::sprites::Chain`]).
/// - **I banchi dei colori**: 240 per gli sprite dispari e per quelli uniti, 224 per i pari da
///   soli. `VideoControl` con `VTAG_SPODD_BASE_SET` e `VTAG_SPEVEN_BASE_SET` si chiama, ma la ROM
///   AROS lo registra senza applicarlo; lo mette anche la `UCopList` con `CMOVE` di `BPLCON4`.
/// - **I puntatori dei canali**: una `UCopList` sul ViewPort dello schermo, all'inizio dello
///   schermo, punta ogni canale alla sua catena con `CMOVE` di `SPRxPT`, e scrive `SPRxPOS` e
///   `SPRxCTL` di una riga finta ([`DUMMY_LINE`]): il copper del sistema arriva al ViewPort
///   dopo che il DMA ha già letto le parole di controllo del fotogramma, e solo così ne legge di
///   nuove. Dopo la riga finta il DMA legge tutto dalla catena, che cambia senza ricostruire le
///   liste del copper.
/// - **Quando scrivere**: le catene si copiano in Chip RAM subito dopo il cambio di buffer, mentre
///   il fascio è sopra la riga finta o sotto il campo ([`Display::commit`]), con `VBeamPos`.
#[derive(Debug)]
struct Sprites {
    /// In Chip RAM: le `SimpleSprite` dei canali prenotati, poi le catene, allineate a 8 byte per
    /// il DMA a 64 bit.
    memory: Ptr,
    taken: [bool; CHANNELS],
    origin: Origin,
}

/// La Chip RAM degli sprite: le `SimpleSprite` in 64 byte, poi le catene.
const SPRITES_HEAD: usize = 64;
const _: () = assert!(CHANNELS * offsets::SIMPLE_SPRITE_SIZE <= SPRITES_HEAD);
#[allow(clippy::cast_possible_truncation, reason = "circa 16 KB")]
const SPRITES_BYTES: u32 = (SPRITES_HEAD + CHANNELS * CHAIN_WORDS * 2) as u32;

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
            pointer: Pointer::None,
            sprites: None,
            buffers: [core::ptr::null_mut(); 2],
            safe_port: core::ptr::null_mut(),
            shown_port: core::ptr::null_mut(),
            back: 1,
            safe_to_write: true,
            safe_to_change: true,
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
        self.safe_port = exec::create_msg_port();
        self.shown_port = exec::create_msg_port();
        if self.window.is_null() || self.safe_port.is_null() || self.shown_port.is_null() {
            return false;
        }
        self.pointer = self.hide_pointer();
        if matches!(self.pointer, Pointer::None) {
            return false;
        }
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
        }
        if matches!(self.pointer, Pointer::Wide { .. }) {
            self.sprites = self.take_sprites();
        }
        true
    }

    /// Nasconde il puntatore con uno vuoto largo 64, se c'è `pointerclass`, o largo 16.
    fn hide_pointer(&self) -> Pointer {
        use intuition::{
            POINTERA_BIT_MAP, POINTERA_WORD_WIDTH, POINTERA_X_RESOLUTION, POINTERXRESN_LORES, TAG_DONE,
            WA_POINTER,
        };
        let bit_map = self.gfx.alloc_bit_map((64, 1), 2, graphics::BMF_CLEAR, core::ptr::null_mut());
        if !bit_map.is_null() {
            let tags = [
                POINTERA_BIT_MAP,
                bit_map as u32,
                POINTERA_WORD_WIDTH,
                4,
                POINTERA_X_RESOLUTION,
                POINTERXRESN_LORES,
                TAG_DONE,
            ];
            // SAFETY: le tag finiscono con TAG_DONE e la BitMap vive quanto l'oggetto.
            let object = unsafe { self.intuition.new_object(b"pointerclass\0", &tags) };
            if !object.is_null() {
                // SAFETY: la finestra è aperta; l'oggetto vive finché la finestra lo usa.
                unsafe {
                    self.intuition.set_window_pointer(self.window, &[WA_POINTER, object as u32, TAG_DONE]);
                };
                return Pointer::Wide { object, bit_map };
            }
            // SAFETY: non la usa nessuno.
            unsafe { self.gfx.free_bit_map(bit_map) };
        }
        let data = exec::alloc_mem(POINTER_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if data.is_null() {
            return Pointer::None;
        }
        // SAFETY: la finestra è aperta e il puntatore sta in Chip RAM finché la finestra vive.
        unsafe { self.intuition.set_pointer(self.window, data, 1, 16) };
        Pointer::Narrow(data)
    }

    /// Prenota i canali del gioco, prepara la loro Chip RAM e la `UCopList` che li punta alle
    /// catene; nulla se un canale è già di altri o manca la memoria, e allora la coppia va nel
    /// campo, e i petali non ci sono.
    fn take_sprites(&self) -> Option<Sprites> {
        let memory = exec::alloc_mem(SPRITES_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if memory.is_null() {
            return None;
        }
        let mut sprites = Sprites { memory, taken: [false; CHANNELS], origin: Origin::PAL };
        for (index, (taken, number)) in sprites.taken.iter_mut().zip(NUMBERS).enumerate() {
            // SAFETY: la SimpleSprite sta nella nostra Chip RAM finché il canale è nostro.
            let got = unsafe { self.gfx.get_sprite(memory.add(index * offsets::SIMPLE_SPRITE_SIZE), number) };
            *taken = got == number.cast_signed();
        }
        let list = exec::alloc_mem(offsets::U_COP_LIST_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        if !sprites.taken.iter().all(|taken| *taken) || list.is_null() {
            if !list.is_null() {
                // SAFETY: appena allocata, non la usa nessuno.
                unsafe { exec::free_mem(list, offsets::U_COP_LIST_SIZE) };
            }
            sprites.release(self.gfx);
            return None;
        }
        let gfx = self.gfx;
        let bank = u32::try_from(BANK).unwrap_or(0);
        let spare = u32::try_from(SPARE).unwrap_or(0);
        // SAFETY: lo schermo è aperto; la UCopList è nostra finché non la si dà al ViewPort, che
        // poi la libera con lo schermo.
        unsafe {
            let view_port = self.screen.add(offsets::SCREEN_VIEW_PORT);
            let color_map = peek32(view_port, offsets::VIEW_PORT_COLOR_MAP) as Ptr;
            let tags = [graphics::VTAG_SPODD_BASE_SET, bank, graphics::VTAG_SPEVEN_BASE_SET, spare, 0];
            let _ = gfx.video_control(color_map, &tags);
            let _ = gfx.u_copper_list_init(list, u32::try_from(2 + 4 * CHANNELS + 1).unwrap_or(0));
            gfx.c_wait(list, 0, 0);
            // Il banco degli sprite pari, poi quello dei dispari: i quattro bit alti del primo
            // colore. Gli sprite uniti leggono quello dei dispari.
            gfx.c_move(list, BPLCON4, (spare >> 4) << 4 | bank >> 4);
            for (index, number) in NUMBERS.into_iter().enumerate() {
                let chain = sprites.chain(index) as u32;
                gfx.c_move(list, SPR0PTH + 4 * number, chain >> 16);
                gfx.c_move(list, SPR0PTH + 4 * number + 2, chain & 0xFFFF);
                let (pos, ctl) = sprites.origin.control((0, DUMMY_LINE), 1, false);
                gfx.c_move(list, SPR0POS + 8 * number, u32::from(pos));
                gfx.c_move(list, SPR0POS + 8 * number + 2, u32::from(ctl));
            }
            gfx.c_wait(list, 10_000, 255);
            exec::forbid();
            poke32(view_port, offsets::VIEW_PORT_U_COP_INS, list as u32);
            exec::permit();
            self.intuition.make_screen(self.screen);
            self.intuition.rethink_display();
        }
        Some(sprites)
    }

    /// Vero se la coppia e le sagome vanno sugli sprite dell'hardware.
    #[must_use]
    pub const fn has_sprites(&self) -> bool {
        self.sprites.is_some()
    }

    /// Copia in Chip RAM le parole cambiate delle catene, subito dopo il cambio di buffer: se il
    /// fascio è già dove il DMA legge le catene, aspetta il prossimo vertical blank, e gli sprite
    /// arrivano un fotogramma dopo il campo. Vero se ha aspettato.
    pub fn commit(&self, chains: &mut Chains) -> bool {
        let Some(sprites) = &self.sprites else {
            return false;
        };
        let mut changed = chains.iter_mut().map(Chain::take_changed);
        let ranges: [Option<core::ops::Range<usize>>; CHANNELS] =
            core::array::from_fn(|_| changed.next().flatten());
        if ranges.iter().all(Option::is_none) {
            return false;
        }
        let beam = self.gfx.v_beam_pos() & 0x1FF;
        // I petali arrivano fino in fondo allo schermo.
        let busy = u32::from(sprites.origin.v) + u32::try_from(DUMMY_LINE).unwrap_or(0)
            ..=u32::from(sprites.origin.v) + HEIGHT;
        let waited = busy.contains(&beam);
        if waited {
            self.gfx.wait_tof();
        }
        for (index, (chain, range)) in chains.iter().zip(ranges).enumerate() {
            let Some(range) = range else {
                continue;
            };
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte, le catene a 8")]
            let target = sprites.chain(index).cast::<u16>();
            for (at, word) in chain.words()[range.clone()].iter().enumerate() {
                // SAFETY: la catena sta nella nostra Chip RAM, lunga CHAIN_WORDS parole.
                unsafe { target.add(range.start + at).write_volatile(*word) };
            }
        }
        waited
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

    /// Carica solo i 16 colori da `first`: un banco degli sprite.
    pub fn load_bank(&self, palette: &Palette, first: usize) {
        let table = palette.bank(first);
        // SAFETY: lo schermo è aperto e la tabella finisce con uno zero.
        unsafe { self.gfx.load_rgb32(self.screen.add(offsets::SCREEN_VIEW_PORT), table.as_ptr()) };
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
                match self.pointer {
                    Pointer::Wide { .. } => {
                        self.intuition.set_window_pointer(self.window, &[intuition::WA_POINTER, 0, 0]);
                    }
                    Pointer::Narrow(_) => self.intuition.clear_pointer(self.window),
                    Pointer::None => {}
                }
                // Le risposte ai messaggi rimasti.
                while self.next_key().is_some() {}
                self.intuition.close_window(self.window);
            }
            for port in [self.shown_port, self.safe_port] {
                if !port.is_null() {
                    exec::delete_msg_port(port);
                }
            }
            match self.pointer {
                Pointer::Wide { object, bit_map } => {
                    self.intuition.dispose_object(object);
                    self.gfx.free_bit_map(bit_map);
                }
                Pointer::Narrow(data) => exec::free_mem(data, POINTER_BYTES),
                Pointer::None => {}
            }
            if !self.screen.is_null() {
                // Chiudendo lo schermo il sistema libera anche la UCopList.
                self.intuition.close_screen(self.screen);
            }
        }
        if let Some(sprites) = &mut self.sprites {
            // Le liste del copper degli altri schermi puntano di nuovo i canali dal prossimo
            // fotogramma: poi la Chip RAM delle catene si può liberare.
            self.gfx.wait_tof();
            self.gfx.wait_tof();
            sprites.release(self.gfx);
        }
    }
}

impl Sprites {
    /// La catena del canale `index`, in Chip RAM.
    fn chain(&self, index: usize) -> Ptr {
        self.memory.wrapping_add(SPRITES_HEAD + index * CHAIN_WORDS * 2)
    }

    /// Restituisce i canali presi e la Chip RAM.
    fn release(&mut self, gfx: Graphics) {
        for (taken, number) in self.taken.iter_mut().zip(NUMBERS) {
            if core::mem::take(taken) {
                gfx.free_sprite(number);
            }
        }
        if !self.memory.is_null() {
            // SAFETY: allocata da `take_sprites` con questa misura; il DMA non la legge più.
            unsafe { exec::free_mem(self.memory, SPRITES_BYTES) };
            self.memory = core::ptr::null_mut();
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
