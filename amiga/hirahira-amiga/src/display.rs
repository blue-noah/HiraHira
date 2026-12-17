//! Lo schermo: Intuition PAL hires interlacciato 640 × 512 a 6 bitplane, 64 colori più quelli che
//! il copper ricarica a fasce ([`crate::copper`]), con il doppio buffer di `AllocScreenBuffer`,
//! una finestra backdrop senza bordi per i tasti e il puntatore nascosto, e gli sprite
//! dell'hardware per ciò che si muove. Chiamate di sistema (ADR 0024), con quello che si è dovuto
//! fare a mano per gli sprite descritto in [`Sprites`], e il cambio di buffer senza
//! `ChangeScreenBuffer` descritto in [`crate::hooks`]: con la ROM AROS costava 3,3 ms per
//! semiquadro sul 68030 e 11,5 sull'A1200 di serie, e con la Kickstart 3.1 non porta sullo schermo
//! il salto nuovo della `UCopList`, quindi nemmeno i colori nuovi.

use crate::blits::Queue;
use crate::blitter::Surface;
use crate::copper::{self, Channel, Placed, Plan, Program};
use crate::hooks::{Hooks, Planes};
use crate::sprites::{Chain, DUMMY_LINE, Origin, Target, Write};
use crate::sys::exec;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::{self, Intuition};
use crate::sys::{Ptr, offsets, peek8, peek16, peek32, poke32};

/// Larghezza dello schermo.
pub const WIDTH: u32 = 640;
/// Altezza dello schermo.
pub const HEIGHT: u32 = 512;
/// Bitplane.
pub const DEPTH: u32 = 6;
/// Colori.
pub const COLOURS: usize = 1 << DEPTH;
/// Il modo dello schermo.
const MODE: u32 = graphics::PAL_HIRES_LACE;

/// Perché lo schermo non si apre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Manca il chipset AGA, o il modo PAL hires interlacciato a 64 colori.
    NoAga,
    /// Lo schermo, la finestra o i buffer non si aprono.
    NoScreen,
    /// I buffer non sono interleaved, o manca la memoria della coda dei blit.
    Blitter,
    /// Nelle liste del copper del sistema mancano i puntatori dei bitplane o il salto alla nostra.
    Copper,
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

    /// Tutti i colori, da byte RGB, a `level` sedicesimi (16: pieni).
    pub fn fill(&mut self, rgb: &[[u8; 3]; COLOURS], level: u32) {
        self.table[0] = u32::try_from(COLOURS).unwrap_or(0) << 16;
        for (slots, colour) in self.table[1..].as_chunks_mut::<3>().0.iter_mut().zip(rgb) {
            for (slot, &byte) in slots.iter_mut().zip(colour) {
                *slot = (u32::from(byte) * level.min(16) / 16) * 0x0101_0101;
            }
        }
        self.table[1 + COLOURS * 3] = 0;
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
    /// I piani dei due buffer.
    planes: [Planes; 2],
    /// Le liste del copper del sistema, del semiquadro lungo e del corto, con i posti dove si
    /// cambia buffer.
    system: [Option<SystemList>; 2],
    /// Il buffer su cui si disegna; l'altro è sullo schermo.
    back: usize,
    /// La nostra lista del copper a cui salta ora il sistema.
    shown_list: u32,
    /// Vero se il buffer di prima resta sullo schermo fino al prossimo vertical blank.
    old_shown: bool,
    /// Vero dopo [`Display::show`].
    shown: bool,
    /// Le righe di semiquadro, dalla prima del ViewPort, in cui il copper carica colori in un
    /// altro banco: la barra di debug lì non scrive `COLOR00`.
    banked: [u32; copper::BANKED_LINES / 32],
    /// La coda dei blit del fotogramma: [`Display::swap`] la aspetta.
    queue: Option<Queue>,
}

/// Una lista del copper del sistema: dove comincia, e i suoi posti.
#[derive(Clone, Copy, Debug)]
struct SystemList {
    start: *mut u16,
    hooks: Hooks,
}

/// Le istruzioni che si leggono al più in una lista del sistema, cercandone la fine.
const SYSTEM_MAX_INSTRUCTIONS: usize = 4096;
/// Quanto un puntatore del sistema può distare dal piano: due righe interleaved.
const SYSTEM_REACH: u32 = 2 * WIDTH / 8 * DEPTH;

/// Le righe prima del ViewPort in cui la lista di sistema carica i colori.
const SYSTEM_LOADS: u16 = 16;
/// Le istruzioni del copper per riga, al più, con 6 piani hires: una stima per difetto, così le
/// righe dei caricamenti sono di più.
const MOVES_PER_LINE: u16 = 12;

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

/// I canali degli sprite del gioco, nell'ordine delle catene: 2+3 uniti per il perno della coppia,
/// 4+5 per il satellite, ognuno largo 64 pixel; 6 per i petali. Lo 0 è del puntatore; 1 e 7 sono
/// liberi, da quando i quadrati di atterraggio stanno nel campo.
pub const NUMBERS: [u32; CHANNELS] = [2, 3, 4, 5, 6];
/// Quanti canali usa il gioco.
pub const CHANNELS: usize = 5;
const _: () = assert!(NUMBERS[PETALS] as usize == crate::petals::CHANNELS[0]);
/// La prima catena della coppia: il perno, pari e dispari, poi il satellite.
pub const PAIR: usize = 0;
/// La catena dei petali.
pub const PETALS: usize = 4;
/// Le parole di una catena di un canale in Chip RAM.
pub const CHAIN_WORDS: usize = 1024;
/// Le catene dei canali, in memoria nostra.
pub type Chains = [Chain<CHAIN_WORDS>; CHANNELS];
/// I registri del chipset sono a `$DFF000`.
const CUSTOM: u32 = 0x00DF_F000;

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
/// - **I colori e i puntatori dei canali**: una `UCopList` sul ViewPort dello schermo
///   ([`crate::copper::Program`]). In cima punta ogni canale alla sua catena con `CMOVE` di
///   `SPRxPT`, e scrive `SPRxPOS` e `SPRxCTL` di una riga finta ([`DUMMY_LINE`]): il copper del
///   sistema arriva al ViewPort dopo che il DMA ha già letto le parole di controllo del
///   fotogramma, e solo così ne legge di nuove. Poi i banchi degli sprite con `BPLCON4`, gli sprite
///   hires con `BPLCON3`, e i colori: quelli della cima e, a ogni fascia, quelli del dipinto.
///   La `UCopList` è solo un salto a una delle nostre due liste, che il sistema copia nelle sue
///   liste dei due semiquadri; per cambiare i colori si scrive l'altra lista
///   ([`Display::recolour`]) e il gioco cambia il salto lì, insieme al buffer
///   ([`Display::swap`], [`crate::hooks`]).
/// - **Quando scrivere**: un pezzo prende una riga su due, e quali dipende dal semiquadro e dalla
///   sua riga in alto; ogni canale ha quindi due catene in Chip RAM, una per variante. Subito dopo
///   il vertical blank ([`Display::commit`]) si scrive per ogni canale la catena intera se cambia
///   l'immagine, solo le due parole di controllo se il pezzo si sposta, e il puntatore del canale
///   nelle due liste del copper se cambia la variante.
/// - **I banchi della coppia**: i cambi di `BPLCON4` riga per riga che non stanno nei posti fissi
///   della lista vanno in blocchi fuori dalla lista ([`crate::copper`]), in una Chip RAM a parte,
///   tutta in una pagina di 64 KB ([`Jumps`]): ogni posto salta sempre, al suo blocco o al suo
///   ritorno, e il gioco cambia solo la metà bassa dell'indirizzo, una parola. Così il copper, anche
///   se legge la lista mentre il gioco la scrive, salta sempre a un blocco intero. I blocchi si
///   scrivono quando si prepara il semiquadro, nell'area che i salti non indicano
///   ([`Display::write_pair`]); dopo il vertical blank restano le parole dei posti fissi e i salti
///   ([`Display::jump_pair`]). Il blocco dell'ultimo posto prima della riga 256 del fascio torna
///   all'attesa della riga 255 ([`crate::copper::Program::resume`]).
#[derive(Debug)]
struct Sprites {
    /// In Chip RAM: le `SimpleSprite` dei canali prenotati, poi le catene, allineate a 8 byte per
    /// il DMA a 64 bit.
    memory: Ptr,
    taken: [bool; CHANNELS],
    origin: Origin,
    /// Le istruzioni della `UCopList`, per riscrivere dove salta.
    instructions: Ptr,
    /// Quale delle nostre due liste del copper è quella della `UCopList`.
    current: usize,
    /// Quali delle due liste hanno tutto il programma di adesso, oltre ai colori dello schermo:
    /// solo in quelle basta riscrivere i colori dello schermo.
    whole: [bool; 2],
    /// Dove punta ogni canale: la catena vuota o una delle sue due varianti.
    pointed: [Target; CHANNELS],
    /// I salti della coppia.
    jumps: Jumps,
}

/// La Chip RAM dei salti della coppia, in una pagina di 64 KB: per ognuna delle due liste vere i
/// ritorni dei posti, tre istruzioni l'uno, poi due aree per i blocchi. Il gioco scrive i blocchi
/// di un semiquadro nell'area che la lista non usa, poi fa saltare lì i posti: l'altra area resta
/// intera finché il copper può leggerla, fino al vertical blank dopo.
#[derive(Debug)]
struct Jumps {
    memory: Ptr,
    /// L'area dei blocchi di ogni lista in cui saltano i posti ora.
    area: [usize; 2],
}

/// Le parole del ritorno di un posto: `COP2LCH`, `COP2LCL` e `COPJMP2`.
const RETURN_WORDS: usize = 6;
/// Le parole di un'area di blocchi: per ogni cambio un'attesa e un `MOVE`, e il ritorno di ogni
/// posto.
const AREA_WORDS: usize = 4 * copper::MAX_CHANGES + RETURN_WORDS * copper::ENTRIES;
/// Le parole dei salti di una lista: i ritorni e le due aree.
const JUMP_LIST_WORDS: usize = RETURN_WORDS * copper::ENTRIES + 2 * AREA_WORDS;
#[allow(clippy::cast_possible_truncation, reason = "circa 3 KB")]
const JUMPS_BYTES: u32 = (2 * JUMP_LIST_WORDS * 2) as u32;

/// La Chip RAM degli sprite: le `SimpleSprite` in 96 byte, poi le catene, due per canale, una per
/// ciascuna delle due righe su due ([`crate::sprites::Shown`]), poi la catena vuota e le liste.
const SPRITES_HEAD: usize = 96;
/// Una `CopIns`: il codice, poi due parole.
const COPINS_SIZE: usize = 6;
const _: () = assert!(CHANNELS * offsets::SIMPLE_SPRITE_SIZE <= SPRITES_HEAD);
#[allow(clippy::cast_possible_truncation, reason = "circa 14 KB")]
const SPRITES_BYTES: u32 = (EMPTY_AT + EMPTY_WORDS * 2 + 2 * LIST_WORDS * 2) as u32;
/// La catena vuota: la riga finta e la fine, tutte a zero.
const EMPTY_WORDS: usize = 16;
const EMPTY_AT: usize = SPRITES_HEAD + CHANNELS * 2 * CHAIN_WORDS * 2;
/// Le parole di una delle nostre liste del copper: due per istruzione, più l'attesa della riga
/// 256 e la fine.
const LIST_WORDS: usize = crate::copper::LIST_WORDS;
/// I registri del salto alla seconda lista del copper.
const COP2LCH: u32 = 0x084;
const COP2LCL: u32 = 0x086;
const COPJMP2: u32 = 0x08A;

impl Display {
    /// Accende AGA se serve, apre lo schermo dietro gli altri con questa palette, la finestra e
    /// i buffer.
    ///
    /// # Errors
    ///
    /// [`Problem`] se manca AGA o lo schermo non si apre; quello che si era aperto si chiude.
    pub fn open(
        gfx: Graphics,
        intuition: Intuition,
        palette: &Palette,
        program: &mut Program,
        nasty: bool,
    ) -> Result<Self, Problem> {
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
            planes: [[0; DEPTH as usize]; 2],
            system: [None; 2],
            back: 1,
            shown_list: 0,
            old_shown: false,
            shown: false,
            banked: [u32::MAX; copper::BANKED_LINES / 32],
            queue: None,
        };
        if !display.open_all(palette, program) {
            return Err(Problem::NoScreen);
        }
        let interleaved = (0..2).all(|index| {
            // SAFETY: le BitMap dei buffer, aperti.
            let (row, first, second) = unsafe {
                let bit_map = display.bit_map(index);
                (
                    peek16(bit_map, offsets::BIT_MAP_BYTES_PER_ROW),
                    peek32(bit_map, offsets::BIT_MAP_PLANES),
                    peek32(bit_map, offsets::BIT_MAP_PLANES + 4),
                )
            };
            u32::from(row) == WIDTH / 8 * DEPTH && second.wrapping_sub(first) == WIDTH / 8
        });
        display.queue = Queue::new(gfx, nasty);
        if !interleaved || display.queue.is_none() {
            return Err(Problem::Blitter);
        }
        for index in 0..2 {
            let base = display.surface(index).base;
            display.planes[index] =
                core::array::from_fn(|plane| base + WIDTH / 8 * u32::try_from(plane).unwrap_or(0));
        }
        if let Some(sprites) = &display.sprites {
            display.shown_list = sprites.list(sprites.current) as u32;
        }
        Ok(display)
    }

    fn open_all(&mut self, palette: &Palette, program: &mut Program) -> bool {
        use intuition::{
            CUSTOM_SCREEN, IDCMP_RAWKEY, SA_BEHIND, SA_COLORS32, SA_DEPTH, SA_DISPLAY_ID, SA_DRAGGABLE,
            SA_EXCLUSIVE, SA_HEIGHT, SA_INTERLEAVED, SA_QUIET, SA_SHOW_TITLE, SA_TITLE, SA_TYPE, SA_WIDTH,
            TAG_DONE, WA_ACTIVATE, WA_BACKDROP, WA_BORDERLESS, WA_CUSTOM_SCREEN, WA_HEIGHT, WA_IDCMP,
            WA_LEFT, WA_NO_CARE_REFRESH, WA_RMB_TRAP, WA_SIMPLE_REFRESH, WA_TOP, WA_WIDTH,
        };
        let title = b"HiraHira\0";
        let screen_tags = [
            SA_DISPLAY_ID,
            MODE,
            SA_WIDTH,
            WIDTH,
            SA_HEIGHT,
            HEIGHT,
            SA_DEPTH,
            DEPTH,
            SA_COLORS32,
            palette.as_ptr() as u32,
            SA_INTERLEAVED,
            1,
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
        if self.window.is_null() {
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
        }
        if matches!(self.pointer, Pointer::Wide { .. }) {
            self.sprites = self.take_sprites(program);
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

    /// Prenota i canali del gioco, prepara la loro Chip RAM e la `UCopList` del programma
    /// `program`, con i canali puntati alle catene; nulla se un canale è già di altri o manca la
    /// memoria, e allora la coppia va nel campo, e i petali non ci sono.
    fn take_sprites(&self, program: &mut Program) -> Option<Sprites> {
        let memory = exec::alloc_mem(SPRITES_BYTES, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if memory.is_null() {
            return None;
        }
        let jumps = alloc_in_page(JUMPS_BYTES);
        let mut sprites = Sprites {
            memory,
            taken: [false; CHANNELS],
            origin: Origin::PAL,
            instructions: core::ptr::null_mut(),
            current: 0,
            whole: [false; 2],
            pointed: [Target::Variant(0); CHANNELS],
            jumps: Jumps { memory: jumps, area: [0; 2] },
        };
        if jumps.is_null() {
            sprites.release(self.gfx);
            return None;
        }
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
        let dummy = sprites.origin.control(0, DUMMY_LINE, 1, false);
        let channels: [Channel; CHANNELS] = core::array::from_fn(|index| Channel {
            number: u16::try_from(NUMBERS[index]).unwrap_or(0),
            chain: sprites.chain(index, Target::Variant(0)) as u32,
            control: dummy,
        });
        // I colori tornano neri: li rimette il gioco, che li ricarica dopo aver aperto lo schermo.
        program.rebuild(&channels);
        sprites.install_jumps(program);
        let gfx = self.gfx;
        // SAFETY: lo schermo è aperto; la UCopList è nostra finché non la si dà al ViewPort, che
        // poi la libera con lo schermo.
        unsafe {
            let view_port = self.screen.add(offsets::SCREEN_VIEW_PORT);
            sprites.write_list(0, program);
            let target = sprites.list(0) as u32;
            let _ = gfx.u_copper_list_init(list, 8);
            gfx.c_wait(list, 0, 0);
            gfx.c_move(list, CUSTOM + COP2LCH, target >> 16);
            gfx.c_move(list, CUSTOM + COP2LCL, target & 0xFFFF);
            gfx.c_move(list, CUSTOM + COPJMP2, 0);
            gfx.c_wait(list, 10_000, 255);
            // UCopList: FirstCopList a 4; CopList: CopIns a 12.
            let first = peek32(list, 4) as Ptr;
            sprites.instructions = peek32(first, 12) as Ptr;
            exec::forbid();
            poke32(view_port, offsets::VIEW_PORT_U_COP_INS, list as u32);
            exec::permit();
            self.intuition.make_screen(self.screen);
            self.intuition.rethink_display();
        }
        Some(sprites)
    }

    /// Le parole della nostra lista del copper diverse dal programma, più le istruzioni della
    /// `UCopList` che non saltano lì: 0 se è tutto come deve.
    #[must_use]
    pub fn copper_mismatches(&self, program: &Program) -> u32 {
        let Some(sprites) = &self.sprites else {
            return 0;
        };
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
        let list = sprites.list(sprites.current).cast::<u16>();
        let mut wrong = 0;
        copper::raw(program, sprites.origin.v, sprites.current, |at, word| {
            // SAFETY: la nostra lista, lunga LIST_WORDS parole.
            wrong += usize::from(unsafe { list.add(at).read_volatile() } != word);
        });
        let target = sprites.list(sprites.current) as u32;
        for (index, register, value) in [(1, COP2LCH, target >> 16), (2, COP2LCL, target & 0xFFFF)] {
            let copins = sprites.instructions.wrapping_add(index * COPINS_SIZE);
            // SAFETY: le CopIns della nostra UCopList.
            let (first, second) = unsafe { (peek16(copins, 2), peek16(copins, 4)) };
            wrong += usize::from(u32::from(first & 0x1FE) != register || u32::from(second) != value);
        }
        u32::try_from(wrong).unwrap_or(u32::MAX)
    }

    /// Scrive `program` nella nostra lista del copper che non si vede, e fa saltare lì la
    /// `UCopList`, per quando il sistema rifà le sue liste. Sullo schermo il salto nuovo arriva
    /// con il prossimo [`Display::swap`], e con lui i colori nuovi, tutti insieme con il buffer.
    /// Con `values_only` sono cambiati solo i valori dei colori, non le istruzioni: le righe con un
    /// altro banco restano quelle, e non si ricontano.
    pub fn recolour(&mut self, program: &Program, values_only: bool) {
        let Some(sprites) = &mut self.sprites else {
            return;
        };
        let back = 1 - sprites.current;
        if values_only && sprites.whole[back] {
            // Cambiano solo i colori dello schermo: si riscrivono le loro parole, non tutta la lista.
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
            let target = sprites.list(back).cast::<u16>();
            program.screen_words(sprites.origin.v, |at, word| {
                if at < LIST_WORDS {
                    // SAFETY: la nostra lista, lunga LIST_WORDS parole.
                    unsafe { target.add(at).write_volatile(word) };
                }
            });
        } else {
            sprites.write_list(back, program);
            // L'altra lista ha ancora il programma di prima, se questo è cambiato.
            sprites.whole[1 - back] &= values_only;
            sprites.whole[back] = true;
        }
        let target = sprites.list(back) as u32;
        for (index, value) in [(1, target >> 16), (2, target & 0xFFFF)] {
            #[allow(clippy::cast_ptr_alignment, reason = "le CopIns stanno su parole")]
            let copins = sprites.instructions.wrapping_add(index * COPINS_SIZE + 4).cast::<u16>();
            // SAFETY: le CopIns della nostra UCopList: il valore di un CMOVE.
            unsafe { copins.write_volatile(u16::try_from(value).unwrap_or(0)) };
        }
        sprites.current = back;
        if !values_only {
            self.banked = program.banked_lines(MOVES_PER_LINE);
        }
    }

    /// La barra di debug: scrive `rgb`, `0RGB` a 12 bit, in `COLOR00`, appena il copper non sta
    /// caricando colori in un altro banco, che cambierebbe un altro colore. La lista di sistema
    /// rimette il colore vero in cima a ogni semiquadro.
    pub fn bar(&self, rgb: u16) {
        // Senza sprite non c'è la nostra lista, né la tavola delle righe.
        let Some(sprites) = &self.sprites else {
            return;
        };
        let top = sprites.origin.v;
        loop {
            // SAFETY: VPOSR e VHPOSR si leggono su ogni Amiga, senza effetti.
            let (high, low) = unsafe {
                (
                    core::ptr::read_volatile((CUSTOM + 4) as *const u16),
                    core::ptr::read_volatile((CUSTOM + 6) as *const u16),
                )
            };
            let line = (high & 1) << 8 | low >> 8;
            let banked = match line.checked_sub(top) {
                None => line + SYSTEM_LOADS >= top,
                Some(line) => {
                    self.banked.get(usize::from(line) / 32).is_none_or(|word| word >> (line % 32) & 1 == 1)
                }
            };
            if !banked {
                break;
            }
        }
        // SAFETY: COLOR00, con il banco 0 e LOCT spento in questa riga.
        unsafe { core::ptr::write_volatile((CUSTOM + 0x180) as *mut u16, rgb) };
    }

    /// Il valore di `FMODE` (`$1FC`) che il sistema scrive nelle sue liste del copper, se lo
    /// scrive: quante parole il chipset legge per ogni accesso ai bitplane e agli sprite.
    #[must_use]
    pub fn fmode(&self) -> Option<u16> {
        const FMODE: u16 = 0x1FC;
        self.system_lists().into_iter().filter(|start| !start.is_null()).find_map(|start| {
            // L'ultimo, quello che resta per lo schermo.
            list_words(start)
                .as_chunks::<2>()
                .0
                .iter()
                .rfind(|&&[code, _]| code & 1 == 0 && code & 0x1FE == FMODE)
                .map(|&[_, value]| value)
        })
    }

    /// Vero se la coppia va sugli sprite dell'hardware.
    #[must_use]
    pub const fn has_sprites(&self) -> bool {
        self.sprites.is_some()
    }

    /// Le scritture degli sprite di questo semiquadro, subito dopo il vertical blank: per ogni
    /// canale la catena intera, preparata in `chains`, o solo le sue parole di controllo, o niente;
    /// poi i puntatori dei canali che cambiano catena, in `program` e in tutte e due le liste.
    /// Vero se si è finito dopo la riga finta: allora gli sprite arrivano un semiquadro dopo.
    pub fn commit(&mut self, writes: &[Write; CHANNELS], chains: &Chains, program: &mut Program) -> bool {
        let Some(sprites) = &mut self.sprites else {
            return false;
        };
        for (index, (write, chain)) in writes.iter().zip(chains).enumerate() {
            let Some(target) = write.target() else {
                continue;
            };
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte, le catene a 8")]
            let words = sprites.chain(index, target).cast::<u16>();
            match *write {
                Write::Control { control: (pos, ctl), .. } => {
                    // SAFETY: le parole di controllo del primo pezzo, dopo la riga finta.
                    unsafe {
                        words.add(8).write_volatile(pos);
                        words.add(12).write_volatile(ctl);
                    }
                }
                Write::Full { .. } => {
                    // Due parole per scrittura: la metà degli accessi alla Chip RAM, che sull'A1200
                    // di serie la CPU divide con il DMA dello schermo.
                    let source = chain.words();
                    let pairs = source.as_chunks::<2>().0;
                    #[allow(clippy::cast_ptr_alignment, reason = "le varianti cominciano su 8 byte")]
                    let longs = words.cast::<u32>();
                    for (at, &[high, low]) in pairs.iter().enumerate() {
                        // SAFETY: la variante sta nella nostra Chip RAM, lunga CHAIN_WORDS parole.
                        unsafe { longs.add(at).write_volatile(u32::from(high) << 16 | u32::from(low)) };
                    }
                    if let Some(&last) = source.get(2 * pairs.len()) {
                        // SAFETY: come sopra, l'ultima parola di una catena dispari.
                        unsafe { words.add(2 * pairs.len()).write_volatile(last) };
                    }
                }
                Write::Keep | Write::Empty => {}
            }
            if sprites.pointed[index] != target {
                sprites.pointed[index] = target;
                for (at, value) in program.point(index, words as u32) {
                    for list in 0..2 {
                        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
                        let list = sprites.list(list).cast::<u16>();
                        // SAFETY: il valore del MOVE `at`, tra le istruzioni in cima della lista.
                        unsafe { list.add(2 * usize::from(at) + 1).write_volatile(value) };
                    }
                }
            }
        }
        let beam = Self::beam();
        let dummy = u32::from(sprites.origin.v) + u32::try_from(DUMMY_LINE).unwrap_or(0);
        (dummy..300).contains(&beam)
    }

    /// Vero se il fascio ha passato la riga `line` dello schermo, o è già nel vertical blank.
    #[must_use]
    pub fn beam_below(&self, line: u16) -> bool {
        let Some(sprites) = &self.sprites else {
            return true;
        };
        let top = u32::from(sprites.origin.v);
        let beam = Self::beam();
        beam > top + u32::from(line) || beam < top
    }

    /// Scrive i blocchi dei banchi della coppia `plan`, messi da `program` come dice `placed`, per
    /// tutte e due le liste, nell'area che i salti non indicano: si può fare prima del vertical
    /// blank, mentre il copper legge l'altra. Dice dove salterà ogni posto di ogni lista, la metà
    /// bassa dell'indirizzo, per [`Display::jump_pair`].
    pub fn write_pair(
        &mut self,
        program: &mut Program,
        plan: &Plan,
        placed: &Placed,
    ) -> [[u16; copper::ENTRIES]; 2] {
        let mut lows = [[0; copper::ENTRIES]; 2];
        let Some(sprites) = &mut self.sprites else {
            return lows;
        };
        let top = sprites.origin.v;
        let changes = plan.changes();
        for (list, lows) in lows.iter_mut().enumerate() {
            let area = 1 - sprites.jumps.area[list];
            let words = sprites.jump_words(list);
            let block = words.wrapping_add(RETURN_WORDS * copper::ENTRIES + area * AREA_WORDS);
            let mut at = 0;
            for (entry, (&(from, to), low)) in placed.blocks.iter().zip(lows.iter_mut()).enumerate() {
                let mine = changes.get(usize::from(from)..usize::from(to)).unwrap_or(&[]);
                let target = if mine.is_empty() || at + 4 * mine.len() + RETURN_WORDS > AREA_WORDS {
                    words.wrapping_add(entry * RETURN_WORDS)
                } else {
                    let start = block.wrapping_add(at);
                    for change in mine {
                        let instruction = [
                            copper::wait_word(top, change.line, change.at),
                            0xFFFE,
                            copper::registers::BPLCON4,
                            change.value,
                        ];
                        for (offset, word) in instruction.into_iter().enumerate() {
                            // SAFETY: dentro l'area, lunga AREA_WORDS parole, che il copper non legge.
                            unsafe { block.add(at + offset).write_volatile(word) };
                        }
                        at += 4;
                    }
                    let back = program.resume(top, entry);
                    let address = sprites.list(list) as u32 + 2 * u32::try_from(back).unwrap_or(0);
                    // SAFETY: come sopra, il ritorno dopo i cambi.
                    unsafe { write_return(block.add(at), address) };
                    at += RETURN_WORDS;
                    start
                };
                #[allow(clippy::cast_possible_truncation, reason = "la metà bassa dell'indirizzo")]
                {
                    *low = target as u32 as u16;
                }
            }
        }
        lows
    }

    /// Fa saltare i posti di tutte e due le liste dove dice `lows`, ai blocchi scritti da
    /// [`Display::write_pair`]: una parola l'uno, solo dove cambia, subito dopo il vertical blank.
    /// Arrivano in questo semiquadro se il copper non è ancora ai loro posti.
    pub fn jump_pair(&mut self, program: &mut Program, lows: &[[u16; copper::ENTRIES]; 2]) {
        let Some(sprites) = &mut self.sprites else {
            return;
        };
        let top = sprites.origin.v;
        for (list, lows) in lows.iter().enumerate() {
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
            let target = sprites.list(list).cast::<u16>();
            for (entry, &low) in lows.iter().enumerate() {
                if let Some((word, value)) = program.jump(top, list, entry, low) {
                    // SAFETY: il valore del `MOVE` di `COP2LCL` del posto, nella nostra lista.
                    unsafe { target.add(word).write_volatile(value) };
                }
            }
            sprites.jumps.area[list] = 1 - sprites.jumps.area[list];
        }
    }

    /// Scrive le parole `words`, posizione e valore, in tutte e due le nostre liste del copper:
    /// come i puntatori dei canali in [`Display::commit`], arrivano in questo semiquadro se il
    /// copper non le ha ancora lette.
    pub fn poke(&mut self, words: &[(usize, u16)]) {
        let Some(sprites) = &self.sprites else {
            return;
        };
        for list in 0..2 {
            #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
            let list = sprites.list(list).cast::<u16>();
            for &(at, value) in words.iter().filter(|(at, _)| *at < LIST_WORDS) {
                // SAFETY: una parola della nostra lista, lunga LIST_WORDS parole.
                unsafe { list.add(at).write_volatile(value) };
            }
        }
    }

    /// La riga del fascio, come `VBeamPos` del sistema ma da `VPOSR` e `VHPOSR` direttamente:
    /// la chiamata, con la sua struttura di registri, sull'A1200 di serie costava decine di µs.
    /// Si rilegge `VPOSR` finché l'ottavo bit della riga non cambia tra le due letture.
    fn beam() -> u32 {
        loop {
            // SAFETY: VPOSR e VHPOSR si leggono su ogni Amiga, senza effetti.
            let (high, low, again) = unsafe {
                (
                    core::ptr::read_volatile(0x00DF_F004 as *const u16),
                    core::ptr::read_volatile(0x00DF_F006 as *const u16),
                    core::ptr::read_volatile(0x00DF_F004 as *const u16),
                )
            };
            if high & 1 == again & 1 {
                return u32::from(high & 1) << 8 | u32::from(low >> 8);
            }
        }
    }

    /// Il semiquadro sullo schermo: 0 se è quello lungo, che mostra le righe pari.
    #[must_use]
    pub fn parity() -> u8 {
        // SAFETY: VPOSR si legge su ogni Amiga, senza effetti.
        let vposr = unsafe { core::ptr::read_volatile(0x00DF_F004 as *const u16) };
        u8::from(vposr & 0x8000 == 0)
    }

    /// Aspetta il prossimo vertical blank.
    pub fn wait_field(&mut self) {
        self.gfx.wait_tof();
        self.old_shown = false;
    }

    /// Porta lo schermo davanti a tutti: solo da qui il sistema ne mette i bitplane nelle sue
    /// liste del copper, e solo da qui si cambia buffer con quelle.
    ///
    /// # Errors
    ///
    /// [`Problem::Copper`] se nelle liste del sistema mancano i posti per cambiare buffer.
    pub fn show(&mut self) -> Result<(), Problem> {
        // SAFETY: lo schermo è aperto.
        unsafe { self.intuition.screen_to_front(self.screen) };
        self.shown = true;
        self.keep();
        if self.sprites.is_none() || self.placed() { Ok(()) } else { Err(Problem::Copper) }
    }

    /// La BitMap del buffer `index`.
    #[must_use]
    pub fn bit_map(&self, index: usize) -> Ptr {
        // SAFETY: il buffer è allocato.
        unsafe { peek32(self.buffers[index], offsets::BUFFER_BIT_MAP) as Ptr }
    }

    /// Il buffer `index` come memoria a piani interleaved, per il blitter.
    #[must_use]
    pub fn surface(&self, index: usize) -> Surface {
        // SAFETY: la BitMap del buffer, interleaved come controllato in `open`.
        let base = unsafe { peek32(self.bit_map(index), offsets::BIT_MAP_PLANES) };
        #[allow(clippy::cast_possible_truncation, reason = "80 byte")]
        Surface { base, row_bytes: (WIDTH / 8) as u16 }
    }

    /// La coda dei blit.
    pub fn queue(&mut self) -> &mut Queue {
        // SAFETY: `open` non restituisce un Display senza coda.
        unsafe { self.queue.as_mut().unwrap_unchecked() }
    }

    /// Il buffer su cui si disegna ora.
    #[must_use]
    pub const fn back(&self) -> usize {
        self.back
    }

    /// Carica una palette nel ViewPort dello schermo.
    pub fn load(&mut self, palette: &Palette) {
        // SAFETY: lo schermo è aperto e la palette finisce con uno zero.
        unsafe { self.gfx.load_rgb32(self.screen.add(offsets::SCREEN_VIEW_PORT), palette.as_ptr()) };
        self.keep();
    }

    /// Aspetta che il buffer di dietro non sia più sullo schermo.
    pub fn wait_safe(&mut self) {
        if self.old_shown {
            self.gfx.wait_tof();
            self.old_shown = false;
        }
    }

    /// Mostra il buffer di dietro, con la nostra lista del copper più nuova, e passa all'altro.
    /// Prima finiscono i blit. Il buffer arriva con il prossimo semiquadro, o con questo se il
    /// copper non ha ancora letto i puntatori, e ha le righe giuste in tutti e due i semiquadri
    /// anche se un giro ne salta uno: ogni lista ha i suoi.
    pub fn swap(&mut self) {
        if let Some(queue) = self.queue.as_mut() {
            queue.wait();
        }
        let Some(sprites) = &self.sprites else {
            return;
        };
        let list = sprites.list(sprites.current) as u32;
        // Senza posti, prima di [`Display::show`], lo schermo non si vede: si passa all'altro
        // buffer lo stesso.
        self.old_shown = self.point(self.back, list).unwrap_or(false);
        self.shown_list = list;
        self.back ^= 1;
    }

    /// Se il sistema ha rifatto le sue liste, o ne ha riscritto i valori, rimette il buffer sullo
    /// schermo e il salto alla nostra lista.
    fn keep(&mut self) {
        let front = 1 - self.back;
        if !self.holds(front, self.shown_list) {
            let _ = self.point(front, self.shown_list);
        }
    }

    /// Dove cominciano le istruzioni del ViewPort dello schermo nelle liste del copper del sistema,
    /// del semiquadro lungo e del corto: `CopLStart` e `CopSStart` della sua `DspIns`. Le
    /// liste della View (`LOFCprList`) la ROM AROS non le riempie; queste sì, come la Kickstart.
    /// Solo con lo schermo davanti: prima il sistema non le ha scritte.
    fn system_lists(&self) -> [*mut u16; 2] {
        if !self.shown {
            return [core::ptr::null_mut(); 2];
        }
        // SAFETY: lo schermo è aperto e davanti; la sua DspIns è del sistema, e si legge soltanto.
        unsafe {
            let instructions =
                peek32(self.screen, offsets::SCREEN_VIEW_PORT + offsets::VIEW_PORT_DSP_INS) as Ptr;
            if instructions.is_null() {
                return [core::ptr::null_mut(); 2];
            }
            // Le liste del copper stanno su parole.
            [offsets::COP_LIST_L_START, offsets::COP_LIST_S_START]
                .map(|at| peek32(instructions, at) as *mut u16)
        }
    }

    /// Cerca i posti nelle liste del sistema, che mostrano l'uno o l'altro buffer.
    fn find_hooks(&mut self) -> bool {
        let Some(sprites) = &self.sprites else {
            return false;
        };
        let lists = [sprites.list(0) as u32, sprites.list(1) as u32];
        for (slot, start) in self.system_lists().into_iter().enumerate() {
            self.system[slot] = None;
            if start.is_null() {
                return false;
            }
            let words = list_words(start);
            self.system[slot] = self
                .planes
                .iter()
                .find_map(|planes| Hooks::find(words, planes, &lists, SYSTEM_REACH))
                .map(|hooks| SystemList { start, hooks });
        }
        self.system.iter().all(Option::is_some)
    }

    /// Vero se le liste del sistema sono ancora quelle dei posti, con gli stessi registri.
    fn placed(&self) -> bool {
        self.system.iter().zip(self.system_lists()).all(|(system, start)| {
            system.is_some_and(|system| {
                system.start == start
                    && system
                        .hooks
                        .registers()
                        .iter()
                        .all(|&(at, register)| system.read(at) & 0x1FE == register)
            })
        })
    }

    /// Vero se le liste del sistema sono quelle dei posti, e mostrano il buffer `buffer` e saltano
    /// a `list`.
    fn holds(&self, buffer: usize, list: u32) -> bool {
        self.placed()
            && self.system.iter().flatten().all(|system| {
                system
                    .hooks
                    .writes(&self.planes[buffer], list)
                    .iter()
                    .all(|&(at, value)| system.read(at) == value)
            })
    }

    /// Scrive nelle liste del sistema i puntatori del buffer `buffer` e il salto a `list`, fuori
    /// dalle righe in cui il copper li legge. Vero se il copper li aveva già letti in questo
    /// semiquadro: allora il buffer di prima resta sullo schermo fino al prossimo; nulla se le
    /// liste del sistema non hanno più i posti.
    fn point(&mut self, buffer: usize, list: u32) -> Option<bool> {
        if !self.placed() && !self.find_hooks() {
            return None;
        }
        let (top, bottom) = self.system.iter().flatten().fold((u32::MAX, 0), |(top, bottom), system| {
            (top.min(u32::from(system.hooks.lines.0)), bottom.max(u32::from(system.hooks.lines.1)))
        });
        // Una riga prima e due dopo, per i MOVE che il copper esegue in ritardo.
        let window = top.saturating_sub(1)..bottom + 3;
        exec::forbid();
        let mut beam = Self::beam();
        while window.contains(&beam) {
            beam = Self::beam();
        }
        for system in self.system.iter().flatten() {
            for (at, value) in system.hooks.writes(&self.planes[buffer], list) {
                // SAFETY: i posti trovati nella lista del sistema, ancora lì.
                unsafe { system.start.add(at).write_volatile(value) };
            }
        }
        exec::permit();
        Some(beam >= window.start)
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
        // I blit in coda finiscono prima di tutto il resto.
        self.queue = None;
        // Prima di liberare i buffer, lo schermo torna sul primo, quello del sistema, e il copper
        // non legge più il secondo dal prossimo semiquadro.
        if self.back == 0 && self.point(0, self.shown_list).is_some() {
            self.gfx.wait_tof();
            self.gfx.wait_tof();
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

impl SystemList {
    /// La parola `at` della lista.
    fn read(&self, at: usize) -> u16 {
        // SAFETY: la lista del sistema, con i posti trovati lì: `at` sta prima della fine.
        unsafe { self.start.add(at).read_volatile() }
    }
}

impl Sprites {
    /// La catena `target` del canale `index`, in Chip RAM.
    fn chain(&self, index: usize, target: Target) -> Ptr {
        self.memory.wrapping_add(match target {
            Target::Empty => EMPTY_AT,
            Target::Variant(variant) => {
                SPRITES_HEAD + (index * 2 + usize::from(variant & 1)) * CHAIN_WORDS * 2
            }
        })
    }

    /// La nostra lista del copper `index`, in Chip RAM, dopo le catene.
    fn list(&self, index: usize) -> Ptr {
        self.memory.wrapping_add(EMPTY_AT + EMPTY_WORDS * 2 + index * LIST_WORDS * 2)
    }

    /// Le parole dei salti della lista `list`: i ritorni, poi le due aree.
    fn jump_words(&self, list: usize) -> *mut u16 {
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
        self.jumps.memory.wrapping_add(list * JUMP_LIST_WORDS * 2).cast::<u16>()
    }

    /// Scrive i ritorni dei posti di tutte e due le liste, all'istruzione dopo il loro salto, e fa
    /// saltare lì tutti i posti: il programma senza cambi.
    fn install_jumps(&mut self, program: &mut Program) {
        let top = self.origin.v;
        #[allow(clippy::cast_possible_truncation, reason = "la metà alta dell'indirizzo")]
        let page = (self.jumps.memory as u32 >> 16) as u16;
        for list in 0..2 {
            let words = self.jump_words(list);
            let mut lows = [0; copper::ENTRIES];
            for (entry, low) in lows.iter_mut().enumerate() {
                let back = program.resume(top, entry);
                let address = self.list(list) as u32 + 2 * u32::try_from(back).unwrap_or(0);
                let at = words.wrapping_add(entry * RETURN_WORDS);
                // SAFETY: i ritorni stanno all'inizio dei salti della lista; il copper non li legge
                // ancora.
                unsafe { write_return(at, address) };
                #[allow(clippy::cast_possible_truncation, reason = "la metà bassa dell'indirizzo")]
                {
                    *low = at as u32 as u16;
                }
            }
            program.set_jumps(list, page, lows);
            self.jumps.area[list] = 0;
        }
    }

    /// Scrive `program` nella lista `index`.
    fn write_list(&self, index: usize, program: &Program) {
        #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
        let target = self.list(index).cast::<u16>();
        copper::raw(program, self.origin.v, index, |at, word| {
            // SAFETY: la nostra lista, lunga LIST_WORDS parole.
            unsafe { target.add(at).write_volatile(word) };
        });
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
        if !self.jumps.memory.is_null() {
            // SAFETY: allocata da `take_sprites` con questa misura; il copper non la legge più.
            unsafe { exec::free_mem(self.jumps.memory, JUMPS_BYTES) };
            self.jumps.memory = core::ptr::null_mut();
        }
    }
}

/// Il ritorno di un blocco in `at`, sei parole: salta all'indirizzo `address` della lista.
///
/// # Safety
///
/// `at` è dentro la Chip RAM dei salti, con sei parole libere.
unsafe fn write_return(at: *mut u16, address: u32) {
    #[allow(clippy::cast_possible_truncation, reason = "le due metà dell'indirizzo")]
    let words = [
        copper::registers::COP2LCH,
        (address >> 16) as u16,
        copper::registers::COP2LCL,
        address as u16,
        copper::registers::COPJMP2,
        0,
    ];
    for (offset, word) in words.into_iter().enumerate() {
        // SAFETY: dal chiamante.
        unsafe { at.add(offset).write_volatile(word) };
    }
}

/// `bytes` byte di Chip RAM che stanno in una pagina di 64 KB, o nulla: si riprova qualche volta, e
/// i blocchi che passano da una pagina all'altra si liberano alla fine.
fn alloc_in_page(bytes: u32) -> Ptr {
    let mut rejected: [Ptr; 4] = [core::ptr::null_mut(); 4];
    let mut found = core::ptr::null_mut();
    for slot in &mut rejected {
        let memory = exec::alloc_mem(bytes, exec::MEMF_CHIP | exec::MEMF_CLEAR);
        if memory.is_null() {
            break;
        }
        let start = memory as u32;
        if start >> 16 == (start + bytes - 1) >> 16 {
            found = memory;
            break;
        }
        *slot = memory;
    }
    for memory in rejected.into_iter().filter(|memory| !memory.is_null()) {
        // SAFETY: appena allocata qui sopra con questa misura, non la usa nessuno.
        unsafe { exec::free_mem(memory, bytes) };
    }
    found
}

/// Le parole di una lista del copper del sistema, fino alla fine compresa.
fn list_words<'a>(start: *mut u16) -> &'a [u16] {
    let words = start;
    let mut count = 0;
    while count < SYSTEM_MAX_INSTRUCTIONS {
        // SAFETY: una lista del copper del sistema, che finisce con $FFFF $FFFE.
        let (first, second) = unsafe { (words.add(2 * count).read(), words.add(2 * count + 1).read()) };
        count += 1;
        if first == 0xFFFF && second == 0xFFFE {
            break;
        }
    }
    // SAFETY: le parole lette qui sopra; il sistema non le libera mentre lo schermo è aperto.
    unsafe { core::slice::from_raw_parts(words, 2 * count) }
}

/// Il chipset AGA acceso, e il modo PAL hires interlacciato che arriva a 6 bitplane. Con la ROM AROS avviata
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
    let handle = gfx.find_display_info(MODE);
    if handle.is_null() {
        return false;
    }
    // DimensionInfo: dopo l'intestazione di 16 byte, MaxDepth.
    let mut dimensions = [0_u32; 32];
    let buffer = dimensions.as_mut_ptr().cast::<u8>();
    // SAFETY: il buffer è di 128 byte, più di una DimensionInfo.
    let written = unsafe { gfx.get_dimensions(handle, buffer, 128, MODE) };
    // SAFETY: MaxDepth sta nei byte scritti.
    written > 18 && u32::from(unsafe { peek16(buffer, 16) }) >= DEPTH
}
