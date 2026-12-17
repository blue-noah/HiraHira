//! Il gioco sull'Amiga: apre librerie e schermo, prepara dipinto e fiori, e a ogni semiquadro
//! legge i comandi, fa avanzare il core e scrive gli sprite; un semiquadro sì e uno no disegna il
//! campo nel buffer di dietro e cambia buffer.
//!
//! **Il tempo.** Lo schermo è interlacciato: 50 semiquadri al secondo, 25 quadri. Il core va
//! sempre a 60 tick al secondo, 6 ogni 5 semiquadri ([`Pace`]). Gli sprite si muovono a ogni
//! semiquadro, il campo e l'ema si ridisegnano a ogni quadro.
//!
//! **I colori.** Tutti passano da [`Colours`]: i 24 fissi e i 32 del dipinto della prima fascia
//! nella palette di sistema, con `LoadRGB32`; gli insiemi delle fasce, lo sboccio e i banchi degli
//! sprite nella `UCopList` ([`crate::copper`]). Le dissolvenze scalano tutti insieme.

use core::hash::Hash;

use hirahira_amiga_core::{
    BUTTONS_SEED, Fingerprint, REFERENCE_FINGERPRINT, SEED, TICKS, reference_buttons, seal,
};
use hirahira_core::{Buttons, Cell, Event, Game, Phase, Position, Rules, VISIBLE_ROWS};
use hirahira_garden::{Date, Season};

use crate::arguments::Arguments;
use crate::assets;
use crate::blitter::{self, Blit, Buffers, Cookie, Image, Source, Spot, Square, Surface};
use crate::bloom::{self, Rgb};
use crate::controls::{Controls, Frames, Joystick, Pace};
use crate::copper::{self, Colour, Program};
use crate::debug::{self as overlay, Mode, Overlay, Sample, State};
use crate::display::{self, CHANNELS, Chains, Display, PAIR, PETALS, Palette};
use crate::field::{self, CELL_WORDS, COLUMNS, SIDE, Stack, Tile};
use crate::formats::{Banks, FIXED, Metrics, Painting, Sheet};
use crate::loader::Loader;
use crate::look::{
    self, CELL_HEIGHT, CELL_WIDTH, DIGIT_HEIGHT, EMA_CHANGING, FIELD, Frame, LABEL, Look, Placed, SCORE,
    Sprite, Sprites,
};
use crate::petals::{self, Kind, Petals};
use crate::planar;
use crate::sprites::{
    self as sprite, BANK, Bank, Chain, Chunky, Content, Distances, Indexed, Origin, Placement, SPARE, Shape,
    Shown, Strip, Write, single_colours, visible,
};
use crate::sys::dos::Dos;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::Intuition;
use crate::sys::lowlevel::LowLevel;
use crate::sys::timer::{self, Timer};
use crate::sys::{Ptr, debug, exec, offsets, peek16, peek32};
use crate::unpack::{unpack, unpack_rows};

/// I codici di uscita di AmigaDOS.
const RETURN_OK: i32 = 0;
const RETURN_ERROR: i32 = 10;
const RETURN_FAIL: i32 = 20;

/// La pila che serve, in byte: si chiede con `Stack` prima di lanciare il gioco.
const STACK: u32 = 16 * 1024;

/// I quadri del cambio di stagione: si spegne il dipinto, si cambia, si riaccende.
const FADE_FRAMES: u32 = 12;

/// I posti dei fiori e i fotogrammi di una tavola; la brina sta nella colonna dopo i posti.
const PLACES: usize = 6;
const FRAMES: usize = 6;
const FROST_COLUMN: usize = PLACES;
/// I tipi di fiore che il vento porta via: i sei posti e la brina, l'ultima.
const KINDS: usize = PLACES + 1;
/// Le parole di un piano in una riga dei fiori già a piani per gli sprite.
const BANKED_WORDS: usize = 3;
/// I byte di un fotogramma dei fiori già a piani: quattro piani per riga.
const FRAME_BYTES: usize = SIDE * 4 * BANKED_WORDS * 2;
/// I byte degli estremi delle righe di un fotogramma, dopo i piani nel flusso.
const EXTENT_BYTES: usize = SIDE * 2;
/// Le parole dei posti fissi della lista che i banchi della coppia cambiano in due preparazioni
/// prima di un vertical blank, al più: per ogni posto l'inizio della riga e i tre posti della
/// ricarica. Oltre si riscrivono tutte.
const PAIR_WORDS: usize = 2 * 7 * copper::ENTRIES;

/// I banchi della coppia preparati e non ancora nelle liste: le parole dei posti fissi da
/// riscrivere, o tutte, e dove salteranno i posti.
#[derive(Clone, Copy)]
struct PairWrite {
    words: [(usize, u16); PAIR_WORDS],
    count: usize,
    all: bool,
    lows: [[u16; copper::ENTRIES]; 2],
    ready: bool,
    /// Se le catene sono arrivate tardi: i banchi aspettano che il fascio passi la coppia.
    held: Option<Held>,
    /// L'ultima riga dei banchi nelle liste.
    bottom: u16,
}

/// I banchi di catene arrivate tardi, che si vedono solo dal semiquadro dopo: aspettano che in
/// questo il fascio passi l'ultima riga della coppia, vecchia e nuova.
#[derive(Clone, Copy)]
struct Held {
    /// La parità del semiquadro delle catene.
    parity: u8,
    /// Quando si sono scritte, in tick dell'E-clock.
    at: u32,
    /// L'ultima riga della coppia, vecchia o nuova.
    bottom: u16,
}

impl PairWrite {
    fn push(&mut self, at: usize, word: u16) {
        if let Some(slot) = self.words.get_mut(self.count) {
            *slot = (at, word);
            self.count += 1;
        } else {
            self.all = true;
        }
    }
}

/// La larghezza dello schermo e della riga del dipinto chunky.
const SCREEN: usize = display::WIDTH as usize;
/// Le parole di una riga dello schermo.
const SCREEN_WORDS: usize = SCREEN / 16;

/// Il buffer della decompressione: tutto il buffer sullo schermo, che mentre si dipinge è nero e
/// alla fine si riscrive tutto, e non costa Chip RAM. Tiene la finestra di 64 KB e più della
/// sequenza più lunga ([`unpack_rows`]): il dipinto ci passa spostando la finestra una volta.
const UNPACK_BUFFER: usize = SCREEN * display::HEIGHT as usize * blitter::DEPTH / 8;
const _: () = assert!(UNPACK_BUFFER >= 3 * 65_536);

/// La parte del dipinto in chunky che il gioco rilegge: sotto il pannello di debug, per
/// rimetterlo quando il pannello si spegne. Il resto del dipinto vive solo nei piani.
struct Under;

impl Under {
    const PANEL: usize = 0;
    const SIZE: usize = overlay::WIDTH * overlay::HEIGHT;
}

/// Le immagini del campo: i fiori aperti e in bocciolo di ogni posto, la brina, poi i sei posti e
/// la brina portati via dal vento, nei colori dello sboccio.
const COOKIES: usize = BLOSSOMS + 1 + KINDS;
/// Nel campo e nell'ema i fiori sono aperti o in bocciolo (le anteprime): gli altri fotogrammi,
/// la nascita e la rotazione, sono solo della coppia, sugli sprite.
const FIELD_FRAMES: [Frame; 2] = [Frame::Open, Frame::Bud];
/// I fotogrammi già a piani di una stagione: tutti quelli di tutti i posti.
const FLOWER_FRAMES: usize = PLACES * FRAMES;
/// Dopo quanto, dal vertical blank, un giro che dovrebbe disegnare passa il fotogramma al giro
/// dopo, in millesimi di secondo: sul 68030 di solito i tick finiscono entro 3 ms, e quando
/// atterra una coppia ne prendono da 8 a 11.
const DEFER_AFTER_MS: u32 = 6;
/// La priorità del task durante la partita: una più di input.device.
const GAME_PRIORITY: i8 = 21;
/// Fin dove un giro che disegna, dopo i tick, sta di solito nel semiquadro, in millesimi di
/// secondo: sul 68030 sono circa 7.
const DRAW_FITS_MS: u32 = 12;
const BLOSSOMS: usize = PLACES * FIELD_FRAMES.len();
/// Le cifre del punteggio.
const DIGITS: usize = 10;

/// In Chip RAM, per il blitter, a piani interleaved: il dipinto sotto il campo e sotto le parti
/// dell'ema che cambiano, poi le immagini del campo con le loro maschere, poi i quadrati di
/// atterraggio: la maschera e il colore pieno di ogni posto ([`Square`]).
struct Planar;

impl Planar {
    const FIELD: usize = 0;
    const FIELD_ROW: usize = field::WIDTH / 8;
    const EMA: usize = Self::FIELD + Self::FIELD_ROW * blitter::DEPTH * field::HEIGHT;
    const EMA_ROW: usize = EMA_WIDTH / 8;
    const COOKIES: usize = Self::EMA + Self::EMA_ROW * blitter::DEPTH * EMA_ROWS;
    const COOKIE: usize = 2 * Cookie::bytes(CELL_WORDS, SIDE);
    const MASKS: usize = Self::COOKIES + COOKIES * Self::COOKIE;
    const SOLIDS: usize = Self::MASKS + Square::MASK_BYTES;
    const SIZE: usize = Self::SOLIDS + PLACES * Square::SOLID_BYTES;
}

/// I blocchi in Chip RAM per il blitter: il dipinto a piani e le immagini del campo ([`Planar`]),
/// le immagini delle cifre; e la misura di una cifra, in parole e righe: tutte larghe come la
/// cella più larga, con una parola in più per lo spostamento.
fn chip_blocks() -> ((usize, usize), (Option<Block>, Option<Block>)) {
    let glyph = Metrics::parse(assets::metrics()).map_or((1, 1), |metrics| {
        (usize::from(metrics.cell.0).div_ceil(16) + 1, usize::from(metrics.cell.1))
    });
    let chip = (
        Block::new(Planar::SIZE, exec::MEMF_CHIP),
        Block::new(DIGITS * 2 * Cookie::bytes(glyph.0, glyph.1), exec::MEMF_CHIP),
    );
    (glyph, chip)
}

/// L'immagine del campo di uno sprite, se c'è.
const fn cookie_index(sprite: Sprite) -> Option<usize> {
    match sprite {
        // Un altro fotogramma nel campo non c'è: se ci fosse, il fiore aperto.
        Sprite::Blossom { place, frame } => {
            Some(place as usize % PLACES * FIELD_FRAMES.len() + matches!(frame, Frame::Bud) as usize)
        }
        Sprite::Frost => Some(BLOSSOMS),
        Sprite::Blown { place: Some(place) } => Some(BLOSSOMS + 1 + place as usize % PLACES),
        Sprite::Blown { place: None } => Some(BLOSSOMS + 1 + PLACES),
        Sprite::Outline { .. } => None,
    }
}

/// L'immagine nel campo di uno sprite, se c'è: dai fiori `cookies` o dai quadrati `squares`.
fn field_image(sprite: Sprite, cookies: &[Cookie; COOKIES], squares: &[Square; PLACES]) -> Option<Image> {
    match sprite {
        Sprite::Outline { place } => Some(Image::Square(squares[usize::from(place) % PLACES])),
        sprite => cookie_index(sprite).map(|index| Image::Cookie(cookies[index])),
    }
}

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

/// Un blocco di memoria nostra, liberato alla fine.
struct Block {
    memory: *mut u8,
    size: u32,
}

impl Block {
    fn new(size: usize, flags: u32) -> Option<Self> {
        let size = u32::try_from(size).ok()?;
        let memory = exec::alloc_mem(size, flags | exec::MEMF_CLEAR);
        (!memory.is_null()).then_some(Self { memory, size })
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: memoria nostra, lunga `size`, finché il blocco vive.
        unsafe { core::slice::from_raw_parts_mut(self.memory, self.size as usize) }
    }

    fn read(&self) -> &[u8] {
        // SAFETY: come in `bytes`.
        unsafe { core::slice::from_raw_parts(self.memory, self.size as usize) }
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: allocato da `new` con questa misura.
        unsafe { exec::free_mem(self.memory, self.size) };
    }
}

/// I piani di una BitMap di 640 × 512 a 6 piani, per scriverci con la CPU.
struct Planes {
    planes: [*mut u8; display::DEPTH as usize],
    bytes_per_row: usize,
}

impl Planes {
    /// # Safety
    ///
    /// `bit_map` è una BitMap a 6 piani.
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

    /// Converte a piani e scrive `words` parole per riga dal pixel `x` (su una parola) e dalla riga
    /// `y`, per `rows` righe: i pixel chunky da `pixels`, con righe lunghe `stride`.
    fn write(&self, pixels: &[u8], stride: usize, (x, y): (usize, usize), words: usize, rows: usize) {
        for row in 0..rows {
            let line = (y + row) * self.bytes_per_row + x / 8;
            let Some(source) = pixels.get(row * stride..row * stride + 16 * words) else {
                continue;
            };
            #[allow(clippy::cast_ptr_alignment, reason = "le righe dei piani cominciano su una parola")]
            let planes = core::array::from_fn(|plane| self.planes[plane].wrapping_add(line).cast::<u16>());
            // SAFETY: il rettangolo sta dentro la BitMap (prove del layout), che non è sullo
            // schermo o non cambia mentre si legge.
            unsafe { planar::row6(source, &planes) };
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
        let outside = sprites.iter().filter(|placed| placed.x >= FIELD.right());
        for (slot, placed) in previews.iter_mut().zip(outside) {
            *slot = Some(*placed);
        }
        Self { previews, score }
    }

    /// Solo quello che si vede nella parte `part` dell'ema ([`EMA_PARTS`]).
    const fn part(self, part: usize) -> Self {
        if part == 0 { Self { score: 0, ..self } } else { Self { previews: [None; 4], ..self } }
    }
}

/// Tutto quello da cui viene l'ema: il punteggio e i fiori delle due prossime coppie, per posto.
/// Sull'A1200 di serie rifare l'ema e confrontarla costava 0,8 ms a disegno, e cambia solo a ogni
/// coppia nuova e a ogni punto.
type EmaKey = (u32, [Option<(u8, u8)>; 2]);

/// Le due parti dell'ema che cambiano, in righe dello schermo: le nicchie con le anteprime, che
/// cambiano a ogni coppia nuova, e la carta con il punteggio. Si rifanno una alla volta.
const EMA_PARTS: [(i16, i16); 2] = [(EMA_CHANGING.y, LABEL.y), (LABEL.y, EMA_CHANGING.bottom())];

/// Un fiore della coppia com'è disegnato nella sua immagine: il posto e il fotogramma.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Flower {
    place: u8,
    frame: Frame,
}

/// Le parti dell'ema che cambiano, in chunky.
#[allow(clippy::cast_sign_loss, reason = "misure positive (prove del layout)")]
const EMA_WIDTH: usize = EMA_CHANGING.width as usize;
#[allow(clippy::cast_sign_loss, reason = "misure positive (prove del layout)")]
const EMA_ROWS: usize = EMA_CHANGING.height as usize;

/// Il campo in memoria nostra: che cosa c'è in ogni sua cella, e che cosa c'è in ogni cella di
/// ciascun buffer, per rifare col blitter solo le celle cambiate. Poi gli
/// sprite dell'hardware: i fiori della stagione colore per colore, le immagini e le catene.
struct Canvas {
    /// Le immagini del campo in Chip RAM ([`COOKIES`]), i quadrati di atterraggio di ogni posto, e
    /// le immagini delle cifre.
    cookies: [Cookie; COOKIES],
    squares: [Square; PLACES],
    digit_cookies: [Cookie; DIGITS],
    /// Il pannello di debug in chunky, e i buffer che non lo mostrano ancora com'è.
    debug_pixels: [u8; overlay::WIDTH * overlay::HEIGHT],
    debug_stale: [bool; 2],
    composed: [Option<Stack>; field::CELLS],
    /// Gli sprite e le celle del fotogramma che si disegna, tenuti qui per non copiarli.
    frame_sprites: Sprites,
    frame_stacks: [Stack; field::CELLS],
    /// Che cosa c'è in `frame_stacks`, per rifare solo le pile che cambiano.
    cells: field::Cells,
    /// Se `composed` è già come `frame_stacks`, e le celle che possono non esserlo.
    settled: bool,
    unsettled: [bool; field::CELLS],
    /// Per ogni buffer, se le sue celle sono già quelle di `composed`, e quelle che possono non
    /// esserlo: le sole da guardare finché il buffer non va ridipinto tutto.
    synced: [bool; 2],
    stale: [[bool; field::CELLS]; 2],
    drawn: Buffers<Stack, { field::CELLS }>,
    ema: Buffers<Ema, { EMA_PARTS.len() }>,
    /// Da che cosa viene l'ema dell'ultimo disegno ([`EmaKey`]), e per ogni buffer se ce l'ha già.
    ema_from: Option<EmaKey>,
    ema_synced: [bool; 2],
    /// I fiori di tutti i fotogrammi, con i colori spostati di uno ([`Indexed`]).
    /// La larghezza della tavola dei fiori chunky, per prendere i fotogrammi di un posto.
    stride: usize,
    /// Quanti pixel usa ogni colore nei fotogrammi di ogni posto, e nei fiori aperti e nella brina.
    usage: [[u32; 64]; PLACES],
    open_usage: [[u32; 64]; KINDS],
    /// I colori fissi spostati di uno, come in [`Indexed`], e le loro distanze.
    shifted: [Rgb; 64],
    distances: Distances,
    /// I toni chiaro, del corpo e d'ombra di ogni tipo, come colori fissi.
    tones: [[u8; 3]; KINDS],
    /// Il banco della coppia, e per quali posti.
    bank: Bank,
    bank_for: Option<(u8, u8)>,
    /// I banchi di ogni coppia di posti diversi, scelti una volta al cambio di stagione
    /// ([`World::capture`]): sul 68020 sceglierne uno costava qualche millisecondo a ogni coppia
    /// nuova, nel giro che disegna.
    banks: [Bank; PLACES * PLACES],
    /// I due fiori della coppia, il perno e il satellite, ognuno in due sprite uniti larghi 64
    /// e con la sua posizione: girare e scivolare cambiano solo le parole di controllo.
    flowers: [Option<(Flower, bool)>; 2],
    /// Il fotogramma già a piani di ogni fiore della coppia in `frames`, se non è nel banco fuso.
    flower_frames: [Option<usize>; 2],
    /// Le immagini dei fiori nel banco fuso.
    flower_strips: [Strip<4, SIDE>; 2],
    /// Quante volte la coppia ha preso un fotogramma già a piani, per le misure.
    unpacked: u32,
    /// Gli estremi delle righe dei fotogrammi dei due fiori, dal flusso del fotogramma.
    extents: [[[u8; 2]; SIDE]; 2],
    /// I banchi della coppia lungo lo schermo per il prossimo semiquadro, quelli già nel programma
    /// e nei blocchi (se `committed` è vero) e dove sono, e cosa resta da scrivere nelle liste.
    plan: copper::Plan,
    written: copper::Plan,
    committed: bool,
    placed: copper::Placed,
    pending: PairWrite,
    /// Tutti i fotogrammi già a piani della stagione, nei banchi dei fiori, con gli estremi delle
    /// righe, decompressi una volta al cambio di stagione ([`Canvas::unpack_frames`]): la coppia
    /// li copia. Decomprimerli quando servivano prendeva un terzo della CPU dell'A1200 di serie.
    frames: [Strip<4, SIDE>; FLOWER_FRAMES],
    frame_extents: [[[u8; 2]; SIDE]; FLOWER_FRAMES],
    /// Le immagini degli sprite: un numero nuovo per ogni immagine nuova, e quelli della coppia.
    /// Che cosa c'è in Chip RAM per ogni canale, e che cosa scriverci.
    images: u32,
    flower_images: [u32; 2],
    shown: [Shown; CHANNELS],
    writes: [Write; CHANNELS],
    petal_chunky: Chunky<64, { petals::STRIP_LINES }>,
    petal_strip: Strip<4, { petals::STRIP_LINES }>,
    petal_segments: [Option<petals::Segment>; petals::SEGMENTS],
    /// La tavola dei colori dello sboccio: da colore fisso a colore riservato.
    bloom_map: [u8; 256],
    /// La luce del lampo e il tono medio del velo sotto il campo.
    light: Rgb,
    veil: Rgb,
    chains: Chains,
}

/// Un Canvas in memoria allocata: troppo grande per la pila.
struct CanvasMemory(*mut Canvas);

/// Il fotogramma `flower` già a piani, nei posti del banco del fiore ([`Banks`]), in `strip`, e
/// gli estremi delle sue righe in `extents`; vuoto se manca.
fn unpack_flower(
    (place, row): (usize, usize),
    banks: Option<&Banks>,
    strip: &mut Strip<4, SIDE>,
    extents: &mut [[u8; 2]; SIDE],
) {
    let mut bytes = [0_u8; FRAME_BYTES + EXTENT_BYTES];
    let packed = banks.and_then(|banks| banks.packed(place, row));
    if packed.and_then(|packed| unpack(packed, &mut bytes)).is_none() {
        bytes[FRAME_BYTES..].fill(0);
    }
    for (extent, pair) in extents.iter_mut().zip(bytes[FRAME_BYTES..].as_chunks::<2>().0) {
        *extent = *pair;
    }
    strip.height = SIDE;
    for (line, row) in strip.lines.iter_mut().zip(bytes.as_chunks::<{ 4 * BANKED_WORDS * 2 }>().0) {
        for (plane, words) in line.iter_mut().zip(row.as_chunks::<{ BANKED_WORDS * 2 }>().0) {
            for (word, pair) in plane.iter_mut().zip(words.as_chunks::<2>().0) {
                *word = u16::from_be_bytes(*pair);
            }
            plane[BANKED_WORDS..].fill(0);
        }
    }
}

impl Canvas {
    /// L'immagine del fiore `index` della coppia, il perno o il satellite, rifatta solo quando
    /// cambiano il posto, il fotogramma o il banco: quello del fiore, copiato dai fiori già a
    /// piani, o se `merged` quello fuso della coppia.
    fn flower_image(&mut self, index: usize, flower: Flower, merged: bool, sheet: &[u8]) {
        if self.flowers[index] == Some((flower, merged)) {
            return;
        }
        if merged {
            // Il banco fuso: solo in un semiquadro con una riga senza punto, di rado.
            let indexed = self.indexed(sheet, flower);
            self.flower_strips[index].flower(&indexed, &self.bank);
            self.flower_frames[index] = None;
        } else {
            // Il fotogramma resta dov'è: copiarlo passava da `memcpy` a ogni fotogramma nuovo.
            let frame = usize::from(flower.place) % PLACES * FRAMES + frame_row(flower.frame);
            self.unpacked += 1;
            self.flower_frames[index] = Some(frame);
            self.extents[index] = self.frame_extents[frame];
        }
        self.flowers[index] = Some((flower, merged));
        self.images = self.images.wrapping_add(1);
        self.flower_images[index] = self.images;
    }

    /// Decomprime tutti i fotogrammi già a piani della stagione, da `banks`.
    fn unpack_frames(&mut self, banks: Option<&Banks>) {
        for (index, (strip, extents)) in self.frames.iter_mut().zip(&mut self.frame_extents).enumerate() {
            unpack_flower((index / FRAMES, index % FRAMES), banks, strip, extents);
        }
    }
}

impl Canvas {
    /// Il fotogramma `flower` della tavola chunky `sheet`, con i colori spostati di uno.
    fn indexed(&self, sheet: &[u8], flower: Flower) -> Indexed {
        let (column, row) = (usize::from(flower.place) % PLACES, frame_row(flower.frame));
        Indexed::of(sheet.get(row * SIDE * self.stride + column * SIDE..).unwrap_or(&[]), self.stride)
    }
}

/// Scrive `value` in ogni elemento di `array`, uno alla volta: un array scritto intero passa
/// prima dalla pila, e quelli delle celle sono di qualche KB.
///
/// # Safety
///
/// `array` deve essere valido per la scrittura.
unsafe fn fill<T: Copy, const N: usize>(array: *mut [T; N], value: T) {
    for index in 0..N {
        // SAFETY: dentro l'array, valido per la scrittura per il chiamante.
        unsafe { array.cast::<T>().add(index).write(value) };
    }
}

impl CanvasMemory {
    #[allow(clippy::cast_possible_truncation, reason = "qualche centinaio di KB")]
    const SIZE: u32 = core::mem::size_of::<Canvas>() as u32;

    #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
    fn new() -> Option<Self> {
        let memory = exec::alloc_mem(Self::SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<Canvas>();
        if memory.is_null() {
            return None;
        }
        // SAFETY: memoria nostra, azzerata: gli zeri vanno bene, il resto si scrive qui.
        unsafe {
            fill(core::ptr::addr_of_mut!((*memory).composed), None);
            core::ptr::addr_of_mut!((*memory).frame_sprites).write(Sprites::new());
            fill(core::ptr::addr_of_mut!((*memory).frame_stacks), Stack::EMPTY);
            core::ptr::addr_of_mut!((*memory).cells).write(field::Cells::NEW);
            core::ptr::addr_of_mut!((*memory).drawn).write(Buffers::UNKNOWN);
            core::ptr::addr_of_mut!((*memory).ema).write(Buffers::UNKNOWN);
            core::ptr::addr_of_mut!((*memory).ema_from).write(None);
            core::ptr::addr_of_mut!((*memory).bank_for).write(None);
            core::ptr::addr_of_mut!((*memory).flower_frames).write([None; 2]);
            core::ptr::addr_of_mut!((*memory).flowers).write([None; 2]);
            core::ptr::addr_of_mut!((*memory).plan).write(copper::Plan::EMPTY);
            core::ptr::addr_of_mut!((*memory).written).write(copper::Plan::EMPTY);
            core::ptr::addr_of_mut!((*memory).committed).write(false);
            core::ptr::addr_of_mut!((*memory).pending).write(PairWrite {
                words: [(0, 0); PAIR_WORDS],
                count: 0,
                all: false,
                lows: [[0; copper::ENTRIES]; 2],
                ready: false,
                held: None,
                bottom: 0,
            });
            core::ptr::addr_of_mut!((*memory).placed)
                .write(copper::Placed { blocks: [(0, 0); copper::ENTRIES], late: 0 });
            core::ptr::addr_of_mut!((*memory).shown).write([Shown::NEW; CHANNELS]);
            core::ptr::addr_of_mut!((*memory).writes).write([Write::Keep; CHANNELS]);
            core::ptr::addr_of_mut!((*memory).petal_segments).write([const { None }; petals::SEGMENTS]);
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
    /// Si spegne: i quadri passati.
    Out(u32),
    /// Spento e cambiato: i buffer da ridisegnare interi prima di riaccendere.
    Dark(u32),
    /// Si riaccende.
    In(u32),
}

/// Tutti i colori dello schermo, come li vuole il gioco, prima della dissolvenza.
struct Colours {
    /// I 24 fissi, e lo sboccio.
    screen: [Rgb; 32],
    /// I banchi degli sprite, 224–255.
    sprites: [Rgb; copper::SPRITE_COUNT],
    /// I banchi dei fiori, 64–175, uno per fiore della stagione.
    flowers: [Rgb; copper::FLOWER_COUNT],
    /// Quanto è acceso tutto, in sedicesimi.
    level: u32,
    /// Il programma del copper, con i valori dei colori.
    program: Program,
    palette: Palette,
    /// Da riscrivere nella `UCopList` e nella palette prima del prossimo cambio di buffer.
    dirty: bool,
    /// Cambiati solo i colori che carica il copper, lo sboccio e gli sprite: basta riscrivere
    /// quelli nel programma e la lista, senza ricalcolare il resto né ricaricare la palette.
    copper: bool,
    /// Quante volte caricare ancora la palette di sistema: due, perché con la ROM AROS
    /// `LoadRGB32` cambia solo la lista del copper del buffer sullo schermo.
    loads: u8,
}

impl Colours {
    /// Tutto nero, a piena luce, da caricare. Una costante, che si copia dai dati nel World:
    /// costruita sulla pila, con i suoi 10 KB, la riempiva quasi tutta.
    const NEW: Self = Self {
        screen: [[0; 3]; 32],
        sprites: [[0; 3]; copper::SPRITE_COUNT],
        flowers: [[0; 3]; copper::FLOWER_COUNT],
        level: 16,
        program: Program::EMPTY,
        palette: Palette::new(),
        dirty: true,
        copper: false,
        loads: 2,
    };

    /// Nel programma i colori che carica solo il copper: lo sboccio, i banchi degli sprite e, se
    /// `flowers`, quelli dei fiori.
    fn copper_colours(&mut self, flowers: bool) {
        for index in copper::BLOOM_FIRST..copper::BLOOM_FIRST + copper::BLOOM_COUNT {
            self.program.set(Colour::Screen(index), dim(self.screen[index], self.level));
        }
        for (offset, rgb) in self.sprites.iter().enumerate() {
            self.program.set(Colour::Screen(copper::SPRITE_FIRST + offset), dim(*rgb, self.level));
        }
        // I banchi dei fiori cambiano solo con il dipinto e la luce, che riscrivono tutta la lista.
        for (offset, rgb) in self.flowers.iter().enumerate().filter(|_| flowers) {
            self.program.set(Colour::Screen(copper::FLOWER_FIRST + offset), dim(*rgb, self.level));
        }
    }
}

/// Un fiore della coppia come si vede: l'angolo nel campo, le righe dell'immagine, il mezzo
/// pixel, il tipo e il fotogramma.
type Seen = ((i16, i16), core::ops::Range<usize>, bool, u8, Frame);

/// Come la coppia ha preso i colori, in semiquadri preparati, e quante coppie hanno avuto il banco
/// fuso: il ripiego, l'unico momento in cui si scelgono colori durante la partita.
#[derive(Clone, Copy, Debug, Default)]
struct Merges {
    /// Coppie di due tipi diversi, a cui si è scelto il banco fuso.
    pairs: u32,
    /// Semiquadri con la coppia.
    fields: u32,
    /// Semiquadri con due banchi, e quelli con un cambio a metà riga.
    split: u32,
    mid_line: u32,
    /// Semiquadri con il banco fuso, perché in una riga due fiori diversi non lasciavano un punto.
    merged: u32,
    /// Semiquadri in cui serviva il banco fuso ma i suoi colori non erano ancora arrivati: la riga
    /// senza punto resta al fiore di sinistra.
    early: u32,
    /// Le righe senza un punto, in tutto.
    blind: u32,
    /// Semiquadri in cui per il conto del tempo il copper fa tardi almeno un cambio, e i cambi.
    late_fields: u32,
    late: u32,
    /// I cambi nei blocchi, in tutto e al più in un semiquadro.
    blocks: u32,
    most: u32,
}

/// I numeri dei semiquadri, per la misura della velocità.
#[derive(Default)]
struct Stats {
    /// Il caricamento dell'ultimo dipinto: decompressione e conversione a piani insieme, poi la
    /// copia nell'altro buffer, in µs.
    unpack: u32,
    c2p: u32,
    /// Le istruzioni della UCopList diverse dal programma.
    copper_wrong: u32,
    /// Le misure per momento della partita: calma, sboccio, petali, cambio di stagione.
    moments: [Moment; 4],
}

/// Le misure di un momento della partita, giro per giro del ciclo.
#[derive(Clone, Copy, Default)]
struct Moment {
    /// I giri del ciclo: uno per semiquadro, se nessuno si salta.
    fields: u32,
    /// I semiquadri passati senza un giro.
    skipped: u32,
    /// I semiquadri in cui gli sprite sono arrivati in Chip RAM dopo la riga finta.
    late: u32,
    /// Le catene preparate per la parità sbagliata, rifatte di corsa.
    reprepared: u32,
    /// Il lavoro di un giro, dopo il vertical blank; poi le sue parti, in µs.
    work: Part,
    ticks: Part,
    draw: Part,
    colours: Part,
    sprites: Part,
    /// L'attesa dei blit del fotogramma, prima del cambio di buffer.
    blits: Part,
}

/// I momenti della partita, per le misure.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moments {
    /// La coppia cade: nessuno sboccio, nessun petalo, il dipinto fermo.
    Calm = 0,
    /// Un gruppo sboccia, o i fiori cadono dopo.
    Bloom = 1,
    /// Volano i petali.
    Petals = 2,
    /// Il dipinto si spegne, cambia o si accende.
    Change = 3,
}

impl Moments {
    /// Il nome per il pannello di debug.
    const fn name(self) -> &'static [u8] {
        match self {
            Self::Calm => b"CALM",
            Self::Bloom => b"BLOOM",
            Self::Petals => b"PETALS",
            Self::Change => b"CHANGE",
        }
    }
}

/// Il tempo di una parte del lavoro, in µs.
#[derive(Clone, Copy, Default)]
struct Part {
    total: u32,
    max: u32,
    count: u32,
}

impl Part {
    fn average(&self) -> u32 {
        self.total / self.count.max(1)
    }
}

impl Part {
    fn add(&mut self, micros: u32) {
        self.total = self.total.saturating_add(micros);
        self.max = self.max.max(micros);
        self.count += 1;
    }
}

/// Tutto il gioco, in memoria nostra: la pila del CLI resta piccola.
struct World {
    gfx: Graphics,
    timer: Option<Timer>,
    game: Game,
    look: Look,
    pace: Pace,
    frames: Frames,
    controls: Controls,
    start: Season,
    shown: usize,
    target: usize,
    fade: Fade,
    redraw: [bool; 2],
    colours: Colours,
    /// Del dipinto in chunky resta solo la parte che il gioco rilegge ([`Under`]). Poi la
    /// tavola dei fiori e quella delle cifre, in chunky; il dipinto sotto il campo e l'ema e le
    /// immagini del campo, a piani in Chip RAM ([`Planar`]); le immagini delle cifre, anche loro
    /// in Chip RAM, con la loro misura in parole e righe.
    under: Block,
    planar: Block,
    glyphs: Block,
    glyph: (usize, usize),
    sheet: Block,
    digits: Block,
    /// Le stagioni dal disco, una alla volta, con i colori del dipinto a schermo.
    loader: Loader,
    /// Vero se una stagione non si è potuta leggere: il gioco finisce.
    unreadable: bool,
    canvas: CanvasMemory,
    stats: Stats,
    demo: Option<Demo>,
    /// Cresce a ogni raffica e a ogni onda che comincia nel core.
    gusts: u32,
    bloom: Option<BloomRun>,
    bloom_shown: [Rgb; bloom::COUNT],
    petals: Petals,
    /// I semiquadri in cui il banco fuso della coppia e i petali aspettano che i loro colori nuovi
    /// arrivino.
    merged_wait: u8,
    petal_wait: u8,
    /// Quante volte la coppia prende i colori in ogni modo, per le misure.
    merges: Merges,
    /// Il semiquadro per cui sono pronte le catene.
    prepared: Option<u8>,
    field_count: u32,
    /// Vero se il giro prima ha rimandato il disegno ([`World::draw_now`]).
    deferred: bool,
    /// Quanto dura di solito un giro che disegna, dopo i tick del core, in tick dell'EClock: una
    /// media.
    draw_rest: Option<u32>,
    /// `BLTPRI` acceso per la coda dei blit (riga di comando `NASTY`).
    nasty: bool,
    /// Il livello di debug, e l'inizio del giro prima, in tick dell'EClock.
    debug: Overlay,
    previous_begin: u32,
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
    ready: bool,
    start: [Rgb; bloom::COUNT],
    kinds: [u8; field::CELLS],
    counts: [u8; KINDS],
    /// A che punto è la preparazione, un passo per fotogramma.
    step: Step,
    petals_done: bool,
}

/// I passi della preparazione dello sboccio.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Si contano i fiori portati via, per tipo.
    Scan,
    /// Si scelgono i colori e la mappa dello sboccio.
    Map,
    /// Le immagini dei fiori portati via, dal tipo dato in poi.
    Images(u8),
}

impl BloomRun {
    const fn new(gust: u32, total: u16, chain: u8) -> Self {
        Self {
            gust,
            ticks: 0,
            total,
            ready_at: 0,
            chain,
            ready: false,
            start: [[0; 3]; bloom::COUNT],
            kinds: [0; field::CELLS],
            counts: [0; KINDS],
            step: Step::Scan,
            petals_done: false,
        }
    }

    /// Il tempo dello sboccio da quando è pronto, e quanto dura da lì.
    fn timeline(&self) -> (u16, u16) {
        (self.ticks.saturating_sub(self.ready_at), self.total.saturating_sub(self.ready_at).max(1))
    }
}

/// Le celle ricomposte al più in un quadro, oltre al ridisegno intero del cambio di dipinto.
const CELLS_PER_FRAME: usize = 6;

/// La dimostrazione: la partita di riferimento, con i suoi pulsanti tick per tick.
struct Demo {
    buttons: u32,
    ticks: u32,
    fingerprint: Fingerprint,
}

#[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
/// La cache dei dati del 68030: accesa con `None`, e i bit di prima; rimessa com'era con quei
/// bit. AROS la lascia spenta, e senza ogni variabile sulla pila costa un accesso alla Fast RAM.
/// Sul 68020 non c'è, e la chiamata non fa niente.
fn data_cache(before: Option<u32>) -> u32 {
    let bits = exec::CACRF_ENABLE_D | exec::CACRF_DBE;
    exec::cache_control(before.unwrap_or(bits), bits)
}

/// La Chip RAM libera e il blocco più grande, sulla console dell'emulatore.
fn memory_report(format: &'static [u8]) {
    debug::print(
        format,
        &[exec::avail_mem(exec::MEMF_CHIP), exec::avail_mem(exec::MEMF_CHIP | exec::MEMF_LARGEST)],
    );
}

fn run(task: Ptr, arguments: Arguments) -> i32 {
    let demo = arguments.demo;
    let libraries = Libraries::open();
    let dos = (!libraries.dos.is_null()).then_some(Dos(libraries.dos));
    let say = |text: &[u8]| dos.iter().for_each(|dos| dos.put_str(text));
    if libraries.graphics.is_null() || libraries.intuition.is_null() {
        say(b"HiraHira needs AmigaOS 3.0 or later.\n\0");
        return RETURN_FAIL;
    }
    // SAFETY: il nostro task.
    if !unsafe { stack::enough(task) } {
        say(b"HiraHira needs a bigger stack: Stack 16384\n\0");
        return RETURN_FAIL;
    }
    memory_report(b"chip free at start %ld, largest %ld\n\0");
    let gfx = Graphics(libraries.graphics);
    let intuition = Intuition(libraries.intuition);
    let joystick = (!libraries.lowlevel.is_null()).then_some(LowLevel(libraries.lowlevel));
    let mut timer_device = TimerDevice { request: [0; offsets::TIME_REQUEST_SIZE / 4], open: false };
    let timer = timer_device.open();
    let Some(Ok(loader)) = dos.map(Loader::open) else {
        say(b"HiraHira cannot open HiraHira.dat next to it.\n\0");
        return RETURN_FAIL;
    };

    let size = u32::try_from(core::mem::size_of::<World>()).unwrap_or(u32::MAX);
    #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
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
    let blocks = (
        Block::new(Under::SIZE, exec::MEMF_PUBLIC),
        Block::new(64 * 1024 + 4096, exec::MEMF_PUBLIC),
        Block::new(16 * 1024, exec::MEMF_PUBLIC),
    );
    let (glyph, chip) = chip_blocks();
    let cache = data_cache(None);
    let result = match (Game::new(Rules::default(), seed), canvas, blocks, chip) {
        (Ok(game), Some(canvas), (Some(under), Some(sheet), Some(digits)), (Some(planar), Some(glyphs))) => {
            let shown = look::painting(start);
            let world = World {
                gfx,
                timer,
                game,
                look: Look::new(),
                pace: Pace::default(),
                frames: Frames::default(),
                controls: Controls::default(),
                start,
                shown,
                target: shown,
                fade: Fade::Still,
                redraw: [true; 2],
                colours: Colours::NEW,
                under,
                planar,
                glyphs,
                glyph,
                sheet,
                digits,
                loader,
                unreadable: false,
                canvas,
                stats: Stats::default(),
                demo: demo.then(|| Demo { buttons: BUTTONS_SEED, ticks: 0, fingerprint: Fingerprint::new() }),
                gusts: 0,
                bloom: None,
                bloom_shown: [[0; 3]; bloom::COUNT],
                petals: Petals::NEW,
                merged_wait: 0,
                merges: Merges::default(),
                petal_wait: 0,
                prepared: None,
                field_count: 0,
                deferred: false,
                draw_rest: None,
                nasty: arguments.nasty,
                debug: Overlay::NEW,
                previous_begin: 0,
            };
            // SAFETY: memoria nostra, grande quanto un World.
            unsafe { memory.write(world) };
            // SAFETY: appena scritto.
            let world = unsafe { &mut *memory };
            let result = world.play(intuition, joystick, &say);
            // SAFETY: si chiude tutto prima di liberare la memoria.
            unsafe { core::ptr::drop_in_place(memory) };
            result
        }
        (Err(_), _, _, _) => RETURN_FAIL,
        _ => {
            say(b"HiraHira is out of memory.\n\0");
            RETURN_FAIL
        }
    };
    data_cache(Some(cache));
    // SAFETY: allocata qui sopra con questa misura.
    unsafe { exec::free_mem(memory.cast(), size) };
    drop(timer_device);
    result
}

/// Quanta pila usa il gioco: la parte libera si segna all'inizio, e alla fine si cerca il segno
/// più in basso che è stato scritto.
mod stack {
    use super::STACK;
    use crate::sys::{Ptr, offsets, peek32};

    const MARK: u8 = 0x5A;
    const GUARD: usize = 64;
    /// Quanto si lascia sotto la funzione che segna: la sua cornice e quelle che chiama.
    const MARGIN: usize = 2048;

    /// Segna la pila libera sotto quella in uso, lasciando un margine.
    ///
    /// # Safety
    ///
    /// `task` è il task che chiama.
    pub unsafe fn paint(task: Ptr) {
        let here = 0_u8;
        let here = core::ptr::addr_of!(here) as usize;
        // SAFETY: tra il fondo della pila e qui sotto non c'è niente di vivo.
        unsafe {
            let lower = peek32(task, offsets::TASK_SP_LOWER) as usize;
            let upper = peek32(task, offsets::TASK_SP_UPPER) as usize;
            // Solo se la pila è proprio quella del task: da una shell il comando può averne un'altra.
            if !(lower + GUARD + MARGIN..upper).contains(&here) {
                return;
            }
            // I primi byte in fondo restano al sistema, che ci può tenere un segno suo.
            for at in lower + GUARD..here - MARGIN {
                (at as *mut u8).write_volatile(MARK);
            }
        }
    }

    /// Vero se la pila del task `task` è lunga almeno [`STACK`]; allora la segna, per
    /// [`used`].
    ///
    /// # Safety
    ///
    /// `task` è il task che chiama.
    pub unsafe fn enough(task: Ptr) -> bool {
        // SAFETY: il task che chiama: i limiti della pila.
        let stack = unsafe {
            peek32(task, offsets::TASK_SP_UPPER).wrapping_sub(peek32(task, offsets::TASK_SP_LOWER))
        };
        if stack < STACK - 64 {
            return false;
        }
        // SAFETY: il task che chiama, come promette chi chiama.
        unsafe { paint(task) };
        true
    }

    /// I byte di pila usati, dalla cima.
    ///
    /// # Safety
    ///
    /// `task` è il task che chiama, con la pila segnata da [`paint`].
    pub unsafe fn used(task: Ptr) -> u32 {
        // SAFETY: la pila del task, dal fondo alla cima.
        unsafe {
            let lower = peek32(task, offsets::TASK_SP_LOWER) as usize;
            let upper = peek32(task, offsets::TASK_SP_UPPER) as usize;
            let first =
                (lower + GUARD..upper).find(|&at| (at as *const u8).read_volatile() != MARK).unwrap_or(upper);
            u32::try_from(upper - first).unwrap_or(u32::MAX)
        }
    }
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

/// Le tavole della stagione, pronte da comporre.
struct Art<'a> {
    sheet: &'a [u8],
    stride: usize,
    map: &'a [u8; 256],
    tones: &'a [[u8; 3]; KINDS],
}

impl Art<'_> {
    fn cell(&self, column: usize, row: usize) -> &[u8] {
        self.sheet.get(row * SIDE * self.stride + column * SIDE..).unwrap_or(&[])
    }
}

impl field::Art for Art<'_> {
    fn tile(&self, sprite: Sprite) -> Option<Tile<'_>> {
        let (pixels, map) = match sprite {
            Sprite::Blossom { place, frame } => {
                (self.cell(usize::from(place) % PLACES, frame_row(frame)), None)
            }
            Sprite::Frost => (self.cell(FROST_COLUMN, frame_row(Frame::Bud)), None),
            Sprite::Blown { place: Some(place) } => {
                (self.cell(usize::from(place) % PLACES, 0), Some(self.map))
            }
            Sprite::Blown { place: None } => (self.cell(FROST_COLUMN, frame_row(Frame::Bud)), Some(self.map)),
            Sprite::Outline { place } => {
                return Some(Tile::Outline(self.tones[usize::from(place) % PLACES][0]));
            }
        };
        Some(Tile::Pixels { pixels, stride: self.stride, map })
    }
}

/// La luminosità di un colore, come la vede l'occhio, per ordinare i toni.
fn luma(rgb: Rgb) -> u32 {
    2 * u32::from(rgb[0]) + 5 * u32::from(rgb[1]) + u32::from(rgb[2])
}

/// Il tono chiaro, del corpo e d'ombra dei pixel contati in `usage`, colori spostati di uno: tra
/// i colori usati da almeno il 3 % dei pixel, il più chiaro, il più usato e il più scuro. Come
/// colori fissi.
fn tones_of(usage: &[u32; 64], shifted: &[Rgb; 64]) -> [u8; 3] {
    let total: u32 = usage[1..].iter().sum();
    let used = (1..64).filter(|&colour| usage[colour] > 0 && usage[colour] * 100 >= total * 3);
    let light = used.clone().max_by_key(|&colour| luma(shifted[colour])).unwrap_or(1);
    let body = used.clone().max_by_key(|&colour| usage[colour]).unwrap_or(1);
    let shadow = used.min_by_key(|&colour| luma(shifted[colour])).unwrap_or(1);
    [light, body, shadow].map(|colour| u8::try_from(colour - 1).unwrap_or(0))
}

/// La riga della tavola dei fiori per un fotogramma.
const fn frame_row(frame: Frame) -> usize {
    match frame {
        Frame::Open => 0,
        Frame::TwoThirds => 1,
        Frame::OneThird => 2,
        Frame::Bud => 3,
        Frame::Turned30 => 4,
        Frame::Turned60 => 5,
    }
}

/// I milionesimi di secondo di `ticks` dell'EClock a `frequency`: millesimi e resto a parte,
/// perché moltiplicare prima per mille traboccava dopo sei secondi.
fn micros(ticks: u32, frequency: u32) -> u32 {
    let per_milli = (frequency / 1000).max(1);
    (ticks / per_milli).saturating_mul(1000) + ticks % per_milli * 1000 / per_milli
}

/// Il colore `rgb` a `level` sedicesimi.
fn dim(rgb: Rgb, level: u32) -> Rgb {
    rgb.map(|value| u8::try_from(u32::from(value) * level.min(16) / 16).unwrap_or(u8::MAX))
}

impl World {
    fn play(&mut self, intuition: Intuition, joystick: Option<LowLevel>, say: &dyn Fn(&[u8])) -> i32 {
        if !self.bring_season() {
            say(b"HiraHira cannot read HiraHira.dat.\n\0");
            return RETURN_FAIL;
        }
        self.colours.level = 0;
        self.load_colours();
        memory_report(b"chip free before the screen %ld, largest %ld\n\0");
        let mut display = match Display::open(
            self.gfx,
            intuition,
            &self.colours.palette,
            &mut self.colours.program,
            self.nasty,
        ) {
            Ok(display) => display,
            Err(display::Problem::NoAga) => {
                say(b"HiraHira needs the AGA chipset.\n\0");
                return RETURN_FAIL;
            }
            Err(display::Problem::NoScreen) => {
                say(b"HiraHira cannot open a 640x512 interlaced screen with 64 colours.\n\0");
                return RETURN_FAIL;
            }
            Err(display::Problem::Copper) => {
                say(b"HiraHira cannot find its bitplanes in the copper lists of the system.\n\0");
                return RETURN_FAIL;
            }
            Err(display::Problem::Blitter) => {
                say(b"HiraHira needs an interleaved screen and memory for its blits.\n\0");
                return RETURN_FAIL;
            }
        };
        if !display.has_sprites() {
            drop(display);
            say(b"HiraHira needs sprites 2 to 6.\n\0");
            return RETURN_FAIL;
        }
        memory_report(b"chip free with the screen %ld, largest %ld\n\0");
        // `Display::open` ha rifatto il programma del copper con i colori neri.
        self.load_colours();
        self.colours.dirty = true;
        self.stats.copper_wrong = display.copper_mismatches(&self.colours.program);
        self.paint(&mut display);
        // Il primo quadro pronto in tutti e due i buffer prima di mostrare lo schermo, ancora
        // spento; poi si accende.
        for _ in 0..2 {
            display.wait_safe();
            self.draw(&mut display);
            self.flush_colours(&mut display);
            display.swap();
        }
        if display.show().is_err() {
            drop(display);
            say(b"HiraHira cannot find its bitplanes in the copper lists of the system.\n\0");
            return RETURN_FAIL;
        }
        let fmode = display.fmode();
        debug::print(b"fmode %lx (ffffffff: never written)\n\0", &[fmode.map_or(u32::MAX, u32::from)]);
        // Con la Kickstart 3.1 il sistema lascia gli sprite larghi 16: li allarga la nostra lista.
        if let Some(fmode) = fmode
            && fmode & copper::FMODE_WIDE_SPRITES != copper::FMODE_WIDE_SPRITES
        {
            self.colours.program.widen_sprites(fmode);
            self.colours.dirty = true;
        }
        self.fade = Fade::In(0);
        // Durante la partita il gioco passa davanti a input.device (priorità 20): al vertical blank
        // le catene degli sprite si scrivono subito, prima della riga finta, e non dopo il lavoro
        // del sistema, che con AROS le faceva arrivare tardi in un semiquadro su sette. Il sistema
        // gira lo stesso, quando il gioco aspetta il vertical blank o il blitter, a ogni semiquadro.
        let task = exec::this_task();
        let priority = exec::set_task_pri(task, GAME_PRIORITY);
        let result = self.run_fields(&mut display, joystick);
        let _ = exec::set_task_pri(task, priority);
        if self.unreadable {
            drop(display);
            say(b"HiraHira cannot read HiraHira.dat.\n\0");
            return RETURN_FAIL;
        }
        self.report();
        // La console dell'emulatore scrive le righe un poco dopo: si aspetta qualche semiquadro.
        for _ in 0..10 {
            self.gfx.wait_tof();
        }
        drop(display);
        result
    }

    fn eclock(&self) -> u32 {
        self.timer.map_or(0, |timer| timer.read_e_clock().0)
    }

    fn micros(&self, ticks: u32) -> u32 {
        micros(ticks, self.timer.map_or(709_379, |timer| timer.read_e_clock().1))
    }

    /// Il dipinto della stagione `shown`, a schermo spento: decompresso riga per riga
    /// nell'anello, che sta nel buffer sullo schermo, nero; ogni riga convertita subito a piani
    /// nel buffer di dietro, poi copiato col blitter nell'altro. Il blitter copia anche il dipinto
    /// sotto il campo e sotto l'ema nella Chip RAM del gioco; del chunky resta solo la parte sotto
    /// il pannello di debug. Il velo è il colore medio del dipinto sotto il campo, un pixel ogni
    /// quattro, preso mentre le righe passano.
    fn paint(&mut self, display: &mut Display) {
        // SAFETY: la stagione `shown` è nel blocco, portata da `bring_season`, e nel blocco non
        // arriva altro fino a `start`, in fondo, quando i suoi byte non servono più.
        let season = unsafe { self.loader.season() };
        let (painting, blossoms, sprites) = assets::parts(self.shown, season);
        let Some(painting) = Painting::parse(painting) else {
            return;
        };
        let begin = self.eclock();
        let back = display.bit_map(display.back());
        // SAFETY: il buffer è una BitMap di 640 × 512 a 6 piani.
        let planes = unsafe { Planes::of(back) };
        let under = self.under.bytes();
        let front = display.surface(1 - display.back());
        // SAFETY: il buffer sullo schermo, nero, contiguo perché interleaved; alla fine si
        // riscrive tutto con il blitter.
        let buffer = unsafe { core::slice::from_raw_parts_mut(front.base as *mut u8, UNPACK_BUFFER) };
        let (field_x, field_y) = (usize::from(FIELD.x.cast_unsigned()), usize::from(FIELD.y.cast_unsigned()));
        let (panel_x, panel_y) = overlay::CORNER;
        let mut sums = [0_u32; 3];
        let mut count = 0_u32;
        let _ = unpack_rows(painting.packed, buffer, SCREEN, |row, pixels| {
            planes.write(pixels, SCREEN, (0, row), SCREEN_WORDS, 1);
            if (panel_y..panel_y + overlay::HEIGHT).contains(&row) {
                let at = Under::PANEL + (row - panel_y) * overlay::WIDTH;
                under[at..at + overlay::WIDTH].copy_from_slice(&pixels[panel_x..panel_x + overlay::WIDTH]);
            }
            if (field_y..field_y + field::HEIGHT).contains(&row) && (row - field_y) % 4 == 0 {
                for x in (0..field::WIDTH).step_by(4) {
                    let rgb = colour_at(&painting, pixels[field_x + x], row);
                    for (sum, value) in sums.iter_mut().zip(rgb) {
                        *sum += u32::from(value);
                    }
                    count += 1;
                }
            }
        });
        self.canvas.get().veil = sums.map(|sum| u8::try_from(sum / count.max(1)).unwrap_or(u8::MAX));
        let unpacked = self.eclock();
        let front_map = display.bit_map(1 - display.back());
        // SAFETY: due BitMap di 640 × 512 a 6 piani, e quella sullo schermo è nera.
        unsafe {
            self.gfx.blt_bit_map(
                back,
                (0, 0),
                front_map,
                (0, 0),
                (display::WIDTH, display::HEIGHT),
                graphics::MINTERM_COPY,
            );
        }
        self.gfx.wait_blit();
        let back = display.surface(display.back());
        let (under_field, under_ema) = self.under_surfaces();
        let all = (0xFFFF, 0xFFFF);
        let field_word = field_x / 16;
        let (ema_x, ema_y) =
            (usize::from(EMA_CHANGING.x.cast_unsigned()), usize::from(EMA_CHANGING.y.cast_unsigned()));
        let queue = display.queue();
        queue.push(Blit::copy(
            Spot { surface: back, word: field_word, y: field_y },
            Spot { surface: under_field, word: 0, y: 0 },
            field::WIDTH / 16,
            field::HEIGHT,
            all,
        ));
        queue.push(Blit::copy(
            Spot { surface: back, word: ema_x / 16, y: ema_y },
            Spot { surface: under_ema, word: 0, y: 0 },
            EMA_WIDTH / 16,
            EMA_ROWS,
            all,
        ));
        queue.run();
        self.stats.unpack = self.micros(unpacked.wrapping_sub(begin));
        self.stats.c2p = self.micros(self.eclock().wrapping_sub(unpacked));
        debug::print(
            b"painting %ld: unpack and c2p %ld us, copy %ld us\n\0",
            &[u32::try_from(self.shown).unwrap_or(0), self.stats.unpack, self.stats.c2p],
        );
        let stride = Sheet::parse(blossoms).map_or(SIDE * KINDS, |sheet| {
            let _ = unpack(sheet.packed, self.sheet.bytes());
            sheet.width()
        });
        self.canvas.get().stride = stride;
        let banks = Banks::parse(sprites);
        if let Some(banks) = &banks
            && banks.bytes() == FRAME_BYTES
        {
            for (offset, rgb) in self.colours.flowers.iter_mut().enumerate() {
                *rgb = match offset % 16 {
                    0 => [0; 3],
                    slot => banks.colour(offset / 16, slot - 1),
                };
            }
        }
        // I fiori per gli sprite: tutti i fotogrammi già a piani, decompressi una volta per la
        // stagione.
        self.canvas.get().unpack_frames(banks.as_ref());
        if let Some(sheet) = Sheet::parse(assets::digits()) {
            let _ = unpack(sheet.packed, self.digits.bytes());
        }
        self.capture(&painting);
        // Il blocco è libero: arriva, mentre si gioca, la stagione che verrà.
        let next = look::painting(self.start.after(self.game.seasons_passed().saturating_add(1)));
        self.loader.start(next);
    }

    /// La stagione `shown` nel blocco, letta se serve, e la testa del suo dipinto nei colori.
    /// Falso se non si legge.
    fn bring_season(&mut self) -> bool {
        let Ok(season) = self.loader.wait(self.shown) else {
            return false;
        };
        let (painting, _, _) = assets::parts(self.shown, season);
        let Some(parsed) = Painting::parse(painting) else {
            return false;
        };
        let head = painting.len() - parsed.packed.len();
        self.loader.keep_head(head)
    }

    /// Il dipinto a piani sotto il campo e sotto l'ema, in Chip RAM.
    fn under_surfaces(&self) -> (Surface, Surface) {
        let base = self.planar.read().as_ptr() as u32;
        #[allow(clippy::cast_possible_truncation, reason = "30 e 16 byte")]
        (
            Surface { base: base + Planar::FIELD as u32, row_bytes: Planar::FIELD_ROW as u16 },
            Surface { base: base + Planar::EMA as u32, row_bytes: Planar::EMA_ROW as u16 },
        )
    }

    /// Le immagini del campo in `range`, dalla tavola dei fiori, in Chip RAM.
    fn build_cookies(&mut self, range: core::ops::Range<usize>) {
        let canvas = self.canvas.get();
        let stride = canvas.stride;
        let base = self.planar.bytes().as_mut_ptr();
        let art = Art { sheet: self.sheet.read(), stride, map: &canvas.bloom_map, tones: &canvas.tones };
        for index in range {
            let sprite = match index {
                index if index < BLOSSOMS => Sprite::Blossom {
                    place: u8::try_from(index / FIELD_FRAMES.len()).unwrap_or(0),
                    frame: FIELD_FRAMES[index % FIELD_FRAMES.len()],
                },
                index if index == BLOSSOMS => Sprite::Frost,
                index if index == BLOSSOMS + 1 + PLACES => Sprite::Blown { place: None },
                index => Sprite::Blown { place: u8::try_from(index - BLOSSOMS - 1).ok() },
            };
            let Some(Tile::Pixels { pixels, stride, map }) = field::Art::tile(&art, sprite) else {
                continue;
            };
            let at = Planar::COOKIES + index * Planar::COOKIE;
            let bytes = Cookie::bytes(CELL_WORDS, SIDE);
            // SAFETY: il blocco è lungo Planar::SIZE, e il blitter non lo legge adesso: la coda si
            // aspetta prima di ogni cambio di buffer, e le immagini si rifanno solo prima di disegnare.
            let (image, mask) = unsafe {
                (
                    core::slice::from_raw_parts_mut(base.add(at), bytes),
                    core::slice::from_raw_parts_mut(base.add(at + bytes), bytes),
                )
            };
            Cookie::build(image, mask, (pixels, stride), (SIDE, SIDE), CELL_WORDS, map);
            #[allow(clippy::cast_possible_truncation, reason = "indirizzi e misure di Chip RAM")]
            {
                canvas.cookies[index] = Cookie {
                    image: base as u32 + at as u32,
                    mask: base as u32 + (at + bytes) as u32,
                    words: CELL_WORDS as u16,
                    rows: SIDE as u16,
                };
            }
        }
    }

    /// I quadrati di atterraggio in Chip RAM: la maschera, e per ogni posto il colore pieno del suo
    /// tono chiaro, uno dei colori dei fiori della stagione.
    fn build_squares(&mut self) {
        let canvas = self.canvas.get();
        let base = self.planar.bytes().as_mut_ptr();
        let at = |offset: usize, bytes: usize| {
            // SAFETY: dentro il blocco, lungo Planar::SIZE; il blitter non lo legge adesso, come in
            // `build_cookies`.
            unsafe { core::slice::from_raw_parts_mut(base.add(offset), bytes) }
        };
        Square::mask(at(Planar::MASKS, Square::MASK_BYTES));
        for (place, square) in canvas.squares.iter_mut().enumerate() {
            let offset = Planar::SOLIDS + place * Square::SOLID_BYTES;
            Square::solid(at(offset, Square::SOLID_BYTES), canvas.tones[place][0]);
            #[allow(clippy::cast_possible_truncation, reason = "indirizzi di Chip RAM")]
            {
                *square =
                    Square { mask: base as u32 + Planar::MASKS as u32, solid: base as u32 + offset as u32 };
            }
        }
    }

    /// Le immagini delle cifre, dalla tavola delle cifre, in Chip RAM.
    fn build_digits(&mut self) {
        let (Some(metrics), Some(sheet)) =
            (Metrics::parse(assets::metrics()), Sheet::parse(assets::digits()))
        else {
            return;
        };
        let (words, rows) = self.glyph;
        let cell = (usize::from(metrics.cell.0), usize::from(metrics.cell.1));
        let bytes = Cookie::bytes(words, rows);
        let base = self.glyphs.bytes().as_mut_ptr();
        let canvas = self.canvas.get();
        for (index, character) in (b'0'..=b'9').enumerate() {
            let Some(((cx, cy), _)) = metrics.glyph(character) else {
                continue;
            };
            let at = usize::from(cy) * sheet.width() + usize::from(cx);
            let pixels = self.digits.read().get(at..).unwrap_or(&[]);
            // SAFETY: il blocco ha posto per DIGITS immagini con maschera; il blitter non lo legge.
            let (image, mask) = unsafe {
                (
                    core::slice::from_raw_parts_mut(base.add(2 * index * bytes), bytes),
                    core::slice::from_raw_parts_mut(base.add((2 * index + 1) * bytes), bytes),
                )
            };
            Cookie::build(image, mask, (pixels, sheet.width()), (cell.0, cell.1.min(rows)), words, None);
            #[allow(clippy::cast_possible_truncation, reason = "indirizzi e misure di Chip RAM")]
            {
                canvas.digit_cookies[index] = Cookie {
                    image: base as u32 + (2 * index * bytes) as u32,
                    mask: base as u32 + ((2 * index + 1) * bytes) as u32,
                    words: words as u16,
                    rows: rows as u16,
                };
            }
        }
    }

    /// I colori del dipinto e quello che il gioco ricava dalla stagione: i fiori colore per
    /// colore per gli sprite, i toni di ogni tipo, la luce e il velo per lo sboccio.
    fn capture(&mut self, painting: &Painting) {
        let canvas = self.canvas.get();
        let stride = canvas.stride;
        canvas.composed.fill(None);
        canvas.settled = false;
        canvas.unsettled = [true; field::CELLS];
        canvas.synced = [false; 2];
        canvas.shifted = [[0; 3]; 64];
        for (colour, rgb) in canvas.shifted.iter_mut().skip(1).take(FIXED).enumerate() {
            *rgb = painting.fixed(colour);
        }
        canvas.distances.fill(&canvas.shifted);
        let sheet = self.sheet.read();
        let cell =
            |column: usize, row: usize| sheet.get(row * SIDE * stride + column * SIDE..).unwrap_or(&[]);
        canvas.usage = [[0; 64]; PLACES];
        canvas.open_usage = [[0; 64]; KINDS];
        for index in 0..PLACES * FRAMES {
            let (place, frame) = (index % PLACES, index / PLACES);
            let indexed = Indexed::of(cell(place, frame), stride);
            indexed.count(&mut canvas.usage[place]);
            if frame == 0 {
                indexed.count(&mut canvas.open_usage[place]);
            }
        }
        Indexed::of(cell(FROST_COLUMN, frame_row(Frame::Bud)), stride).count(&mut canvas.open_usage[PLACES]);
        // I banchi delle coppie di due tipi: i colori usati dai due posti insieme, nell'ordine che
        // non conta.
        for pivot in 0..PLACES {
            for satellite in pivot + 1..PLACES {
                let mut usage = canvas.usage[pivot];
                for (count, more) in usage.iter_mut().zip(&canvas.usage[satellite]) {
                    *count += more;
                }
                let bank = Bank::choose(&usage, &canvas.distances);
                canvas.banks[pivot * PLACES + satellite] = bank;
                canvas.banks[satellite * PLACES + pivot] = bank;
            }
        }
        for (tones, usage) in canvas.tones.iter_mut().zip(&canvas.open_usage) {
            *tones = tones_of(usage, &canvas.shifted);
        }
        canvas.light = bloom::mix(painting.fixed(2), [255, 250, 235], 128);
        canvas.bank_for = None;
        canvas.flowers = [None; 2];
        self.bloom = None;
        self.build_cookies(0..BLOSSOMS + 1);
        self.build_squares();
        self.build_digits();
        // I colori: i fissi, e gli insiemi delle fasce nel copper.
        for (index, rgb) in self.colours.screen.iter_mut().take(FIXED).enumerate() {
            *rgb = painting.fixed(index);
        }
        self.colours.dirty = true;
    }

    /// Mette i colori, alla luce della dissolvenza, nel programma del copper e nella palette.
    fn load_colours(&mut self) {
        let Some(painting) = Painting::parse(self.loader.head()) else {
            return;
        };
        let colours = &mut self.colours;
        let level = colours.level;
        let mut all = [[0_u8; 3]; display::COLOURS];
        for (slot, rgb) in all.iter_mut().zip(&colours.screen) {
            *slot = *rgb;
        }
        // La prima fascia, nella palette di sistema: il copper la ricarica uguale in cima.
        for (slot, set) in copper::sets_in_band(0).into_iter().enumerate() {
            for index in 0..copper::GROUP {
                all[copper::colour_of(slot, index)] = painting.colour(set, index);
            }
        }
        colours.palette.fill(&all, level);
        for set in 0..copper::SETS {
            for index in 0..copper::GROUP {
                colours.program.set(Colour::Painting { set, index }, dim(painting.colour(set, index), level));
            }
        }
        colours.copper_colours(true);
    }

    /// Se i colori sono cambiati, li porta nella `UCopList` e nella palette di sistema: arrivano
    /// sullo schermo con il prossimo cambio di buffer.
    fn flush_colours(&mut self, display: &mut Display) {
        if self.colours.dirty {
            self.load_colours();
            display.recolour(&self.colours.program, false);
            self.colours.dirty = false;
            self.colours.copper = false;
            self.colours.loads = 2;
        } else if self.colours.copper {
            self.colours.copper_colours(false);
            display.recolour(&self.colours.program, true);
            self.colours.copper = false;
        }
        if self.colours.loads > 0 {
            display.load(&self.colours.palette);
            self.colours.loads -= 1;
        }
    }

    /// Le misure di un giro: nel momento della partita, e nel pannello se è acceso.
    fn record(&mut self, sample: &Sample, reprepared: bool, begin: u32, frequency: u32) {
        let moment = &mut self.stats.moments[self.moment() as usize];
        moment.fields += 1;
        moment.skipped += sample.skipped;
        moment.late += u32::from(sample.late);
        moment.reprepared += u32::from(reprepared);
        moment.work.add(sample.work);
        moment.ticks.add(sample.ticks);
        if let Some(draw) = sample.draw {
            moment.draw.add(draw);
            moment.colours.add(sample.colours);
        }
        moment.sprites.add(sample.sprites);
        if let Some(blits) = sample.blits {
            moment.blits.add(blits);
        }
        if self.debug.mode != Mode::Off
            && self.debug.field(sample, begin.wrapping_sub(self.previous_begin), frequency)
        {
            // SAFETY: il nostro task, con la pila segnata all'inizio.
            let used = unsafe { stack::used(exec::this_task()) };
            let state = State { stack: (used, STACK), moment: self.moment().name() };
            self.debug.finish(&state, frequency);
            self.debug.render(&mut self.canvas.get().debug_pixels);
            self.canvas.get().debug_stale = [true; 2];
        }
    }

    fn run_fields(&mut self, display: &mut Display, joystick: Option<LowLevel>) -> i32 {
        let frequency = self.timer.map_or(709_379, |timer| timer.read_e_clock().1);
        loop {
            while let Some(code) = display.next_key() {
                if code == overlay::KEY {
                    self.toggle_debug();
                } else {
                    self.controls.key(code);
                }
            }
            if self.controls.quit() {
                return RETURN_OK;
            }
            let stick = joystick
                .map_or_else(read_registers, |joystick| Joystick::from_port(joystick.read_joy_port(1)));
            let buttons = self.controls.buttons(stick);
            self.prepare_late(display);
            display.wait_field();
            let begin = self.eclock();
            self.bar(display, overlay::bar::COMMIT);
            let parity = Display::parity();
            let reprepared = self.prepared != Some(parity);
            // Dopo un semiquadro saltato le catene si rifanno di corsa: prima la coppia e i
            // quadrati, scritti subito, perché non arrivino tardi; poi i petali, che costano di più.
            if reprepared {
                self.prepare_pair(parity);
            }
            let late = self.commit_pair(display);
            if reprepared {
                self.prepare_petals(parity);
            }
            let canvas = self.canvas.get();
            let mut petals = [Write::Keep; CHANNELS];
            petals[PETALS] = canvas.writes[PETALS];
            let _ = display.commit(&petals, &canvas.chains, &mut self.colours.program);
            for (shown, write) in canvas.shown.iter_mut().zip(&canvas.writes) {
                shown.apply(write);
            }
            self.prepared = None;
            self.bar(display, overlay::bar::CORE);
            let fields = self.timer.map_or(1, |timer| {
                let (now, frequency) = timer.read_e_clock();
                self.frames.passed(now, frequency / 50)
            });
            for _ in 0..fields {
                for _ in 0..self.pace.ticks() {
                    if let Some(result) = self.tick(buttons) {
                        return result;
                    }
                }
            }
            self.release_banks(display);
            // La stagione che verrà, se arriva dal disco: un passo della lettura.
            self.loader.poll();
            let ticked = self.eclock();
            let (mut drawn, mut coloured) = (ticked, ticked);
            let drawing = self.draw_now(ticked.wrapping_sub(begin), frequency);
            if drawing {
                self.bar(display, overlay::bar::DRAW);
                display.wait_safe();
                self.fade_step(display);
                if self.unreadable {
                    return RETURN_FAIL;
                }
                self.draw(display);
                drawn = self.eclock();
                self.bar(display, overlay::bar::COLOURS);
                self.flush_colours(display);
                coloured = self.eclock();
            }
            // Gli sprite del prossimo semiquadro mentre il blitter finisce il fotogramma.
            self.merged_wait = self.merged_wait.saturating_sub(1);
            self.petal_wait = self.petal_wait.saturating_sub(1);
            self.bar(display, overlay::bar::SPRITES);
            self.release_banks(display);
            self.prepare_sprites(parity ^ 1, display);
            self.prepared = Some(parity ^ 1);
            let prepared = self.eclock();
            if drawing {
                self.bar(display, overlay::bar::BLITS);
                display.swap();
            }
            let end = self.eclock();
            self.bar(display, self.paper_bar());
            let micros = |ticks: u32| micros(ticks, frequency);
            let sample = Sample {
                work: micros(end.wrapping_sub(begin)),
                ticks: micros(ticked.wrapping_sub(begin)),
                draw: drawing.then(|| micros(drawn.wrapping_sub(ticked))),
                colours: micros(coloured.wrapping_sub(drawn)),
                sprites: micros(prepared.wrapping_sub(coloured)),
                blits: drawing.then(|| micros(end.wrapping_sub(prepared))),
                skipped: fields.saturating_sub(1),
                late,
            };
            if drawing {
                let rest = end.wrapping_sub(ticked);
                self.draw_rest = Some(self.draw_rest.map_or(rest, |average| (average * 7 + rest) / 8));
            }
            self.record(&sample, reprepared, begin, frequency);
            self.previous_begin = begin;
        }
    }

    /// Vero se questo giro disegna: uno su due. Se però i tick del core hanno già preso molto del
    /// semiquadro, `elapsed` tick dell'EClock dal vertical blank, come quando atterra una coppia,
    /// il fotogramma passa al giro dopo, una volta sola, e da lì si riparte uno su due. Solo dove
    /// di solito il disegno sta nel semiquadro: sull'A1200 di serie non servirebbe.
    fn draw_now(&mut self, elapsed: u32, frequency: u32) -> bool {
        self.field_count = self.field_count.wrapping_add(1);
        if self.field_count % 2 != 0 {
            return false;
        }
        let ms = frequency / 1000;
        let fits = self.draw_rest.is_some_and(|rest| rest < ms * DRAW_FITS_MS);
        if !self.deferred && fits && elapsed > ms * DEFER_AFTER_MS {
            self.deferred = true;
            self.field_count = self.field_count.wrapping_sub(1);
            return false;
        }
        self.deferred = false;
        true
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
        let merges = self.merges;
        debug::print(
            b"pair banks: fields %ld, with changes %ld, mid line %ld; frames taken %ld\n\0",
            &[merges.fields, merges.split, merges.mid_line, self.canvas.get().unpacked],
        );
        debug::print(
            b"pair banks: lines without a point %ld, fields merged %ld, merged not ready %ld (pairs %ld)\n\0",
            &[merges.blind, merges.merged, merges.early, merges.pairs],
        );
        debug::print(
            b"pair banks: fields late %ld, changes late %ld; block changes %ld, most %ld\n\0",
            &[merges.late_fields, merges.late, merges.blocks, merges.most],
        );
        Some(if fingerprint == REFERENCE_FINGERPRINT { RETURN_OK } else { RETURN_ERROR })
    }

    /// Un passo del cambio di stagione: tutti i colori si spengono, si cambia dipinto a schermo
    /// nero, e si riaccendono.
    fn fade_step(&mut self, display: &mut Display) {
        self.fade = match self.fade {
            Fade::Still => Fade::Still,
            Fade::Out(frame) if frame < FADE_FRAMES => {
                self.colours.level = 16 - ((frame + 1) * 16 / FADE_FRAMES).min(16);
                self.colours.dirty = true;
                Fade::Out(frame + 1)
            }
            Fade::Out(_) => {
                self.shown = self.target;
                if !self.bring_season() {
                    self.unreadable = true;
                    return;
                }
                self.paint(display);
                // Il dipinto nuovo è in tutti e due i buffer, senza niente sopra.
                let canvas = self.canvas.get();
                canvas.drawn.repaint();
                canvas.synced = [false; 2];
                canvas.ema.repaint();
                canvas.ema_synced = [false; 2];
                self.redraw = [true; 2];
                Fade::Dark(0)
            }
            Fade::Dark(frame) if frame < 2 => Fade::Dark(frame + 1),
            Fade::Dark(_) => Fade::In(0),
            Fade::In(frame) if frame < FADE_FRAMES => {
                self.colours.level = ((frame + 1) * 16 / FADE_FRAMES).min(16);
                self.colours.dirty = true;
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

    /// Un tick dello sboccio: il suo tempo, e i petali quando finisce la carica.
    fn bloom_tick(&mut self) {
        let gust = self.gust();
        let Some(run) = &mut self.bloom else {
            return;
        };
        run.ticks = run.ticks.saturating_add(1).min(run.total);
        let (ticks, total) = run.timeline();
        let charged = run.ready && ticks >= total * 10 / 36;
        if !charged || run.petals_done || Some(run.gust) != gust {
            return;
        }
        run.petals_done = true;
        let run = *run;
        self.blow_petals(&run);
    }

    /// La raffica o l'onda in corso nel core, se c'è.
    fn gust(&self) -> Option<u32> {
        matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping).then_some(self.gusts)
    }

    /// I petali di uno sboccio: del tipo con più celle, qualcuno per cella, con i suoi colori sullo
    /// sprite 6.
    fn blow_petals(&mut self, run: &BloomRun) {
        let Some(most) = (0..KINDS).filter(|&kind| run.counts[kind] > 0).max_by_key(|&kind| run.counts[kind])
        else {
            return;
        };
        let cells = usize::from(run.counts[most]);
        let kind = if most == PLACES { Kind::Frost } else { Kind::Blossom(u8::try_from(most).unwrap_or(0)) };
        let (channel, recoloured) = self.petals.claim(kind);
        let canvas = self.canvas.get();
        if recoloured {
            let first = SPARE + single_colours(petals::CHANNELS[channel]) - copper::SPRITE_FIRST;
            let [light, body, shadow] = canvas.tones[most];
            for (offset, tone) in [body, light, shadow].into_iter().enumerate() {
                self.colours.sprites[first + offset] = canvas.shifted[usize::from(tone) + 1];
            }
            self.colours.copper = true;
            self.petal_wait = 4;
        }
        // Due petali per cella, uno se le celle sono tante.
        let each = if cells * 2 <= petals::MAX { 2 } else { 1 };
        let stride = (cells * each).div_ceil(petals::MAX).max(1);
        let wanted = u8::try_from(most + 1).unwrap_or(0);
        let cells = run.kinds.iter().enumerate().filter(|(_, kind)| **kind == wanted).map(|(index, _)| index);
        for index in cells.step_by(stride) {
            let (row, column) = (index / COLUMNS, index % COLUMNS);
            let centre = (
                FIELD.x + i16::try_from(column).unwrap_or(0) * CELL_WIDTH + CELL_WIDTH / 2,
                FIELD.y + i16::try_from(row).unwrap_or(0) * CELL_HEIGHT + CELL_HEIGHT / 2,
            );
            for _ in 0..each {
                self.petals.spawn(channel, centre);
            }
        }
    }

    /// Lo sboccio di questo quadro: finisce quello di prima quando nessuna cella ha più i suoi
    /// colori, ne comincia uno se il core ha una raffica, lo prepara, e i colori riservati vanno
    /// al punto giusto del lampo o della dissolvenza.
    fn update_bloom(&mut self) {
        let gust = self.gust();
        if let Some(run) = self.bloom
            && Some(run.gust) != gust
        {
            let canvas = self.canvas.get();
            let blown_left =
                (canvas.composed.iter().chain(&canvas.drawn.shown[0]).chain(&canvas.drawn.shown[1]))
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
            (Some(mut run), _) if !run.ready => {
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
        let shades =
            run.start.map(|start| bloom::shade(start, canvas.light, canvas.veil, run.timeline(), run.chain));
        if shades != self.bloom_shown {
            for (&slot, &rgb) in bloom::SLOTS.iter().zip(&shades) {
                self.colours.screen[slot] = rgb;
            }
            self.bloom_shown = shades;
            self.colours.copper = true;
        }
    }

    /// Quali fiori il vento porta via, poi i colori riservati e la tavola dei colori: due pezzi,
    /// in due quadri.
    fn prepare_bloom(&mut self, run: &mut BloomRun) {
        if run.step == Step::Scan {
            let phase = self.game.phase();
            let board = self.game.board();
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
                run.kinds[row * COLUMNS + usize::from(position.column.index())] =
                    u8::try_from(kind + 1).unwrap_or(0);
                run.counts[kind] += 1;
            }
            run.step = Step::Map;
            return;
        }
        let canvas = self.canvas.get();
        if run.step == Step::Map {
            let mut usage = [0_u32; 64];
            for (&count, kind_usage) in run.counts.iter().zip(&canvas.open_usage) {
                for (total, pixels) in usage.iter_mut().zip(kind_usage) {
                    *total += u32::from(count) * pixels;
                }
            }
            let colours = bloom::Colours::choose(&usage, &canvas.distances);
            run.start = colours.start.map(|colour| canvas.shifted[usize::from(colour) % 64]);
            canvas.bloom_map = core::array::from_fn(|index| u8::try_from(index).unwrap_or(0));
            for &(shifted, reserved) in colours.pairs() {
                if let Some(fixed) = shifted.checked_sub(1) {
                    canvas.bloom_map[usize::from(fixed)] = reserved;
                }
            }
            run.step = Step::Images(0);
            return;
        }
        // I fiori portati via, nei colori nuovi: solo i tipi della raffica, uno per fotogramma.
        // La coda dei blit è ferma: si disegna dopo.
        while let Step::Images(next) = run.step
            && usize::from(next) < KINDS
        {
            let kind = usize::from(next);
            run.step = Step::Images(next + 1);
            if run.counts[kind] > 0 {
                self.build_cookies(BLOSSOMS + 1 + kind..BLOSSOMS + 2 + kind);
                return;
            }
        }
        // Il primo quadro dello sboccio è il fiore com'era.
        for (&slot, &rgb) in bloom::SLOTS.iter().zip(&run.start) {
            self.colours.screen[slot] = rgb;
        }
        self.bloom_shown = run.start;
        self.colours.copper = true;
        run.ready = true;
        run.ready_at = run.ticks;
    }

    /// Il banco della coppia dei posti `places`: i suoi colori nei banchi degli sprite.
    fn choose_bank(&mut self, places: (u8, u8)) {
        let canvas = self.canvas.get();
        let (pivot, satellite) = (usize::from(places.0) % PLACES, usize::from(places.1) % PLACES);
        canvas.bank = canvas.banks[pivot * PLACES + satellite];
        for (slot, &colour) in canvas.bank.colours.iter().enumerate() {
            self.colours.sprites[BANK - copper::SPRITE_FIRST + 1 + slot] =
                canvas.shifted[usize::from(colour) % 64];
        }
        canvas.bank_for = Some(places);
        // Le immagini nel banco fuso di prima non valgono più; quelle nei banchi dei fiori sì.
        for held in &mut canvas.flowers {
            if held.is_some_and(|(_, merged)| merged) {
                *held = None;
            }
        }
        self.colours.copper = true;
        // I colori arrivano con il prossimo cambio di buffer: fino ad allora il banco fuso non si
        // usa.
        self.merged_wait = 3;
        self.merges.pairs += 1;
    }

    /// Prima di aspettare il vertical blank: se il giro è finito dopo l'ultimo, il semiquadro che
    /// si aspetta ha la parità di quello in cui il giro è cominciato, e le catene pronte sono per
    /// l'altra. Si rifanno ora, mentre si aspetta: dopo il vertical blank, sull'A1200 di serie,
    /// arrivavano tardi quasi sempre. Se mentre si rifanno passa un altro vertical blank, si
    /// rifanno ancora una volta: il semiquadro che si aspetta è di nuovo l'altro, e c'è tutto il
    /// semiquadro per prepararlo.
    fn prepare_late(&mut self, display: &mut Display) {
        for _ in 0..2 {
            let next = Display::parity() ^ 1;
            if self.prepared.is_none_or(|prepared| prepared == next) {
                return;
            }
            self.release_banks(display);
            self.prepare_sprites(next, display);
            self.prepared = Some(next);
        }
    }

    /// Le catene degli sprite per il semiquadro `parity`: la coppia che cade, al pixel, i quadrati
    /// e i petali.
    fn prepare_sprites(&mut self, parity: u8, display: &mut Display) {
        self.prepare_pair(parity);
        self.place_banks(display);
        self.prepare_petals(parity);
    }

    /// Mette i banchi della coppia preparati da [`World::prepare_pair`] nel programma del copper,
    /// e i loro blocchi nell'area libera delle liste, se cambiano: dopo il vertical blank restano
    /// le parole dei posti fissi e i salti ([`World::commit_pair`]).
    fn place_banks(&mut self, display: &mut Display) {
        let canvas = self.canvas.get();
        // I banchi che aspettano hanno i loro blocchi nell'area libera: non si toccano.
        if canvas.pending.held.is_some() || canvas.committed && canvas.plan.same(&canvas.written) {
            return;
        }
        let program = &mut self.colours.program;
        let pending = &mut canvas.pending;
        canvas.placed = program.pair(Origin::PAL.v, &canvas.plan, |at, word| pending.push(at, word));
        pending.lows = display.write_pair(program, &canvas.plan, &canvas.placed);
        pending.ready = true;
        canvas.written.copy_from(&canvas.plan);
        canvas.committed = true;
    }

    /// Scrive le catene della coppia, e i suoi banchi lungo lo schermo nelle liste del copper,
    /// subito dopo il vertical blank: vero se si è finito tardi, e allora i banchi aspettano che il
    /// fascio passi la coppia ([`World::release_banks`]). Dei banchi qui ci sono solo le
    /// parole dei posti fissi e i salti: i blocchi sono già scritti ([`World::place_banks`]), se non si
    /// è saltato un semiquadro.
    fn commit_pair(&mut self, display: &mut Display) -> bool {
        // I banchi rimandati dal semiquadro prima, con le sue catene, prima di quelle nuove.
        if self.canvas.get().pending.held.is_some() {
            self.apply_banks(display);
        }
        let canvas = self.canvas.get();
        let mut first = canvas.writes;
        first[PETALS] = Write::Keep;
        let late = display.commit(&first, &canvas.chains, &mut self.colours.program);
        // Dopo un semiquadro saltato i banchi si mettono solo ora, dopo le catene.
        self.place_banks(display);
        let now = self.eclock();
        let canvas = self.canvas.get();
        if canvas.pending.ready {
            if late {
                // Gli sprite di questo semiquadro restano quelli di prima, e così i loro banchi.
                let bottom = canvas.pending.bottom.max(canvas.written.lines.1);
                canvas.pending.held = Some(Held { parity: Display::parity(), at: now, bottom });
                self.release_banks(display);
            } else {
                self.apply_banks(display);
            }
        }
        late
    }

    /// Scrive nelle liste i banchi preparati: le parole dei posti fissi, poi i salti ai blocchi.
    fn apply_banks(&mut self, display: &mut Display) {
        let canvas = self.canvas.get();
        let program = &mut self.colours.program;
        let pending = &mut canvas.pending;
        if pending.all {
            let mut words = [(0, 0); PAIR_WORDS];
            let mut count = 0;
            program.pair_words(Origin::PAL.v, |at, word| {
                if let Some(slot) = words.get_mut(count) {
                    *slot = (at, word);
                    count += 1;
                }
            });
            display.poke(&words[..count]);
        } else {
            display.poke(&pending.words[..pending.count]);
        }
        display.jump_pair(program, &pending.lows);
        pending.ready = false;
        pending.all = false;
        pending.count = 0;
        pending.held = None;
        pending.bottom = canvas.written.lines.1;
        let merges = &mut self.merges;
        let placed = &canvas.placed;
        let late = u32::from(placed.late);
        merges.late += late;
        merges.late_fields += u32::from(late > 0);
        let blocks = placed.blocks.iter().map(|(from, to)| u32::from(to.saturating_sub(*from))).sum();
        merges.blocks += blocks;
        merges.most = merges.most.max(blocks);
    }

    /// Scrive i banchi che aspettano ([`Held`]) appena il fascio ha passato la coppia nel loro
    /// semiquadro, o se il semiquadro è già finito.
    fn release_banks(&mut self, display: &mut Display) {
        let Some(held) = self.canvas.get().pending.held else {
            return;
        };
        let (now, frequency) = self.timer.map_or((0, 709_379), Timer::read_e_clock);
        let same = Display::parity() == held.parity && now.wrapping_sub(held.at) < frequency / 50;
        if !same || display.beam_below(held.bottom) {
            self.apply_banks(display);
        }
    }

    /// Le catene della coppia per il semiquadro `parity`, e i banchi da cui prendono i colori: ogni
    /// fiore il suo, riga per riga, e dove due fiori diversi stanno sulle stesse righe il cambio a
    /// metà riga nel vuoto tra loro ([`sprite::plan`]). Solo se in una riga non c'è un punto la
    /// coppia prende il banco fuso, scelto quando nasce una coppia di due tipi.
    fn prepare_pair(&mut self, parity: u8) {
        let pair = self.look.pair(&self.game, self.pace.fifths());
        let now = pair.map(|(place, _)| (place.kinds.pivot.index(), place.kinds.satellite.index()));
        let next = self.game.next_pairs().first().map(|kinds| (kinds.pivot.index(), kinds.satellite.index()));
        let bank_for = self.canvas.get().bank_for;
        match (now, next) {
            (Some(now), _) if now.0 != now.1 && bank_for != Some(now) => self.choose_bank(now),
            // Senza coppia, i colori della prossima arrivano prima di lei.
            (None, Some(next)) if next.0 != next.1 && bank_for != Some(next) => self.choose_bank(next),
            _ => {}
        }
        let ready = self.merged_wait == 0 && now.is_some() && self.canvas.get().bank_for == now;
        let canvas = self.canvas.get();
        let origin = Origin::PAL;
        // Dove si vede ogni fiore: il perno negli sprite 2 e 3, davanti, il satellite nei 4 e 5.
        let placed: [Option<Seen>; 2] = core::array::from_fn(|flower| {
            pair.and_then(|(place, frame)| {
                let (corner, kind, half) = if flower == 0 {
                    (place.pivot, place.kinds.pivot, place.halves.0)
                } else {
                    (place.satellite, place.kinds.satellite, place.halves.1)
                };
                visible(corner, SIDE).map(|(corner, lines)| (corner, lines, half, kind.index(), frame))
            })
        });
        let sheet = self.sheet.read();
        // Gli estremi delle righe dei fiori: arrivano con l'immagine nel banco del fiore, che si
        // fa solo per un fiore nuovo; quella nel banco fuso ha gli stessi estremi.
        for (flower, seen) in placed.iter().enumerate() {
            if let Some((_, _, _, kind, frame)) = seen {
                let flower_of = Flower { place: *kind, frame: *frame };
                if canvas.flowers[flower].map(|(held, _)| held) != Some(flower_of) {
                    canvas.flower_image(flower, flower_of, false, sheet);
                }
            }
        }
        let shapes: [Option<Shape>; 2] = core::array::from_fn(|flower| {
            placed[flower].as_ref().map(|(corner, lines, half, kind, _)| Shape {
                corner: (corner.0, corner.1 - i16::try_from(lines.start).unwrap_or(0)),
                rows: (lines.start, lines.end),
                half: *half,
                bank: copper::flower_bplcon4(usize::from(*kind) % PLACES),
                extents: &canvas.extents[flower],
            })
        });
        let plan = &mut canvas.plan;
        sprite::plan_into(shapes, parity, plan);
        let mut fused = false;
        if pair.is_some() {
            let counts = &mut self.merges;
            counts.fields += 1;
            counts.blind += u32::from(plan.blind);
            if plan.blind > 0 && ready {
                fused = true;
                counts.merged += 1;
                plan.make_single(plan.lines, copper::BPLCON4_BANKS);
            } else if plan.blind > 0 {
                counts.early += 1;
            }
            counts.split += u32::from(plan.len > 1);
            counts.mid_line += u32::from(plan.changes().iter().any(|change| change.at > 0));
        }
        for (flower, placed) in placed.into_iter().enumerate() {
            let placed = placed.map(|(corner, lines, half, kind, frame)| {
                canvas.flower_image(flower, Flower { place: kind, frame }, fused, sheet);
                (corner, lines, half)
            });
            for odd in [false, true] {
                let channel = PAIR + 2 * flower + usize::from(odd);
                let placement = placed.as_ref().and_then(|(corner, lines, half)| {
                    Placement::of(origin, *corner, lines.clone(), parity, odd)
                        .map(|piece| piece.shifted(*half))
                });
                let lines = placed.as_ref().map_or((0, 0), |(_, lines, _)| span(lines));
                let content = Content { image: canvas.flower_images[flower], lines };
                let write = canvas.shown[channel].plan(placement.as_ref(), content);
                if let (Write::Full { .. }, Some(placement)) = (write, &placement) {
                    let chain = &mut canvas.chains[channel];
                    chain.begin();
                    let strip = canvas.flower_frames[flower]
                        .and_then(|frame| canvas.frames.get(frame))
                        .unwrap_or(&canvas.flower_strips[flower]);
                    chain.put(placement, strip, 0, odd);
                    chain.end();
                }
                canvas.writes[channel] = write;
            }
        }
    }

    /// La catena dei petali, sullo sprite 6, per il semiquadro `parity`: più pezzi che cambiano a
    /// ogni semiquadro, la catena intera.
    fn prepare_petals(&mut self, parity: u8) {
        let canvas = self.canvas.get();
        let origin = Origin::PAL;
        if self.petal_wait == 0 && !self.petals.is_empty() {
            let chain = &mut canvas.chains[PETALS];
            chain.begin();
            let _ = self.petals.layout(0, &mut canvas.petal_chunky, &mut canvas.petal_segments);
            canvas.petal_strip.convert(&canvas.petal_chunky);
            for (corner, lines) in canvas.petal_segments.iter().flatten().cloned() {
                chain.segment(origin, corner, &canvas.petal_strip, lines, parity, 0, false);
            }
            chain.end();
            canvas.writes[PETALS] = Write::Full { variant: 0, content: None, control: (0, 0) };
        } else {
            canvas.writes[PETALS] = canvas.shown[PETALS].plan(None, Content { image: 0, lines: (0, 0) });
        }
    }

    /// Il fotogramma nel buffer di dietro: l'ema e le celle cambiate, con i blit in coda, che il
    /// blitter fa mentre la CPU va avanti; [`Display::swap`] li aspetta. Poi il pannello di debug,
    /// con la CPU.
    fn draw(&mut self, display: &mut Display) {
        let back = display.back();
        let whole = self.redraw[back];
        if whole {
            // Il dipinto nuovo è già nei piani di tutti e due i buffer ([`Self::paint`]), e celle ed
            // ema sono già dimenticate in tutti e due: qui si rifanno tutte le celle, senza limite,
            // e il pannello.
            self.redraw[back] = false;
            let canvas = self.canvas.get();
            canvas.debug_stale[back] = self.debug.mode != Mode::Off;
        }
        let (under_field, under_ema) = self.under_surfaces();
        let surfaces = [display.surface(back), display.surface(1 - back)];
        let next = self.game.next_pairs();
        let pair = |index: usize| next.get(index).map(|kinds| (kinds.pivot.index(), kinds.satellite.index()));
        let key = (self.game.score(), [pair(0), pair(1)]);
        let canvas = self.canvas.get();
        if canvas.ema_from != Some(key) {
            canvas.ema_from = Some(key);
            canvas.ema_synced = [false; 2];
        }
        // L'ema si rifà solo se è cambiata da quando il buffer l'ha presa, o se è ridipinto.
        if whole || !canvas.ema_synced[back] {
            // La lista degli sprite tiene solo le anteprime: le celle vengono dalla partita, sotto.
            canvas.frame_sprites.clear();
            look::previews_into(&self.game, &mut canvas.frame_sprites);
            let ema = Ema::of(canvas.frame_sprites.as_slice(), self.game.score());
            for part in 0..EMA_PARTS.len() {
                let ema = ema.part(part);
                if let Some(source) = canvas.ema.bring(back, part, &ema) {
                    ema_blits(&ema, part, source, (surfaces[0], surfaces[1], under_ema), canvas, |blit| {
                        display.queue().push(blit);
                    });
                }
            }
            canvas.ema_synced[back] = true;
        }
        self.update_bloom();
        let gust = self.gust();
        let canvas = self.canvas.get();
        // Finché lo sboccio non ha i colori, i fiori che il vento porta via restano come sono.
        let unblown = gust.is_some() && self.bloom.is_none_or(|run| Some(run.gust) != gust || !run.ready);
        // Le pile delle celle direttamente dalla partita, senza la lista degli sprite: nel campo,
        // senza la coppia, ogni sprite sta fermo nella sua cella. Si rifanno solo quelle che
        // cambiano ([`field::Cells`]).
        if canvas.cells.update(&self.game, unblown, &mut canvas.frame_stacks, &mut canvas.unsettled) {
            canvas.settled = false;
        }
        if !canvas.settled {
            let budget = if whole { field::CELLS } else { CELLS_PER_FRAME };
            let stale = &mut canvas.stale;
            let (brought, left) = field::advance(
                &canvas.frame_stacks,
                &mut canvas.composed,
                &mut canvas.unsettled,
                budget,
                |index| {
                    stale[0][index] = true;
                    stale[1][index] = true;
                },
            );
            canvas.settled = left == 0;
            if brought > 0 {
                canvas.synced = [false; 2];
            }
        }
        let geometry = blitter::Field {
            front: surfaces[1],
            back: surfaces[0],
            under: under_field,
            corner: (usize::from(FIELD.x.cast_unsigned()) / 16, usize::from(FIELD.y.cast_unsigned())),
        };
        let (cookies, landing) = (canvas.cookies, canvas.squares);
        let cookie = |sprite: Sprite| field_image(sprite, &cookies, &landing);
        // Il buffer ha già le celle di `composed` se non sono cambiate da quando le ha prese: si
        // guardano solo quelle cambiate, o tutte se il buffer è ridipinto.
        if whole || !canvas.synced[back] {
            let stale = &mut canvas.stale[back];
            for (index, want) in canvas.composed.iter().enumerate() {
                if !whole && !stale[index] {
                    continue;
                }
                stale[index] = false;
                let Some(want) = want else {
                    continue;
                };
                if let Some(source) = canvas.drawn.bring(back, index, want) {
                    geometry.cell(index, want, source, cookie, |blit| display.queue().push(blit));
                }
            }
            canvas.synced[back] = true;
        }
        display.queue().start();
        // Il pannello di debug, o il dipinto che torna al suo posto, con la CPU mentre il blitter
        // lavora altrove.
        if canvas.debug_stale[back] {
            // SAFETY: il buffer è una BitMap a 6 piani.
            let planes = unsafe { Planes::of(display.bit_map(back)) };
            planes.write(
                &canvas.debug_pixels,
                overlay::WIDTH,
                overlay::CORNER,
                overlay::WIDTH / 16,
                overlay::HEIGHT,
            );
            canvas.debug_stale[back] = false;
        }
    }

    /// D: il livello di debug passa al modo dopo. Spento, il pannello torna dipinto.
    fn toggle_debug(&mut self) {
        self.debug.mode = self.debug.mode.next();
        let canvas = self.canvas.get();
        if self.debug.mode == Mode::Off {
            canvas.debug_pixels.copy_from_slice(&self.under.read()[Under::PANEL..Under::SIZE]);
        } else {
            self.debug.render(&mut canvas.debug_pixels);
        }
        canvas.debug_stale = [true; 2];
    }

    /// La barra di debug: `COLOR00` prende il colore della fase, se è accesa.
    fn bar(&self, display: &Display, rgb: u16) {
        if self.debug.mode == Mode::Bar {
            display.bar(rgb);
        }
    }

    /// Il colore 0 vero, a 12 bit, per il tempo in cui il ciclo aspetta.
    fn paper_bar(&self) -> u16 {
        copper::split(self.colours.screen[0]).0
    }

    /// Il momento della partita, per le misure.
    fn moment(&self) -> Moments {
        if self.fade != Fade::Still {
            Moments::Change
        } else if self.bloom.is_some() || matches!(self.game.phase(), Phase::Clearing(_) | Phase::Sweeping) {
            Moments::Bloom
        } else if !self.petals.is_empty() {
            Moments::Petals
        } else {
            Moments::Calm
        }
    }

    /// Le misure della velocità, sulla console dell'emulatore.
    fn report(&self) {
        if self.timer.is_none() {
            return;
        }
        let stats = &self.stats;
        // SAFETY: il nostro task, con la pila segnata all'inizio.
        let used = unsafe { stack::used(exec::this_task()) };
        debug::print(b"stack used %ld of %ld\n\0", &[used, STACK]);
        debug::print(b"copper mismatches %ld\n\0", &[stats.copper_wrong]);
        for (index, moment) in stats.moments.iter().enumerate() {
            let name: &[u8] = match index {
                0 => b"calm   %ld fields, skipped %ld, late %ld, reprepared %ld\n\0",
                1 => b"bloom  %ld fields, skipped %ld, late %ld, reprepared %ld\n\0",
                2 => b"petals %ld fields, skipped %ld, late %ld, reprepared %ld\n\0",
                _ => b"change %ld fields, skipped %ld, late %ld, reprepared %ld\n\0",
            };
            debug::print(name, &[moment.fields, moment.skipped, moment.late, moment.reprepared]);
            debug::print(
                b"  work avg %ld max %ld; ticks %ld %ld\n\0",
                &[moment.work.average(), moment.work.max, moment.ticks.average(), moment.ticks.max],
            );
            debug::print(b"  blits %ld %ld\n\0", &[moment.blits.average(), moment.blits.max]);
            debug::print(
                b"  draw %ld %ld; colours %ld %ld; sprites %ld %ld\n\0",
                &[
                    moment.draw.average(),
                    moment.draw.max,
                    moment.colours.average(),
                    moment.colours.max,
                    moment.sprites.average(),
                    moment.sprites.max,
                ],
            );
        }
    }
}

/// Il colore dello schermo del pixel `pixel` del dipinto alla riga `y`.
fn colour_at(painting: &Painting, pixel: u8, y: usize) -> Rgb {
    let pixel = usize::from(pixel);
    if pixel < copper::PAINTING_FIRST {
        return painting.fixed(pixel);
    }
    let (slot, index) = ((pixel - copper::PAINTING_FIRST) / copper::GROUP, pixel % copper::GROUP);
    let band = (y / copper::BAND_ROWS).min(copper::BANDS - 1);
    painting.colour(copper::sets_in_band(band)[slot % 2], index)
}

/// Ricompone le parti dell'ema che cambiano: sopra il dipinto, le anteprime nelle nicchie e il
/// punteggio a pennello, centrato sulla carta.
/// Le righe di una striscia come coppia, per [`Content`].
fn span(lines: &core::ops::Range<usize>) -> (u16, u16) {
    (u16::try_from(lines.start).unwrap_or(u16::MAX), u16::try_from(lines.end).unwrap_or(u16::MAX))
}

/// I blit dell'ema `ema` nel buffer di dietro: copiato da quello mostrato, o rifatto dal dipinto
/// sotto, con le anteprime e le cifre del punteggio sopra. Le superfici: dietro, davanti, il
/// dipinto sotto l'ema.
fn ema_blits(
    ema: &Ema,
    part: usize,
    source: Source,
    (back, front, under): (Surface, Surface, Surface),
    canvas: &Canvas,
    mut push: impl FnMut(Blit),
) {
    let (part_top, part_bottom) = EMA_PARTS[part];
    let x = usize::from(EMA_CHANGING.x.cast_unsigned());
    let (y, rows) =
        (usize::from(part_top.cast_unsigned()), usize::from((part_bottom - part_top).cast_unsigned()));
    let target = Spot { surface: back, word: x / 16, y };
    let all = (0xFFFF, 0xFFFF);
    if source == Source::Front {
        push(Blit::copy(Spot { surface: front, ..target }, target, EMA_WIDTH / 16, rows, all));
        return;
    }
    let below = usize::from((part_top - EMA_CHANGING.y).cast_unsigned());
    push(Blit::copy(Spot { surface: under, word: 0, y: below }, target, EMA_WIDTH / 16, rows, all));
    // Un'immagine nell'ema all'angolo (`x`, `y`) dello schermo: tagliata sopra e sotto.
    let mut put = |cookie: &Cookie, (x, y): (i16, i16)| {
        let (Ok(x), top) = (usize::try_from(x), isize::from(y)) else {
            return;
        };
        let first = (isize::from(part_top) - top).max(0).cast_unsigned();
        let bottom = (isize::from(part_bottom) - top).min(isize::from(cookie.rows.cast_signed()));
        let Ok(bottom) = usize::try_from(bottom) else {
            return;
        };
        if bottom <= first || cookie.words == 0 {
            return;
        }
        let to = Spot { surface: back, word: x / 16, y: (top.cast_unsigned()) + first };
        #[allow(clippy::cast_possible_truncation, reason = "da 0 a 15")]
        push(Blit::cookie(cookie, first, bottom - first, to, (x % 16) as u16));
    };
    for placed in ema.previews.iter().flatten() {
        if let Some(index) = cookie_index(placed.sprite) {
            put(&canvas.cookies[index], (placed.x, placed.y));
        }
    }
    if part == 0 {
        return;
    }
    let Some(metrics) = Metrics::parse(assets::metrics()) else {
        return;
    };
    let mut buffer = [0; 10];
    let text = look::digits(ema.score, &mut buffer);
    let centre = u32::from(SCORE.0.cast_unsigned()) * 16;
    let mut pen = centre.saturating_sub(metrics.width(text) / 2);
    // La cima delle cifre sta `baseline - DIGIT_HEIGHT` righe sotto la cima della cella.
    let raise = metrics.baseline.saturating_sub(DIGIT_HEIGHT.cast_unsigned());
    for &character in text {
        let Some((_, advance)) = metrics.glyph(character) else {
            continue;
        };
        let x = i16::try_from((pen + 8) / 16).unwrap_or(0) - metrics.origin.cast_signed();
        if let Some(cookie) =
            character.checked_sub(b'0').and_then(|digit| canvas.digit_cookies.get(usize::from(digit)))
        {
            put(cookie, (x, SCORE.1 - raise.cast_signed()));
        }
        pen += u32::from(advance);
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
