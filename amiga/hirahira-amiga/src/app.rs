//! Il gioco sull'Amiga: apre librerie e schermo, prepara dipinto e fiori, e a ogni fotogramma
//! legge i comandi, fa avanzare il core e disegna nel buffer di dietro.

use core::hash::Hash;
use core::ops::Range;

use hirahira_amiga_core::{
    BUTTONS_SEED, Fingerprint, REFERENCE_FINGERPRINT, SEED, TICKS, reference_buttons, seal,
};
use hirahira_core::{Buttons, Cell, Event, Game, Phase, Position, Rules, VISIBLE_ROWS};
use hirahira_garden::{Date, Season};

use crate::arguments::Arguments;
use crate::assets;
use crate::bloom::{self, Colours, Rgb};
use crate::controls::{Controls, Frames, Joystick, Pace};
use crate::display::{
    self, CHANNELS, Chains, Display, LANDING, NUMBERS, PAIR_EVEN, PAIR_ODD, PETALS, Palette,
};

// La coppia sta sulle prime due catene.
const _: () = assert!(PAIR_EVEN == 0 && PAIR_ODD == 1);
use crate::field::{self, Art, COLUMNS, Field, Image, SIDE, Source, Span, Stack, Tile};
use crate::formats::{Ilbm, Metrics, Sheet};
use crate::look::{
    self, CELL, DIGIT_HEIGHT, EMA_CHANGING, FIELD, Frame, Ghost, LABEL, Look, Placed, SCORE, Sprite,
};
use crate::petals::{self, Kind, Petals};
use crate::sprites::{
    BANK, Bank, Chain, Distances, Indexed, Origin, SPARE, Shape, Strip, single_colours, visible,
};
use crate::sys::dos::Dos;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::Intuition;
use crate::sys::lowlevel::LowLevel;
use crate::sys::timer::{self, Timer};
use crate::sys::{Ptr, debug, exec, offsets, peek16, peek32};

/// I codici di uscita di AmigaDOS.
const RETURN_OK: i32 = 0;
const RETURN_ERROR: i32 = 10;
const RETURN_FAIL: i32 = 20;

/// La pila che serve, in byte: si chiede con `Stack` prima di lanciare il gioco.
const STACK: u32 = 16 * 1024;

/// I fotogrammi per stagione del cambio: si spegne il dipinto, si cambia, si riaccende.
const FADE_FRAMES: u32 = 16;

/// Il primo colore del dipinto: prima ci sono i 64 fissi.
const PAINTING_FIRST: usize = 64;
/// I colori della stagione, seta e cordino, tra i fissi: vengono dal dipinto e al cambio di
/// stagione si fondono da quelli di prima a quelli nuovi (`hirahira_assets`, `palette.rs`).
const SEASON_COLOURS: Range<usize> = 20..24;

/// Il punto d'ingresso, chiamato da `_start` con gli argomenti della riga di comando.
///
/// # Safety
///
/// `arguments` punta a `length` byte, come li passa AmigaDOS.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hirahira_main(arguments: *const u8, length: u32) -> i32 {
    let task = exec::this_task();
    // Dal Workbench arriva un messaggio da prendere subito e da restituire all'uscita.
    // SAFETY: il nostro processo.
    let startup = unsafe {
        if peek32(task, offsets::PROCESS_CLI) == 0 {
            let port = task.add(offsets::PROCESS_MSG_PORT);
            exec::wait_port(port);
            exec::get_msg(port)
        } else {
            core::ptr::null_mut()
        }
    };
    // `HiraHira DEMO` gioca da solo la partita di riferimento.
    let arguments = if startup.is_null() {
        // SAFETY: AmigaDOS dà gli argomenti e la loro lunghezza.
        Arguments::parse(unsafe { core::slice::from_raw_parts(arguments, length as usize) })
    } else {
        Arguments::default()
    };
    let result = run(task, arguments);
    if !startup.is_null() {
        exec::forbid();
        // SAFETY: il messaggio del Workbench, restituito all'uscita come vuole il sistema.
        unsafe { exec::reply_msg(startup) };
    }
    result
}

/// Le librerie aperte, chiuse in ordine inverso.
struct Libraries {
    dos: Ptr,
    graphics: Ptr,
    intuition: Ptr,
    lowlevel: Ptr,
}

impl Libraries {
    fn open() -> Self {
        Self {
            dos: exec::open_library(b"dos.library\0", 39),
            // La versione 39 è AmigaOS 3.0, la prima con AGA, AllocBitMap e SA_Colors32.
            graphics: exec::open_library(b"graphics.library\0", 39),
            intuition: exec::open_library(b"intuition.library\0", 39),
            lowlevel: exec::open_library(b"lowlevel.library\0", 40),
        }
    }
}

impl Drop for Libraries {
    fn drop(&mut self) {
        for library in [self.lowlevel, self.intuition, self.graphics, self.dos] {
            if !library.is_null() {
                // SAFETY: aperta da noi, e non più usata.
                unsafe { exec::close_library(library) };
            }
        }
    }
}

/// timer.device aperto sull'EClock.
struct TimerDevice {
    request: [u32; offsets::TIME_REQUEST_SIZE / 4],
    open: bool,
}

impl TimerDevice {
    fn open(&mut self) -> Option<Timer> {
        let request = self.request.as_mut_ptr().cast::<u8>();
        // SAFETY: una timerequest azzerata, nostra.
        self.open = unsafe { exec::open_device(b"timer.device\0", timer::UNIT_ECLOCK, request, 0) };
        // SAFETY: aperto: io_Device è la base del device.
        self.open.then(|| Timer(unsafe { peek32(request, offsets::IO_DEVICE) } as Ptr))
    }
}

impl Drop for TimerDevice {
    fn drop(&mut self) {
        if self.open {
            // SAFETY: aperto da questa richiesta.
            unsafe { exec::close_device(self.request.as_mut_ptr().cast()) };
        }
    }
}

/// Il bocciolo con la brina: il bocciolo bianco, con i toni della famiglia bianca, dal più scuro,
/// nei grigi 24–27.
fn frost(bud: &Tile) -> Tile {
    const GREYS: [u8; 5] = [24, 25, 26, 26, 27];
    const WHITE: u8 = 28 + 3 * 5;
    bud.recoloured(|colour| {
        if (WHITE..WHITE + 5).contains(&colour) { GREYS[usize::from(colour - WHITE)] } else { colour }
    })
}

/// Il dipinto della stagione, con il kakejiku e l'ema già dipinti: lo sfondo da cui si
/// ridisegna.
struct Backdrop {
    bit_map: Ptr,
}

impl Backdrop {
    /// Decomprime il dipinto nella BitMap.
    fn paint(&mut self, gfx: Graphics, painting: &Ilbm) {
        // SAFETY: la BitMap è allocata, 320 × 256 a 8 piani; le righe del dipinto sono di 40 byte.
        unsafe {
            let bytes_per_row = crate::sys::peek16(self.bit_map, offsets::BIT_MAP_BYTES_PER_ROW) as usize;
            let planes: [Ptr; 8] = core::array::from_fn(|plane| {
                peek32(self.bit_map, offsets::BIT_MAP_PLANES + 4 * plane) as Ptr
            });
            painting.decode(|plane, y, bytes| {
                if let Some(&base) = planes.get(plane) {
                    exec::copy_mem(
                        bytes.as_ptr(),
                        base.add(y * bytes_per_row),
                        u32::try_from(bytes.len()).unwrap_or(0),
                    );
                }
            });
        }
        gfx.wait_blit();
    }
}

/// I piani di una BitMap di 320 × 256, per scriverci con la CPU.
struct Planes {
    planes: [*mut u8; field::PLANES],
    bytes_per_row: usize,
}

impl Planes {
    /// # Safety
    ///
    /// `bit_map` è una BitMap a 8 piani.
    unsafe fn of(bit_map: Ptr) -> Self {
        // SAFETY: la BitMap è valida, come promette il chiamante.
        unsafe {
            Self {
                planes: core::array::from_fn(|plane| {
                    peek32(bit_map, offsets::BIT_MAP_PLANES + 4 * plane) as *mut u8
                }),
                bytes_per_row: usize::from(peek16(bit_map, offsets::BIT_MAP_BYTES_PER_ROW)),
            }
        }
    }

    /// La prima parola della riga `line` di un rettangolo con l'angolo in `corner`, nel piano
    /// `plane`.
    fn row(&self, plane: usize, corner: (i16, i16), line: usize) -> *mut u16 {
        let x = usize::try_from(corner.0).unwrap_or(0) / 8;
        let y = usize::try_from(corner.1).unwrap_or(0) + line;
        self.planes[plane].wrapping_add(y * self.bytes_per_row + x).cast()
    }

    /// Legge un rettangolo con l'angolo in `corner`, su una parola.
    fn read<const W: usize, const H: usize>(&self, corner: (i16, i16), image: &mut Image<W, H>) {
        for (y, planes) in image.rows.iter_mut().enumerate() {
            for (plane, words) in planes.iter_mut().enumerate() {
                let at = self.row(plane, corner, y);
                for (offset, word) in words.iter_mut().enumerate() {
                    // SAFETY: il rettangolo sta dentro la BitMap e comincia su una parola
                    // (prove di look e del layout).
                    *word = unsafe { at.add(offset).read() };
                }
            }
        }
    }

    /// Scrive la cella `index` del campo dal campo composto: per ogni riga e ogni piano la parola
    /// lunga che la contiene, che comincia su una parola. Sul 68k una parola lunga può stare su
    /// una parola.
    fn write_cell(&self, index: usize, image: &Field) {
        let (row, word) = (index / COLUMNS, Span::of(index % COLUMNS).word);
        let corner = (FIELD.x, FIELD.y);
        let mut rows: [*mut u32; field::PLANES] =
            core::array::from_fn(|plane| self.row(plane, corner, row * SIDE).wrapping_add(word).cast());
        for planes in &image.rows[row * SIDE..(row + 1) * SIDE] {
            for (words, at) in planes.iter().zip(&mut rows) {
                // SAFETY: come in `read`; il buffer non è mostrato.
                unsafe { at.write(field::long(words, word)) };
                *at = at.wrapping_byte_add(self.bytes_per_row);
            }
        }
    }

    /// Scrive le righe `lines` di un rettangolo con l'angolo in `corner`, su 32 bit, intere.
    fn write<const W: usize, const H: usize>(
        &self,
        corner: (i16, i16),
        lines: Range<usize>,
        image: &Image<W, H>,
    ) {
        let mut rows: [*mut u32; field::PLANES] =
            core::array::from_fn(|plane| self.row(plane, corner, lines.start).cast());
        for planes in &image.rows[lines] {
            for (words, at) in planes.iter().zip(&mut rows) {
                for long in 0..W / 2 {
                    // SAFETY: come in `read`; il buffer non è mostrato.
                    unsafe { at.add(long).write(field::long(words, 2 * long)) };
                }
                *at = at.wrapping_byte_add(self.bytes_per_row);
            }
        }
    }
}

/// I posti dei fiori e i fotogrammi di una tavola.
const PLACES: usize = 6;
const FRAMES: usize = 7;

/// Gli sprite della stagione mostrata, pronti da comporre: i fiori, la brina, le cifre, i fiori
/// aperti e la brina nei colori dello sboccio, e i quadrati di atterraggio per quando mancano gli
/// sprite dell'hardware.
struct Tiles {
    blossoms: [Tile; PLACES * FRAMES],
    frost: Tile,
    digits: [Tile; 10],
    blown: [Tile; KINDS],
    outlines: [Tile; PLACES],
}

/// I tipi di fiore che il vento porta via: i sei posti e la brina, l'ultima.
const KINDS: usize = PLACES + 1;

/// Il fiore del posto `place` nel fotogramma `frame` di una tavola.
fn cut(sheet: &Sheet, place: usize, frame: usize) -> Tile {
    let row_stride = usize::from(sheet.bytes_per_row);
    let x = place * SIDE;
    Tile::cut(&Source {
        data: sheet.data,
        plane_stride: sheet.plane_size(),
        row_stride,
        start: frame * SIDE * row_stride + x / 8,
        bit: u32::try_from(x % 8).unwrap_or(0),
        mask: sheet.plane_offset(usize::from(sheet.depth)),
        size: (field::SIDE_BITS, SIDE),
    })
}

impl Tiles {
    /// Ritaglia i fiori della tavola, il bocciolo con la brina, sempre da quello della primavera,
    /// e le cifre del punteggio.
    fn cut(&mut self, sheet: &Sheet, spring: &Sheet) {
        for (index, tile) in self.blossoms.iter_mut().enumerate() {
            *tile = cut(sheet, index % PLACES, index / PLACES);
        }
        self.frost = frost(&cut(spring, 3, frame_row(Frame::Bud) as usize));
        let (Some(sheet), Some(metrics)) =
            (Sheet::parse(assets::digits()), Metrics::parse(assets::metrics()))
        else {
            return;
        };
        let row_stride = usize::from(sheet.bytes_per_row);
        for (digit, tile) in (b'0'..).zip(&mut self.digits) {
            let Some(((x, y), _)) = metrics.glyph(digit) else {
                continue;
            };
            let (x, y) = (usize::from(x), usize::from(y));
            *tile = Tile::cut(&Source {
                data: sheet.data,
                plane_stride: sheet.plane_size(),
                row_stride,
                start: y * row_stride + x / 8,
                bit: u32::try_from(x % 8).unwrap_or(0),
                mask: sheet.plane_offset(usize::from(sheet.depth)),
                size: (u32::from(metrics.cell.0), usize::from(metrics.cell.1)),
            });
        }
    }
}

impl Art for Tiles {
    fn tile(&self, sprite: Sprite) -> Option<&Tile> {
        match sprite {
            Sprite::Blossom { place, frame } => {
                self.blossoms.get(frame_row(frame) as usize * PLACES + usize::from(place))
            }
            Sprite::Frost => Some(&self.frost),
            Sprite::Blown { place } => {
                self.blown.get(place.map_or(PLACES, |place| usize::from(place) % PLACES))
            }
            Sprite::Outline { place } => self.outlines.get(usize::from(place) % PLACES),
        }
    }
}

/// Che cosa c'è nell'ema: le anteprime e il punteggio.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Ema {
    previews: [Option<Placed>; 4],
    score: u32,
}

impl Ema {
    fn of(sprites: &[Placed], score: u32) -> Self {
        let mut previews = [None; 4];
        let outside = sprites.iter().filter(|placed| placed.x >= FIELD.x + FIELD.width);
        for (slot, placed) in previews.iter_mut().zip(outside) {
            *slot = Some(*placed);
        }
        Self { previews, score }
    }
}

/// La coppia com'è disegnata nell'immagine degli sprite: dove sono i due fiori dall'angolo
/// dell'immagine, e il fotogramma.
#[derive(Clone, Copy, PartialEq, Eq)]
struct PairShape {
    pivot: (i16, i16),
    satellite: (i16, i16),
    frame: Frame,
}

/// Un banco in preparazione: i posti della coppia, i colori scelti e quanti fiori sono già nei
/// posti del banco.
#[derive(Clone, Copy)]
struct Preparing {
    places: (u8, u8),
    bank: Bank,
    done: usize,
}

/// I fiori convertiti per il banco a ogni fotogramma: tutti insieme costavano 80 ms sul 68020.
const SHAPES_PER_FRAME: usize = 2;

/// Un pezzo delle sagome: l'angolo sullo schermo e le righe della loro immagine, da e fino a.
type Piece = ((i16, i16), usize, usize);

/// Le righe dell'immagine della coppia: due celle in verticale.
const PAIR_LINES: usize = 2 * SIDE;
/// Le righe dell'immagine dei quadrati: due pezzi da due celle al più.
const GHOST_LINES: usize = 4 * SIDE;

/// Il campo in memoria nostra: il dipinto sotto il campo, il campo composto adesso e che cosa c'è
/// in ogni sua cella, e che cosa c'è in ogni cella di ciascun buffer, per comporre e scrivere solo
/// le celle cambiate. Poi gli sprite dell'hardware: i fiori della stagione colore per colore, il
/// banco della coppia, le immagini e le catene dei canali.
struct Canvas {
    background: Field,
    image: Field,
    ema_background: Panel,
    ema_image: Panel,
    ema_composed: Option<Ema>,
    composed: [Option<Stack>; field::CELLS],
    tiles: Tiles,
    drawn: [[Option<Stack>; field::CELLS]; 2],
    ema: [Option<Ema>; 2],
    indexed: [Indexed; PLACES * FRAMES],
    usage: [[u32; 64]; PLACES],
    /// I colori fissi della stagione, da byte RGB.
    rgb: [[u8; 3]; 64],
    /// I posti della coppia del banco caricato.
    bank_for: Option<(u8, u8)>,
    /// Il banco della coppia che viene dopo, preparato un poco a ogni fotogramma.
    preparing: Option<Preparing>,
    /// I fiori di due coppie nei posti del loro banco: quella in gioco in `shapes[shown_bank]`,
    /// la prossima nell'altra. In ciascuna il fisso nei primi sette, poi l'altro.
    shapes: [[Shape; 2 * FRAMES]; 2],
    shown_bank: usize,
    pair_strip: Strip<PAIR_LINES>,
    pair_shape: Option<PairShape>,
    ghost_strip: Strip<GHOST_LINES>,
    ghosts_drawn: Option<[Option<Ghost>; 2]>,
    /// I quadrati di atterraggio negli sprite: nel primo colore e nel secondo dello sprite 5.
    outline_shapes: [Shape; 2],
    /// Il quadrato del fiore che non è quello fisso: 0 se il suo tono chiaro è lo stesso.
    second_outline: usize,
    /// Quanti pixel usa ogni colore fisso nei fiori aperti e nella brina, per lo sboccio.
    open_usage: [[u32; 64]; KINDS],
    /// Le distanze tra i colori fissi, per sceglierli in fretta.
    distances: Distances,
    /// La luce del lampo e il tono medio del velo sotto il campo.
    light: Rgb,
    veil: Rgb,
    petal_shapes: [Shape; petals::FRAMES],
    petal_strips: [Strip<{ petals::STRIP_LINES }>; 2],
    petals_shown: [bool; 2],
    chains: Chains,
}

/// Le parti dell'ema che cambiano, a piani.
type Panel = Image<EMA_WORDS, EMA_ROWS>;
#[allow(clippy::cast_sign_loss, reason = "misure positive (prove del layout)")]
const EMA_WORDS: usize = EMA_CHANGING.width as usize / 16;
#[allow(clippy::cast_sign_loss, reason = "misure positive (prove del layout)")]
const EMA_ROWS: usize = EMA_CHANGING.height as usize;

/// Un Canvas in memoria allocata: circa 110 KB, troppi per la pila.
struct CanvasMemory(*mut Canvas);

impl CanvasMemory {
    #[allow(clippy::cast_possible_truncation, reason = "circa 110 KB")]
    const SIZE: u32 = core::mem::size_of::<Canvas>() as u32;

    #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
    fn new() -> Option<Self> {
        let memory = exec::alloc_mem(Self::SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<Canvas>();
        if memory.is_null() {
            return None;
        }
        // SAFETY: memoria nostra, azzerata: il fondo a zero va bene, il resto si scrive qui.
        unsafe {
            core::ptr::addr_of_mut!((*memory).composed).write([None; field::CELLS]);
            core::ptr::addr_of_mut!((*memory).drawn).write([[None; field::CELLS]; 2]);
            core::ptr::addr_of_mut!((*memory).ema).write([None; 2]);
            core::ptr::addr_of_mut!((*memory).ema_composed).write(None);
            core::ptr::addr_of_mut!((*memory).bank_for).write(None);
            core::ptr::addr_of_mut!((*memory).preparing).write(None);
            core::ptr::addr_of_mut!((*memory).pair_shape).write(None);
            core::ptr::addr_of_mut!((*memory).ghosts_drawn).write(None);
            core::ptr::addr_of_mut!((*memory).outline_shapes).write([Shape::outline(1), Shape::outline(2)]);
            core::ptr::addr_of_mut!((*memory).petal_shapes).write(petals::shapes());
            for index in 0..CHANNELS {
                Chain::init(core::ptr::addr_of_mut!((*memory).chains[index]));
            }
        }
        Some(Self(memory))
    }

    fn get(&mut self) -> &mut Canvas {
        // SAFETY: allocata e scritta da `new`, nostra fino a `drop`.
        unsafe { &mut *self.0 }
    }
}

impl Drop for CanvasMemory {
    fn drop(&mut self) {
        // SAFETY: allocata da `new` con questa misura.
        unsafe { exec::free_mem(self.0.cast(), Self::SIZE) };
    }
}

/// Il cambio di stagione in corso: il dipinto si spegne, cambia, si riaccende.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fade {
    /// Niente da fare.
    Still,
    /// Si spegne: i fotogrammi passati.
    Out(u32),
    /// Spento e cambiato: i buffer da ridisegnare interi prima di riaccendere.
    Dark(u32),
    /// Si riaccende.
    In(u32),
}

/// I numeri dei fotogrammi, per la misura della velocità.
#[derive(Default)]
struct Stats {
    frames: u32,
    late: u32,
    work_total: u32,
    work_max: u32,
    busy_max: u32,
    /// Il lavoro massimo fuori dal cambio di dipinto, che si fa a schermo spento.
    still_max: u32,
    /// I fotogrammi con più di 20 ms di lavoro, e quelli in ritardo durante sbocci e onda.
    over_budget: u32,
    busy_late: u32,
    /// Il tempo passato dal primo fotogramma misurato, in microsecondi, per i fotogrammi al
    /// secondo.
    elapsed: u32,
    previous: u32,
    /// Le volte che gli sprite hanno aspettato un vertical blank per non strappare.
    sprite_waits: u32,
}

/// Tutto il gioco, in memoria nostra: la pila del CLI resta piccola.
struct World {
    gfx: Graphics,
    game: Game,
    look: Look,
    pace: Pace,
    frames: Frames,
    controls: Controls,
    start: Season,
    shown: usize,
    target: usize,
    previous: usize,
    fade: Fade,
    redraw: [bool; 2],
    palette: Palette,
    /// Quante volte caricare ancora i colori del banco degli sprite: due, perché con la ROM AROS
    /// `LoadRGB32` cambia solo la lista del copper del buffer sullo schermo.
    palette_loads: u8,
    backdrop: Backdrop,
    canvas: CanvasMemory,
    stats: Stats,
    demo: Option<Demo>,
    /// Cresce a ogni raffica e a ogni onda che comincia nel core.
    gusts: u32,
    /// Lo sboccio che ha i colori riservati, se c'è.
    bloom: Option<BloomRun>,
    /// I colori riservati com'erano all'ultimo fotogramma.
    bloom_shown: [Rgb; bloom::COUNT],
    /// Quanto è acceso il dipinto, in sedicesimi: lo sboccio si spegne con lui.
    painting_level: u32,
    /// Quante volte caricare ancora i colori del gioco, 224–239, come `palette_loads`.
    spare_loads: u8,
    petals: Petals,
    /// Per canale dei petali, i caricamenti dei colori del gioco prima di mostrarli quando il
    /// canale ha cambiato colori.
    petal_warmup: [u8; 2],
    on_sprites: bool,
}

/// Uno sboccio: a quale raffica o onda del core appartiene, da quanti tick è cominciata e quanti
/// ne dura, da quale tick ha i suoi colori, l'anello della catena, i colori da cui parte, il tipo
/// di ogni cella che il vento porta via (0 se nessuno, se no il tipo più uno) e quante celle ha
/// ogni tipo.
#[derive(Clone, Copy)]
struct BloomRun {
    gust: u32,
    ticks: u16,
    total: u16,
    ready_at: u16,
    chain: u8,
    colours: Option<Colours>,
    start: [Rgb; bloom::COUNT],
    kinds: [u8; field::CELLS],
    counts: [u8; KINDS],
    scanned: bool,
    /// Il prossimo tipo da rifare nei colori riservati; [`KINDS`] quando sono pronti tutti.
    next_kind: usize,
    petals_done: bool,
    /// I caricamenti dei colori riservati prima che le celle li usino: due, uno per buffer, come
    /// `palette_loads`. Se no il primo fotogramma dello sboccio mostra i colori di prima.
    warmup: u8,
}

/// I tipi di fiore rifatti nei colori dello sboccio in un fotogramma: circa 1,7 ms l'uno sul
/// 68030.
const BLOOM_KINDS_PER_FRAME: usize = 3;

impl BloomRun {
    /// Lo sboccio della raffica `gust`, che dura `total` tick, all'anello `chain`: ancora da
    /// preparare.
    const fn new(gust: u32, total: u16, chain: u8) -> Self {
        Self {
            gust,
            ticks: 0,
            total,
            ready_at: 0,
            chain,
            colours: None,
            start: [[0; 3]; bloom::COUNT],
            kinds: [0; field::CELLS],
            counts: [0; KINDS],
            scanned: false,
            next_kind: 0,
            petals_done: false,
            warmup: 2,
        }
    }

    /// I colori e i fiori dello sboccio sono pronti.
    const fn is_ready(&self) -> bool {
        self.next_kind >= KINDS
    }

    /// Il tempo dello sboccio da quando è pronto, e quanto dura da lì: il lampo e la dissolvenza
    /// si stringono nel tempo che resta.
    fn timeline(&self) -> (u16, u16) {
        (self.ticks.saturating_sub(self.ready_at), self.total.saturating_sub(self.ready_at).max(1))
    }
}

/// Le celle ricomposte al più in un fotogramma, oltre al ridisegno intero del cambio di dipinto.
/// Comporre una cella costa circa 0,9 ms sul 68030, e scriverla circa 0,5 ms per buffer: con 4
/// celle il fotogramma più pieno resta sotto i 20 ms. Il core non aspetta: si ritarda solo il
/// disegno, e una cella non resta mai indietro di più di uno stato.
const CELLS_PER_FRAME: usize = 4;

/// La dimostrazione: la partita di riferimento, con i suoi pulsanti tick per tick.
struct Demo {
    buttons: u32,
    ticks: u32,
    fingerprint: Fingerprint,
}

#[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
fn run(task: Ptr, arguments: Arguments) -> i32 {
    let demo = arguments.demo;
    let libraries = Libraries::open();
    let dos = (!libraries.dos.is_null()).then_some(Dos(libraries.dos));
    let say = |text: &[u8]| {
        if let Some(dos) = dos {
            dos.put_str(text);
        }
    };
    if libraries.graphics.is_null() || libraries.intuition.is_null() {
        say(b"HiraHira needs AmigaOS 3.0 or later.\n\0");
        return RETURN_FAIL;
    }
    // SAFETY: il nostro task: i limiti della pila.
    let stack =
        unsafe { peek32(task, offsets::TASK_SP_UPPER).wrapping_sub(peek32(task, offsets::TASK_SP_LOWER)) };
    if stack < STACK - 64 {
        say(b"HiraHira needs a bigger stack: Stack 16384\n\0");
        return RETURN_FAIL;
    }
    let gfx = Graphics(libraries.graphics);
    let intuition = Intuition(libraries.intuition);
    let joystick = (!libraries.lowlevel.is_null()).then_some(LowLevel(libraries.lowlevel));
    let mut timer_device = TimerDevice { request: [0; offsets::TIME_REQUEST_SIZE / 4], open: false };
    let timer = timer_device.open();

    let size = u32::try_from(core::mem::size_of::<World>()).unwrap_or(u32::MAX);
    let memory = exec::alloc_mem(size, exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<World>();
    if memory.is_null() {
        say(b"HiraHira is out of memory.\n\0");
        return RETURN_FAIL;
    }
    // La dimostrazione comincia sempre nella stessa stagione, per avere ogni volta le stesse
    // immagini: la primavera, o quella chiesta.
    let start = if demo { Season::on(0, arguments.start()) } else { today(dos) };
    let seed = if demo { SEED } else { seed(dos, timer) };
    let canvas = CanvasMemory::new();
    let result = match (Game::new(Rules::default(), seed), canvas) {
        (Ok(game), Some(canvas)) => {
            let shown = look::painting(start);
            let world = World {
                gfx,
                game,
                look: Look::new(),
                pace: Pace::default(),
                frames: Frames::default(),
                controls: Controls::default(),
                start,
                shown,
                target: shown,
                previous: shown,
                fade: Fade::Still,
                redraw: [true; 2],
                palette: Palette::new(),
                palette_loads: 0,
                canvas,
                backdrop: Backdrop { bit_map: core::ptr::null_mut() },
                stats: Stats::default(),
                demo: demo.then(|| Demo { buttons: BUTTONS_SEED, ticks: 0, fingerprint: Fingerprint::new() }),
                gusts: 0,
                bloom: None,
                bloom_shown: [[0; 3]; bloom::COUNT],
                painting_level: 16,
                spare_loads: 0,
                petals: Petals::NEW,
                petal_warmup: [0; 2],
                on_sprites: false,
            };
            // SAFETY: memoria nostra, grande quanto un World.
            unsafe { memory.write(world) };
            // SAFETY: appena scritto.
            let world = unsafe { &mut *memory };
            let result = world.play(intuition, joystick, timer, &say);
            // SAFETY: si chiude tutto prima di liberare la memoria.
            unsafe { core::ptr::drop_in_place(memory) };
            result
        }
        (Err(_), _) => RETURN_FAIL,
        (_, None) => {
            say(b"HiraHira is out of memory.\n\0");
            RETURN_FAIL
        }
    };
    // SAFETY: allocata qui sopra con questa misura.
    unsafe { exec::free_mem(memory.cast(), size) };
    drop(timer_device);
    result
}

/// La stagione vera di oggi nel giardino giapponese, dall'orologio del sistema.
fn today(dos: Option<Dos>) -> Season {
    let days = dos.map_or(0, |dos| dos.date_stamp()[0]);
    // Dal primo gennaio 1978, il giorno zero di AmigaDOS, al 1970 di Unix: 2922 giorni.
    let seconds = (i64::from(days) + 2922) * 86_400;
    Season::on(0, Date::from_unix_seconds(seconds))
}

/// Un seme dall'ora e dall'EClock.
fn seed(dos: Option<Dos>, timer: Option<Timer>) -> u32 {
    let [days, minutes, ticks] = dos.map_or([0; 3], Dos::date_stamp);
    let clock = timer.map_or(0, |timer| timer.read_e_clock().0);
    (days.wrapping_mul(1440) ^ minutes.rotate_left(11) ^ ticks.rotate_left(22) ^ clock).max(1)
}

impl World {
    fn play(
        &mut self,
        intuition: Intuition,
        joystick: Option<LowLevel>,
        timer: Option<Timer>,
        say: &dyn Fn(&[u8]),
    ) -> i32 {
        let painting = Ilbm::parse(assets::painting(self.shown));
        let Some(painting) = painting else {
            return RETURN_FAIL;
        };
        self.palette.fill(painting.colours, 0, 16);
        let mut display = match Display::open(self.gfx, intuition, &self.palette) {
            Ok(display) => display,
            Err(display::Problem::NoAga) => {
                say(b"HiraHira needs the AGA chipset.\n\0");
                return RETURN_FAIL;
            }
            Err(display::Problem::NoScreen) => {
                say(b"HiraHira cannot open a 320x256 screen with 256 colours.\n\0");
                return RETURN_FAIL;
            }
        };
        self.backdrop.bit_map = self.gfx.alloc_bit_map(
            (display::WIDTH, display::HEIGHT),
            display::DEPTH,
            graphics::BMF_DISPLAYABLE,
            display.screen_bit_map(),
        );
        if self.backdrop.bit_map.is_null() {
            drop(display);
            say(b"HiraHira is out of chip memory.\n\0");
            return RETURN_FAIL;
        }
        self.on_sprites = display.has_sprites();
        self.backdrop.paint(self.gfx, &painting);
        self.capture();
        // Il primo fotogramma pronto in tutti e due i buffer prima di mostrare lo schermo. La
        // palette si carica dopo ogni cambio: con la ROM AROS il secondo buffer nasce con la
        // lista del copper tutta nera, e `LoadRGB32` cambia solo quella del buffer mostrato.
        for _ in 0..2 {
            display.wait_safe();
            self.draw(&mut display);
            display.swap();
            display.load(&self.palette);
        }
        display.show();
        let result = self.run_frames(&mut display, joystick, timer);
        self.report(timer);
        // La console dell'emulatore scrive le righe un poco dopo: si aspetta qualche fotogramma.
        for _ in 0..10 {
            self.gfx.wait_tof();
        }
        drop(display);
        self.gfx.wait_blit();
        // SAFETY: lo sfondo non serve più a nessuna blittata.
        unsafe { self.gfx.free_bit_map(self.backdrop.bit_map) };
        result
    }

    fn run_frames(&mut self, display: &mut Display, joystick: Option<LowLevel>, timer: Option<Timer>) -> i32 {
        loop {
            while let Some(code) = display.next_key() {
                self.controls.key(code);
            }
            if self.controls.quit() {
                return RETURN_OK;
            }
            let stick = joystick
                .map_or_else(read_registers, |joystick| Joystick::from_port(joystick.read_joy_port(1)));
            let buttons = self.controls.buttons(stick);
            display.wait_safe();
            // Gli sprite del fotogramma appena mostrato, e i colori della coppia nuova.
            if display.commit(&mut self.canvas.get().chains) {
                self.stats.sprite_waits += 1;
            }
            if self.palette_loads > 0 {
                display.load_bank(&self.palette, BANK);
                self.palette_loads -= 1;
            }
            if self.spare_loads > 0 {
                display.load_bank(&self.palette, SPARE);
                self.spare_loads -= 1;
                if let Some(run) = &mut self.bloom {
                    run.warmup = run.warmup.saturating_sub(1);
                }
                self.petal_warmup = self.petal_warmup.map(|loads| loads.saturating_sub(1));
            }
            let clock = timer.map(Timer::read_e_clock);
            let frames = clock.map_or(1, |(now, frequency)| self.frames.passed(now, frequency / 50));
            for _ in 0..frames {
                for _ in 0..self.pace.ticks() {
                    if let Some(result) = self.tick(buttons) {
                        return result;
                    }
                }
            }
            self.fade_step(display);
            self.draw(display);
            if let (Some(timer), Some((begin, _))) = (timer, clock) {
                self.measure(timer, begin);
            }
            display.swap();
        }
    }

    /// Un tick del core. Nella dimostrazione i pulsanti sono quelli della partita di riferimento,
    /// e dopo i suoi 20 000 tick esce: 0 se l'impronta è quella del Mac, 10 se no.
    fn tick(&mut self, buttons: Buttons) -> Option<i32> {
        let buttons = match &mut self.demo {
            Some(demo) => reference_buttons(&mut demo.buttons),
            None => buttons,
        };
        let before = self.game.phase();
        let events = *self.game.step(buttons);
        let after = self.game.phase();
        if matches!(after, Phase::Clearing(_) | Phase::Sweeping) && after != before {
            self.gusts = self.gusts.wrapping_add(1);
        }
        self.bloom_tick();
        self.petals.tick();
        let mut season_changed = false;
        for event in events.iter() {
            season_changed |= event == Event::SeasonChanged;
            if let Some(demo) = &mut self.demo {
                event.hash(&mut demo.fingerprint);
            }
        }
        self.look.observe(events.iter(), &self.game);
        if season_changed {
            self.target = look::painting(self.start.after(self.game.seasons_passed()));
            if self.fade == Fade::Still && self.target != self.shown {
                self.fade = Fade::Out(0);
            }
        }
        let demo = self.demo.as_mut()?;
        demo.ticks += 1;
        if demo.ticks < TICKS {
            return None;
        }
        let fingerprint = seal(&self.game, core::mem::take(&mut demo.fingerprint));
        debug::print(b"demo %08lx want %08lx\n\0", &[fingerprint, REFERENCE_FINGERPRINT]);
        Some(if fingerprint == REFERENCE_FINGERPRINT { RETURN_OK } else { RETURN_ERROR })
    }

    /// Un passo del cambio di stagione. Il colore pieno e il nero si caricano due volte, in due
    /// fotogrammi: con la ROM AROS `LoadRGB32` cambia solo la lista del copper del buffer
    /// mostrato, e l'altro buffer resterebbe con il passo prima.
    /// Mentre il dipinto si spegne e si riaccende, i colori della stagione si fondono da quelli di
    /// prima a quelli nuovi, a metà quando il dipinto è spento.
    fn fade_step(&mut self, display: &Display) {
        let painting = |season: usize| Ilbm::parse(assets::painting(season));
        self.fade = match self.fade {
            Fade::Still => Fade::Still,
            Fade::Out(frame) if frame <= FADE_FRAMES => {
                if let (Some(old), Some(new)) = (painting(self.shown), painting(self.target)) {
                    let level = 16 - ((frame + 1) * 16 / FADE_FRAMES).min(16);
                    self.palette.fill(old.colours, PAINTING_FIRST, level);
                    self.painting_level = level;
                    let share = ((frame + 1) * 8 / FADE_FRAMES).min(8);
                    self.palette.blend(old.colours, new.colours, SEASON_COLOURS, share);
                    display.load(&self.palette);
                }
                Fade::Out(frame + 1)
            }
            Fade::Out(_) => {
                self.previous = self.shown;
                self.shown = self.target;
                if let Some(painting) = painting(self.shown) {
                    self.backdrop.paint(self.gfx, &painting);
                    self.capture();
                }
                self.redraw = [true; 2];
                Fade::Dark(0)
            }
            Fade::Dark(frame) if frame < 2 => Fade::Dark(frame + 1),
            Fade::Dark(_) => Fade::In(0),
            Fade::In(frame) if frame <= FADE_FRAMES => {
                if let (Some(old), Some(new)) = (painting(self.previous), painting(self.shown)) {
                    let level = ((frame + 1) * 16 / FADE_FRAMES).min(16);
                    self.palette.fill(new.colours, PAINTING_FIRST, level);
                    self.painting_level = level;
                    let share = 8 + ((frame + 1) * 8 / FADE_FRAMES).min(8);
                    self.palette.blend(old.colours, new.colours, SEASON_COLOURS, share);
                    display.load(&self.palette);
                }
                Fade::In(frame + 1)
            }
            Fade::In(_) => {
                if self.target == self.shown {
                    Fade::Still
                } else {
                    Fade::Out(0)
                }
            }
        };
    }

    /// Copia in memoria nostra il campo dal dipinto appena disegnato, che è anche il campo
    /// composto senza fiori, e ritaglia i fiori della stagione.
    fn capture(&mut self) {
        // SAFETY: lo sfondo è una BitMap a 8 piani, finita di disegnare.
        let planes = unsafe { Planes::of(self.backdrop.bit_map) };
        let canvas = self.canvas.get();
        planes.read((FIELD.x, FIELD.y), &mut canvas.background);
        planes.read((EMA_CHANGING.x, EMA_CHANGING.y), &mut canvas.ema_background);
        canvas.image = canvas.background;
        canvas.composed = [Some(Stack::EMPTY); field::CELLS];
        canvas.ema_composed = None;
        if let (Some(sheet), Some(spring)) =
            (Sheet::parse(assets::blossoms(self.shown)), Sheet::parse(assets::blossoms(0)))
        {
            canvas.tiles.cut(&sheet, &spring);
        }
        // Per gli sprite: i fiori colore per colore, e quanti pixel usa ogni colore per posto.
        canvas.usage = [[0; 64]; PLACES];
        for (index, (indexed, tile)) in canvas.indexed.iter_mut().zip(&canvas.tiles.blossoms).enumerate() {
            *indexed = Indexed::of(tile);
            indexed.count(&mut canvas.usage[index % PLACES]);
        }
        if let Some(painting) = Ilbm::parse(assets::painting(self.shown)) {
            canvas.rgb = core::array::from_fn(|index| {
                let at = index * 3;
                painting.colours.get(at..at + 3).map_or([0; 3], |bytes| [bytes[0], bytes[1], bytes[2]])
            });
        }
        canvas.distances.fill(&canvas.rgb);
        // Per lo sboccio: i colori dei fiori aperti e della brina, la luce e il velo.
        canvas.open_usage = [[0; 64]; KINDS];
        for (usage, indexed) in canvas.open_usage.iter_mut().zip(&canvas.indexed[..PLACES]) {
            indexed.count(usage);
        }
        Indexed::of(&canvas.tiles.frost).count(&mut canvas.open_usage[PLACES]);
        for (place, outline) in canvas.tiles.outlines.iter_mut().enumerate() {
            *outline =
                Tile::outline(light_tone(Kind::Blossom(u8::try_from(place).unwrap_or(0)), &canvas.rgb));
        }
        canvas.light =
            bloom::mix(canvas.rgb[usize::from(WARM_WHITE)], canvas.rgb[usize::from(SEASON_LIGHT)], 64);
        if let Some(painting) = Ilbm::parse(assets::painting(self.shown)) {
            let mut counts = [0; 256];
            canvas.background.histogram(2, usize::try_from(FIELD.width).unwrap_or(0), &mut counts);
            canvas.veil = bloom::average(&counts, painting.colours);
        }
        canvas.bank_for = None;
        canvas.preparing = None;
        // I fiori sono ritagliati di nuovo: anche quelli dello sboccio.
        self.bloom = None;
    }

    /// Un tick dello sboccio: il suo tempo, e i petali quando finisce la carica.
    fn bloom_tick(&mut self) {
        let gust = self.gust();
        let Some(run) = &mut self.bloom else {
            return;
        };
        run.ticks = run.ticks.saturating_add(1).min(run.total);
        let (ticks, total) = run.timeline();
        let charged = run.is_ready() && ticks >= total * 10 / 36;
        if !charged || run.petals_done || Some(run.gust) != gust {
            return;
        }
        run.petals_done = true;
        let run = *run;
        if self.on_sprites {
            self.blow_petals(&run);
        }
    }

    /// La raffica o l'onda in corso nel core, se c'è.
    fn gust(&self) -> Option<u32> {
        matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping).then_some(self.gusts)
    }

    /// I petali di uno sboccio: dei due tipi con più celle, qualcuno per cella, con i loro colori
    /// sugli sprite 4 e 6.
    fn blow_petals(&mut self, run: &BloomRun) {
        let mut counts = [0_usize; KINDS];
        for &kind in run.kinds.iter().filter(|kind| **kind > 0) {
            counts[usize::from(kind - 1) % KINDS] += 1;
        }
        let canvas = self.canvas.get();
        for _ in 0..2 {
            let Some(most) = (0..KINDS).filter(|&kind| counts[kind] > 0).max_by_key(|&kind| counts[kind])
            else {
                break;
            };
            let cells = counts[most];
            counts[most] = 0;
            let kind =
                if most == PLACES { Kind::Frost } else { Kind::Blossom(u8::try_from(most).unwrap_or(0)) };
            let (channel, recoloured) = self.petals.claim(kind);
            if recoloured {
                let first = SPARE + single_colours(petals::CHANNELS[channel]);
                for (offset, rgb) in tones(kind, &canvas.rgb).into_iter().enumerate() {
                    self.palette.set(first + offset, rgb);
                }
                self.spare_loads = 2;
                self.petal_warmup[channel] = 2;
            }
            // Due petali per cella, uno se le celle sono tante: al più metà dei petali per tipo.
            let each = if cells * 2 <= petals::MAX / 2 { 2 } else { 1 };
            let stride = (cells * each).div_ceil(petals::MAX / 2).max(1);
            let wanted = u8::try_from(most + 1).unwrap_or(0);
            let cells =
                run.kinds.iter().enumerate().filter(|(_, kind)| **kind == wanted).map(|(index, _)| index);
            for index in cells.step_by(stride) {
                let (row, column) = (index / COLUMNS, index % COLUMNS);
                let centre = (
                    FIELD.x + i16::try_from(column).unwrap_or(0) * CELL + CELL / 2,
                    FIELD.y + i16::try_from(row).unwrap_or(0) * CELL + CELL / 2,
                );
                for _ in 0..each {
                    self.petals.spawn(channel, centre);
                }
            }
        }
    }

    /// Lo sboccio di questo fotogramma: finisce quello di prima quando nessuna cella ha più i suoi
    /// colori, ne comincia uno se il core ha una raffica e i colori sono liberi, lo prepara un
    /// pezzo per fotogramma, e i colori riservati vanno al punto giusto del lampo o della
    /// dissolvenza.
    fn update_bloom(&mut self) {
        let gust = self.gust();
        if let Some(run) = self.bloom
            && Some(run.gust) != gust
        {
            let canvas = self.canvas.get();
            let blown_left = (canvas.composed.iter().chain(&canvas.drawn[0]).chain(&canvas.drawn[1]))
                .flatten()
                .any(Stack::is_blown);
            if !blown_left {
                self.bloom = None;
            }
        }
        match (self.bloom, gust) {
            (None, Some(gust)) => {
                self.bloom = Some(BloomRun::new(gust, self.game.progress().total, self.game.chain()));
                return;
            }
            (Some(mut run), _) if !run.is_ready() => {
                if Some(run.gust) == gust {
                    self.prepare_bloom(&mut run);
                    self.bloom = Some(run);
                } else {
                    self.bloom = None;
                }
                return;
            }
            _ => {}
        }
        let Some(run) = self.bloom else {
            return;
        };
        let canvas = self.canvas.get();
        let level = self.painting_level;
        let shades = run.start.map(|start| {
            let shade = bloom::shade(start, canvas.light, canvas.veil, run.timeline(), run.chain);
            shade.map(|value| u8::try_from(u32::from(value) * level / 16).unwrap_or(u8::MAX))
        });
        if shades != self.bloom_shown || run.warmup > 0 {
            for (&slot, &rgb) in bloom::SLOTS.iter().zip(&shades) {
                self.palette.set(slot, rgb);
            }
            self.bloom_shown = shades;
            self.spare_loads = 2;
        }
    }

    /// Quali fiori il vento porta via nello sboccio `run`. Si guarda il fotogramma dopo quello in
    /// cui comincia la raffica, che ha già il tick più caro del core: costa circa 5 ms sul 68030.
    fn scan_bloom(&self, run: &mut BloomRun) {
        let phase = self.game.phase();
        let board = self.game.board();
        let mut kinds = [0_u8; field::CELLS];
        let mut counts = [0_u8; KINDS];
        for position in Position::all().filter(|position| position.row.is_visible()) {
            let blown = match phase {
                Phase::Clearing(mask) => mask.contains(position),
                _ => true,
            };
            let kind = match board.cell(position) {
                Cell::Blossom(variety) if blown => usize::from(variety.index()) % PLACES,
                Cell::Frost if blown => PLACES,
                _ => continue,
            };
            let row = usize::from(VISIBLE_ROWS - 1 - position.row.index());
            kinds[row * COLUMNS + usize::from(position.column.index())] = u8::try_from(kind + 1).unwrap_or(0);
            counts[kind] += 1;
        }
        run.kinds = kinds;
        run.counts = counts;
        run.scanned = true;
    }

    /// Un pezzo della preparazione dello sboccio, uno per fotogramma: quali fiori, poi i colori
    /// riservati, poi al più [`BLOOM_KINDS_PER_FRAME`] tipi di fiore nei colori riservati. Sul
    /// 68030 tutto insieme costava 27 ms.
    fn prepare_bloom(&mut self, run: &mut BloomRun) {
        if !run.scanned {
            self.scan_bloom(run);
            return;
        }
        let canvas = self.canvas.get();
        let Some(colours) = run.colours else {
            let mut usage = [0_u32; 64];
            for (&count, kind_usage) in run.counts.iter().zip(&canvas.open_usage) {
                for (total, pixels) in usage.iter_mut().zip(kind_usage) {
                    *total += u32::from(count) * pixels;
                }
            }
            let colours = Colours::choose(&usage, &canvas.distances);
            run.start = colours.start.map(|colour| canvas.rgb[usize::from(colour) % 64]);
            run.colours = Some(colours);
            return;
        };
        let mut done = 0;
        while run.next_kind < KINDS && done < BLOOM_KINDS_PER_FRAME {
            let kind = run.next_kind;
            run.next_kind += 1;
            if run.counts[kind] == 0 {
                continue;
            }
            // Solo le coppie dei colori che il fiore usa: con tutte costava il quadruplo.
            let open = if kind == PLACES { &canvas.tiles.frost } else { &canvas.tiles.blossoms[kind] };
            let mut pairs = [(0, 0); 64];
            let mut len = 0;
            let used = colours
                .pairs()
                .iter()
                .filter(|(fixed, _)| canvas.open_usage[kind][usize::from(*fixed) % 64] > 0);
            for &pair in used {
                pairs[len] = pair;
                len += 1;
            }
            canvas.tiles.blown[kind] = open.mapped(&pairs[..len]);
            done += 1;
        }
        if run.is_ready() {
            run.ready_at = run.ticks;
        }
    }

    /// Il banco della coppia dei posti `places`, ancora senza fiori: i suoi colori.
    fn start_bank(canvas: &Canvas, places: (u8, u8)) -> Preparing {
        let (pivot, satellite) = (usize::from(places.0) % PLACES, usize::from(places.1) % PLACES);
        let mut usage = canvas.usage[pivot];
        for (count, more) in usage.iter_mut().zip(&canvas.usage[satellite]) {
            *count += more;
        }
        // Lo sprite 5, da solo, legge i posti 9 e 10 del banco: i toni chiari dei due fiori, per i
        // quadrati di atterraggio.
        let mut bank = Bank::choose(&usage, &canvas.distances);
        let (first, second) = (
            light_tone(Kind::Blossom(places.0), &canvas.rgb),
            light_tone(Kind::Blossom(places.1), &canvas.rgb),
        );
        bank.pin(first, OUTLINE_SLOTS[0], &canvas.rgb);
        if bank.slot_of(second, &canvas.rgb) != OUTLINE_SLOTS[0] {
            bank.pin(second, OUTLINE_SLOTS[1], &canvas.rgb);
        }
        Preparing { places, bank, done: 0 }
    }

    /// Mette nei posti del banco in preparazione al più `budget` fiori ancora da fare, nelle
    /// forme che non si vedono. Vero se li ha fatti tutti.
    fn convert(canvas: &mut Canvas, preparing: &mut Preparing, budget: usize) -> bool {
        let (pivot, satellite) =
            (usize::from(preparing.places.0) % PLACES, usize::from(preparing.places.1) % PLACES);
        let back = 1 - canvas.shown_bank;
        let until = (preparing.done + budget).min(2 * FRAMES);
        for index in preparing.done..until {
            let (frame, place) = if index < FRAMES { (index, pivot) } else { (index - FRAMES, satellite) };
            canvas.shapes[back][index] = Shape::of(&canvas.indexed[frame * PLACES + place], &preparing.bank);
        }
        preparing.done = until;
        until == 2 * FRAMES
    }

    /// Mostra il banco preparato: i suoi colori nella palette, che si carica nei prossimi due
    /// fotogrammi, e i suoi fiori per gli sprite.
    fn show_bank(&mut self, preparing: &Preparing) {
        let canvas = self.canvas.get();
        for (slot, &colour) in preparing.bank.colours.iter().enumerate() {
            self.palette.set(BANK + 1 + slot, canvas.rgb[usize::from(colour) % 64]);
        }
        canvas.shown_bank = 1 - canvas.shown_bank;
        canvas.bank_for = Some(preparing.places);
        let second = light_tone(Kind::Blossom(preparing.places.1), &canvas.rgb);
        canvas.second_outline = usize::from(preparing.bank.slot_of(second, &canvas.rgb) != OUTLINE_SLOTS[0]);
        canvas.preparing = None;
        canvas.pair_shape = None;
        canvas.ghosts_drawn = None;
        self.palette_loads = 2;
    }

    /// Il banco giusto per la coppia che si vede, `now`, e un pezzo di quello della prossima.
    /// Quando non c'è una coppia, il banco della prossima si mostra appena è pronto: i suoi colori
    /// arrivano sullo schermo prima di lei.
    fn update_bank(&mut self, now: Option<(u8, u8)>) {
        let next = self.game.next_pairs().first().map(|kinds| (kinds.pivot.index(), kinds.satellite.index()));
        let canvas = self.canvas.get();
        if let Some(now) = now
            && canvas.bank_for != Some(now)
        {
            // Una coppia senza banco pronto, come all'inizio della stagione: tutto subito.
            let mut preparing = match canvas.preparing {
                Some(preparing) if preparing.places == now => preparing,
                _ => Self::start_bank(canvas, now),
            };
            Self::convert(canvas, &mut preparing, 2 * FRAMES);
            self.show_bank(&preparing);
            return;
        }
        let canvas = self.canvas.get();
        if let Some(next) = next
            && canvas.bank_for != Some(next)
        {
            let preparing = match canvas.preparing {
                Some(mut preparing) if preparing.places == next => {
                    if Self::convert(canvas, &mut preparing, SHAPES_PER_FRAME) && now.is_none() {
                        self.show_bank(&preparing);
                        return;
                    }
                    preparing
                }
                // Scegliere i colori basta per questo fotogramma.
                _ => Self::start_bank(canvas, next),
            };
            canvas.preparing = Some(preparing);
        }
    }

    /// Prepara le catene degli sprite per questo fotogramma: la coppia che cade, al pixel, e le
    /// sagome. Si copiano in Chip RAM quando il fotogramma va sullo schermo.
    fn prepare_sprites(&mut self) {
        let pair = self.look.pair(&self.game, self.pace.fifths());
        self.update_bank(pair.map(|(place, _)| (place.kinds.pivot.index(), place.kinds.satellite.index())));
        let canvas = self.canvas.get();
        let [pivot_chain, satellite_chain, ..] = &mut canvas.chains;
        pivot_chain.begin();
        satellite_chain.begin();
        if let Some((place, frame)) = pair {
            let (pivot, satellite) = (place.pivot, place.satellite);
            let corner = (pivot.0.min(satellite.0), pivot.1.min(satellite.1));
            let height = usize::try_from(pivot.1.max(satellite.1) + CELL - corner.1).unwrap_or(0);
            let shape = PairShape {
                pivot: (pivot.0 - corner.0, pivot.1 - corner.1),
                satellite: (satellite.0 - corner.0, satellite.1 - corner.1),
                frame,
            };
            if canvas.pair_shape != Some(shape) {
                let row = frame_row(frame) as usize;
                canvas.pair_strip.clear(height);
                for (offset, index) in [(shape.satellite, FRAMES + row), (shape.pivot, row)] {
                    let x = usize::try_from(offset.0).unwrap_or(0);
                    canvas.pair_strip.place(&canvas.shapes[canvas.shown_bank][index], x, i32::from(offset.1));
                }
                canvas.pair_shape = Some(shape);
            }
            if let Some((corner, lines)) = visible(corner, height) {
                pivot_chain.segment(Origin::PAL, corner, &canvas.pair_strip, lines.clone(), false);
                satellite_chain.segment(Origin::PAL, corner, &canvas.pair_strip, lines, true);
            }
        } else {
            canvas.pair_shape = None;
        }
        pivot_chain.end();
        satellite_chain.end();
        // I petali, sugli sprite 4 e 6.
        for (channel, chain) in canvas.chains[PETALS..].iter_mut().enumerate() {
            let hidden = self.petal_warmup[channel] > 0;
            if (self.petals.is_empty() || hidden) && !canvas.petals_shown[channel] {
                continue;
            }
            let mut segments = [const { None }; petals::SEGMENTS];
            let strip = &mut canvas.petal_strips[channel];
            let count = if hidden {
                0
            } else {
                self.petals.layout(channel, &canvas.petal_shapes, strip, &mut segments)
            };
            chain.begin();
            for (corner, lines) in segments.into_iter().flatten() {
                chain.segment(Origin::PAL, corner, strip, lines, false);
            }
            chain.end();
            canvas.petals_shown[channel] = count > 0;
        }
        let ghosts = Look::ghosts(&self.game);
        if canvas.ghosts_drawn == Some(ghosts) {
            return;
        }
        canvas.ghosts_drawn = Some(ghosts);
        let pivot_place = canvas.bank_for.map_or(0, |places| places.0);
        let second = canvas.second_outline;
        let shape_of = |ghost: &Ghost| if ghost.place == pivot_place { 0 } else { second };
        // Dall'alto: vicini, un pezzo solo; lontani, due pezzi, con almeno una riga vuota tra loro.
        let mut cells = ghosts;
        cells.sort_unstable_by_key(|ghost| ghost.map_or(i16::MAX, |ghost| ghost.corner.1));
        let mut pieces: [Option<Piece>; 2] = [None; 2];
        match cells {
            [Some(top), Some(bottom)] if bottom.corner.1 - top.corner.1 <= CELL => {
                let corner = (top.corner.0.min(bottom.corner.0), top.corner.1);
                let height = usize::try_from(bottom.corner.1 + CELL - top.corner.1).unwrap_or(0);
                canvas.ghost_strip.clear(height);
                for ghost in [top, bottom] {
                    let x = usize::try_from(ghost.corner.0 - corner.0).unwrap_or(0);
                    let y = i32::from(ghost.corner.1 - corner.1);
                    canvas.ghost_strip.place(&canvas.outline_shapes[shape_of(&ghost)], x, y);
                }
                pieces[0] = Some((corner, 0, height));
            }
            _ => {
                canvas.ghost_strip.clear(GHOST_LINES);
                for (piece, ghost) in pieces.iter_mut().zip(cells.iter().flatten()) {
                    let first =
                        if ghost.corner.1 == cells[0].map_or(0, |top| top.corner.1) { 0 } else { 2 * SIDE };
                    canvas.ghost_strip.place(
                        &canvas.outline_shapes[shape_of(ghost)],
                        0,
                        i32::try_from(first).unwrap_or(0),
                    );
                    *piece = Some((ghost.corner, first, first + SIDE));
                }
            }
        }
        let chain = &mut canvas.chains[LANDING];
        chain.begin();
        for (corner, from, to) in pieces.into_iter().flatten() {
            if let Some((corner, lines)) = visible(corner, to - from) {
                let lines = from + lines.start..from + lines.end;
                chain.segment(Origin::PAL, corner, &canvas.ghost_strip, lines, false);
            }
        }
        chain.end();
    }

    /// Disegna il fotogramma nel buffer di dietro: le celle del campo cambiate dall'ultima volta
    /// in questo buffer, composte dalla CPU, e l'ema se sono cambiati anteprime o punteggio.
    fn draw(&mut self, display: &mut Display) {
        let back = display.back();
        let bit_map = display.bit_map(back);
        let gfx = self.gfx;
        let whole = self.redraw[back];
        if whole {
            // SAFETY: sfondo e buffer sono BitMap di 320 × 256 a 8 piani.
            unsafe {
                gfx.blt_bit_map(
                    self.backdrop.bit_map,
                    (0, 0),
                    bit_map,
                    (0, 0),
                    (display::WIDTH, display::HEIGHT),
                    graphics::MINTERM_COPY,
                );
            }
            gfx.wait_blit();
            self.redraw[back] = false;
            let canvas = self.canvas.get();
            canvas.drawn[back] = [None; field::CELLS];
            canvas.ema[back] = None;
        }
        let on_sprites = display.has_sprites();
        let sprites = self.look.sprites(&self.game, !on_sprites);
        // SAFETY: il buffer è una BitMap a 8 piani.
        let planes = unsafe { Planes::of(bit_map) };
        // L'ema: ricomposto dalla CPU quando cambiano anteprime o punteggio, come il campo.
        let ema = Ema::of(sprites.as_slice(), self.game.score());
        let canvas = self.canvas.get();
        if canvas.ema[back] != Some(ema) {
            if canvas.ema_composed != Some(ema) {
                compose_ema(canvas, &ema);
                canvas.ema_composed = Some(ema);
            }
            // Solo le righe delle nicchie se è cambiato solo quello che c'è dentro, solo la carta
            // se è cambiato solo il punteggio.
            let label = usize::from((LABEL.y - EMA_CHANGING.y).cast_unsigned());
            let lines = match canvas.ema[back] {
                Some(drawn) if drawn.previews == ema.previews => label..EMA_ROWS,
                Some(drawn) if drawn.score == ema.score => 0..label,
                _ => 0..EMA_ROWS,
            };
            planes.write((EMA_CHANGING.x, EMA_CHANGING.y), lines, &canvas.ema_image);
            canvas.ema[back] = Some(ema);
        }
        let mut stacks = field::stacks(sprites.as_slice());
        self.update_bloom();
        let gust = self.gust();
        let canvas = self.canvas.get();
        // Finché lo sboccio non ha i colori, i fiori che il vento porta via restano come sono.
        if gust.is_some()
            && self.bloom.is_none_or(|run| Some(run.gust) != gust || !run.is_ready() || run.warmup > 0)
        {
            for stack in &mut stacks {
                *stack = stack.unblown();
            }
        }
        // Al più CELLS_PER_FRAME celle: prima quelle che cambiano per il gioco, dal basso, poi
        // quelle che tornano al dipinto dopo lo sboccio, poi quelle che vanno nei colori dello
        // sboccio, dall'alto, come un'onda. Un solo confronto per cella: con il nostro backend
        // m68k confrontare le pile costa, e tre giri su tutte costavano 7 ms sul 68030.
        let mut changed = [(0_u8, 0_u8); field::CELLS];
        let mut count = 0;
        for (index, (want, have)) in stacks.iter().zip(&canvas.composed).enumerate() {
            if have.as_ref() != Some(want) {
                let class =
                    if want.is_blown() { 2 } else { u8::from(have.is_some_and(|have| have.is_blown())) };
                changed[count] = (u8::try_from(index).unwrap_or(0), class);
                count += 1;
            }
        }
        let changed = &changed[..count];
        let budget = if whole { field::CELLS } else { CELLS_PER_FRAME };
        let order = changed.iter().rev().filter(|(_, class)| *class == 0).chain(
            changed
                .iter()
                .filter(|(_, class)| *class == 1)
                .chain(changed.iter().filter(|(_, class)| *class == 2)),
        );
        for &(index, _) in order.take(budget) {
            let index = usize::from(index);
            canvas.image.compose(index, &stacks[index], &canvas.background, &canvas.tiles);
            canvas.composed[index] = Some(stacks[index]);
        }
        for index in 0..field::CELLS {
            if canvas.drawn[back][index] != canvas.composed[index] {
                planes.write_cell(index, &canvas.image);
                canvas.drawn[back][index] = canvas.composed[index];
            }
        }
        gfx.wait_blit();
        if on_sprites {
            self.prepare_sprites();
        }
    }

    /// Il tempo di lavoro del fotogramma e la distanza dal precedente, in tick dell'EClock.
    fn measure(&mut self, timer: Timer, begin: u32) {
        let (now, frequency) = timer.read_e_clock();
        let micros = |ticks: u32| ticks.saturating_mul(1000) / (frequency / 1000).max(1);
        let work = micros(now.wrapping_sub(begin));
        let stats = &mut self.stats;
        stats.frames += 1;
        stats.work_total = stats.work_total.saturating_add(work);
        stats.work_max = stats.work_max.max(work);
        let busy =
            matches!(self.game.phase(), hirahira_core::Phase::Clearing(_) | hirahira_core::Phase::Sweeping);
        if busy {
            stats.busy_max = stats.busy_max.max(work);
        }
        if self.fade == Fade::Still {
            stats.still_max = stats.still_max.max(work);
        }
        stats.over_budget += u32::from(work > 20_000);
        // Un fotogramma è in ritardo se dal precedente è passato più di un fotogramma e mezzo.
        if stats.previous != 0 {
            let gap = micros(begin.wrapping_sub(stats.previous));
            stats.elapsed = stats.elapsed.saturating_add(gap);
            if gap > 30_000 {
                stats.late += 1;
                stats.busy_late += u32::from(busy);
            }
        }
        stats.previous = begin;
    }

    /// Le misure della velocità, sulla console dell'emulatore: fotogrammi, quelli in ritardo,
    /// il lavoro medio e massimo, e il massimo mentre i fiori sbocciano.
    fn report(&self, timer: Option<Timer>) {
        if timer.is_none() {
            return;
        }
        let stats = &self.stats;
        debug::print(b"frames %ld, late %ld\n\0", &[stats.frames, stats.late]);
        debug::print(
            b"work avg %ld us, max %ld us\n\0",
            &[stats.work_total / stats.frames.max(1), stats.work_max],
        );
        debug::print(b"busiest clear %ld us\n\0", &[stats.busy_max]);
        debug::print(
            b"max without season change %ld us, over 20 ms %ld, late while clearing %ld\n\0",
            &[stats.still_max, stats.over_budget, stats.busy_late],
        );
        let tenths = stats.frames.saturating_mul(10_000) / (stats.elapsed / 1000).max(1);
        debug::print(b"frames per second x10 %ld\n\0", &[tenths]);
        debug::print(b"sprite waits %ld\n\0", &[stats.sprite_waits]);
    }
}

/// Ricompone le parti dell'ema che cambiano: sopra il dipinto, le anteprime nelle nicchie e il
/// punteggio a pennello, centrato sulla carta.
fn compose_ema(canvas: &mut Canvas, ema: &Ema) {
    let origin = |x: i16, y: i16| {
        (usize::try_from(x - EMA_CHANGING.x).unwrap_or(0), usize::try_from(y - EMA_CHANGING.y).unwrap_or(0))
    };
    canvas.ema_image = canvas.ema_background;
    for placed in ema.previews.iter().flatten() {
        if let Some(tile) = canvas.tiles.tile(placed.sprite) {
            let (x, y) = origin(placed.x, placed.y);
            canvas.ema_image.place(tile, x, y);
        }
    }
    let Some(metrics) = Metrics::parse(assets::metrics()) else {
        return;
    };
    let mut buffer = [0; 10];
    let text = look::digits(ema.score, &mut buffer);
    let centre = u32::from(SCORE.0.cast_unsigned()) * 16;
    let mut pen = centre.saturating_sub(metrics.width(text) / 2);
    // La cima delle cifre sta `baseline - DIGIT_HEIGHT` righe sotto la cima della cella.
    let lift = metrics.baseline.saturating_sub(DIGIT_HEIGHT.cast_unsigned());
    for &character in text {
        let (Some((_, advance)), Some(tile)) =
            (metrics.glyph(character), canvas.tiles.digits.get(usize::from(character.wrapping_sub(b'0'))))
        else {
            continue;
        };
        let x = i16::try_from((pen + 8) / 16).unwrap_or(0) - metrics.origin.cast_signed();
        let (x, y) = origin(x, SCORE.1 - lift.cast_signed());
        canvas.ema_image.place(tile, x, y);
        pen += u32::from(advance);
    }
}

/// Il bianco caldo del lampo, la fibra chiara della carta washi, e la seta chiara della stagione
/// che lo tinge (`hirahira_assets`, `palette.rs`).
const WARM_WHITE: u8 = 7;
const SEASON_LIGHT: u8 = 20;
/// I posti del banco della coppia che lo sprite 5, da solo, legge come colori 1 e 2.
#[allow(clippy::cast_possible_truncation, reason = "posti da 1 a 15")]
const OUTLINE_SLOTS: [u8; 2] =
    [single_colours(NUMBERS[LANDING] as usize) as u8, single_colours(NUMBERS[LANDING] as usize) as u8 + 1];
/// Il primo colore dei fiori tra i fissi, e i toni di ogni famiglia, dal posto 0.
const FLOWERS_START: usize = 28;
const TONES: usize = 5;
/// I grigi della brina: dal più scuro.
const GREYS: usize = 24;

/// La luminosità di un colore, come la vede l'occhio, per ordinare i toni.
fn luma(rgb: Rgb) -> u32 {
    2 * u32::from(rgb[0]) + 5 * u32::from(rgb[1]) + u32::from(rgb[2])
}

/// I colori fissi dei toni di un tipo, dal più scuro: i cinque della famiglia di un fiore, o i
/// grigi della brina.
fn family(kind: Kind, rgb: &[Rgb; 64]) -> [u8; TONES] {
    let first = match kind {
        Kind::Blossom(place) => FLOWERS_START + TONES * (usize::from(place) % PLACES),
        Kind::Frost => GREYS,
    };
    let mut tones: [u8; TONES] =
        core::array::from_fn(|tone| u8::try_from((first + tone).min(63)).unwrap_or(0));
    if kind == Kind::Frost {
        tones[TONES - 1] = tones[TONES - 2];
    }
    tones.sort_unstable_by_key(|&tone| luma(rgb[usize::from(tone)]));
    tones
}

/// Il tono chiaro di un tipo: dei quadrati di atterraggio.
fn light_tone(kind: Kind, rgb: &[Rgb; 64]) -> u8 {
    family(kind, rgb)[TONES - 1]
}

/// I tre colori dei petali di un tipo: il corpo, la luce e l'ombra.
fn tones(kind: Kind, rgb: &[Rgb; 64]) -> [Rgb; 3] {
    let tones = family(kind, rgb).map(|tone| rgb[usize::from(tone)]);
    [tones[2], tones[TONES - 1], tones[0]]
}

/// La riga della tavola dei fiori per un fotogramma.
const fn frame_row(frame: Frame) -> u32 {
    match frame {
        Frame::Open => 0,
        Frame::TwoThirds => 1,
        Frame::OneThird => 2,
        Frame::Bud => 3,
        Frame::Turned30 => 4,
        Frame::Turned60 => 5,
        Frame::Ghost => 6,
    }
}

/// Il joystick senza lowlevel.library: si leggono, senza scrivere, `JOY1DAT` e la porta A del
/// CIA-A.
fn read_registers() -> Joystick {
    // SAFETY: due registri in sola lettura, che ci sono su ogni Amiga.
    unsafe {
        let joy1dat = core::ptr::read_volatile(0x00DF_F00C as *const u16);
        let ciaa = core::ptr::read_volatile(0x00BF_E001 as *const u8);
        Joystick::from_registers(joy1dat, ciaa)
    }
}
