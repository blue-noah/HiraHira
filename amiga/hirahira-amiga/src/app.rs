//! Il gioco sull'Amiga: apre librerie e schermo, prepara dipinto e fiori, e a ogni fotogramma
//! legge i comandi, fa avanzare il core e disegna nel buffer di dietro.

use core::hash::Hash;

use hirahira_amiga_core::{
    BUTTONS_SEED, Fingerprint, REFERENCE_FINGERPRINT, SEED, TICKS, reference_buttons, seal,
};
use hirahira_core::{Buttons, Event, Game, Rules};
use hirahira_garden::{Date, Season};

use crate::assets;
use crate::controls::{Controls, Frames, Joystick, Pace};
use crate::display::{self, Display, Palette, RastPort};
use crate::field::{self, Art, COLUMNS, Source, Stack, Tile};
use crate::formats::{Ilbm, Metrics, Sheet};
use crate::look::{self, EMA_CHANGING, FIELD, Frame, Look, Placed, SCORE_PEN, Sprite};
use crate::sys::dos::Dos;
use crate::sys::graphics::{self, Graphics};
use crate::sys::intuition::Intuition;
use crate::sys::lowlevel::LowLevel;
use crate::sys::timer::{self, Timer};
use crate::sys::{Ptr, debug, exec, offsets, peek16, peek32, poke32};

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
    let demo = startup.is_null() && {
        // SAFETY: AmigaDOS dà gli argomenti e la loro lunghezza.
        let words = unsafe { core::slice::from_raw_parts(arguments, length as usize) };
        words.windows(4).any(|word| word.eq_ignore_ascii_case(b"DEMO"))
    };
    let result = run(task, demo);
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

/// Una tavola di `.planes` copiata in Chip RAM, con la sua BitMap e la maschera.
struct ChipSheet {
    memory: Ptr,
    size: u32,
    bit_map: [u32; offsets::BIT_MAP_SIZE / 4],
    mask: Ptr,
}

impl ChipSheet {
    const fn empty() -> Self {
        Self {
            memory: core::ptr::null_mut(),
            size: 0,
            bit_map: [0; offsets::BIT_MAP_SIZE / 4],
            mask: core::ptr::null_mut(),
        }
    }

    /// Copia la tavola in Chip RAM: falso se manca la memoria o la tavola non va.
    fn load(&mut self, gfx: Graphics, sheet: &Sheet, data: Option<&[u8]>) -> bool {
        let bytes = data.unwrap_or(sheet.data);
        let Ok(size) = u32::try_from(sheet.plane_size() * (usize::from(sheet.depth) + 1)) else {
            return false;
        };
        self.memory = exec::alloc_mem(size, exec::MEMF_CHIP);
        if self.memory.is_null() || bytes.len() < size as usize {
            return false;
        }
        self.size = size;
        let bit_map = self.bit_map.as_mut_ptr().cast::<u8>();
        // SAFETY: la memoria è nostra e grande `size`; la BitMap è di 40 byte; i piani puntano
        // dentro la memoria copiata.
        unsafe {
            exec::copy_mem(bytes.as_ptr(), self.memory, size);
            gfx.init_bit_map(
                bit_map,
                u32::from(sheet.depth),
                u32::from(sheet.width),
                u32::from(sheet.height),
            );
            for plane in 0..usize::from(sheet.depth) {
                let address = self.memory.add(sheet.plane_offset(plane));
                poke32(bit_map, offsets::BIT_MAP_PLANES + 4 * plane, address as u32);
            }
            self.mask = self.memory.add(sheet.plane_offset(usize::from(sheet.depth)));
        }
        true
    }

    fn bit_map(&mut self) -> Ptr {
        self.bit_map.as_mut_ptr().cast()
    }
}

impl Drop for ChipSheet {
    fn drop(&mut self) {
        if !self.memory.is_null() {
            // SAFETY: allocata da `load`, con questa misura; le blittate sono finite.
            unsafe { exec::free_mem(self.memory, self.size.max(1)) };
        }
    }
}

/// Una tavola di una cella, 8 piani e la maschera.
type Cell = [u8; 9 * 32];

/// Il bocciolo con la brina: il bocciolo bianco, in grigi. Una tavola di una cella.
fn frost_sheet(blossoms: &Sheet, cell: &mut Cell) -> Sheet<'static> {
    // I toni della famiglia bianca, dal più scuro, diventano i grigi 24–27.
    const GREYS: [u8; 5] = [24, 25, 26, 26, 27];
    const WHITE: u8 = 28 + 3 * 5;
    let (bud_x, bud_y) = (3 * 16, 3 * 16);
    let row_bytes = usize::from(blossoms.bytes_per_row);
    for y in 0..16 {
        for x in 0..16 {
            let byte = (bud_y + y) * row_bytes + (bud_x + x) / 8;
            let bit = 7 - (bud_x + x) % 8;
            let mut colour = 0_u8;
            for plane in 0..8 {
                let source = blossoms.data[blossoms.plane_offset(plane) + byte];
                colour |= ((source >> bit) & 1) << plane;
            }
            let mask = (blossoms.data[blossoms.plane_offset(8) + byte] >> bit) & 1;
            if (WHITE..WHITE + 5).contains(&colour) {
                colour = GREYS[usize::from(colour - WHITE)];
            }
            let (target, target_bit) = (y * 2 + x / 8, 7 - x % 8);
            for plane in 0..8 {
                cell[plane * 32 + target] |= ((colour >> plane) & 1) << target_bit;
            }
            cell[8 * 32 + target] |= mask << target_bit;
        }
    }
    Sheet { width: 16, height: 16, bytes_per_row: 2, depth: 8, cell: (16, 16), data: &[] }
}

/// Il dipinto della stagione, con il kakejiku e l'ema: lo sfondo da cui si ridisegna.
struct Backdrop {
    bit_map: Ptr,
    rast_port: RastPort,
}

impl Backdrop {
    /// Decomprime il dipinto nella BitMap e ci disegna sopra kakejiku ed ema.
    fn paint(&mut self, gfx: Graphics, painting: &Ilbm, season: u8) {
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
        let rast_port = self.rast_port.as_ptr();
        look::decorations(season, |rect, colour| {
            let (x, y) = (u32::try_from(rect.x).unwrap_or(0), u32::try_from(rect.y).unwrap_or(0));
            let (width, height) =
                (u32::try_from(rect.width).unwrap_or(1), u32::try_from(rect.height).unwrap_or(1));
            // SAFETY: la RastPort disegna sulla BitMap dello sfondo; i rettangoli stanno nello
            // schermo (prova `the_decorations_stay_on_the_screen...` in look).
            unsafe {
                gfx.set_a_pen(rast_port, u32::from(colour));
                gfx.rect_fill(rast_port, x, y, x + width - 1, y + height - 1);
            }
        });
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

    /// La prima parola della cella `index` del campo nel piano `plane`.
    fn cell(&self, plane: usize, index: usize) -> *mut u16 {
        let (row, column) = (index / COLUMNS, index % COLUMNS);
        let x = usize::try_from(FIELD.x).unwrap_or(0) / 8 + column * 2;
        let y = usize::try_from(FIELD.y).unwrap_or(0) + row * 16;
        self.planes[plane].wrapping_add(y * self.bytes_per_row + x).cast()
    }

    /// Legge una cella del campo.
    fn read(&self, index: usize) -> field::Words {
        let mut cell = [[0; 16]; field::PLANES];
        for (plane, words) in cell.iter_mut().enumerate() {
            let mut at = self.cell(plane, index);
            for word in words {
                // SAFETY: la cella sta nel campo, dentro la BitMap; le righe sono pari.
                unsafe {
                    *word = at.read();
                    at = at.byte_add(self.bytes_per_row);
                }
            }
        }
        cell
    }

    /// Scrive una cella del campo.
    fn write(&self, index: usize, cell: &field::Words) {
        for (plane, words) in cell.iter().enumerate() {
            let mut at = self.cell(plane, index);
            for word in words {
                // SAFETY: come in `read`; il buffer non è mostrato.
                unsafe {
                    at.write(*word);
                    at = at.byte_add(self.bytes_per_row);
                }
            }
        }
    }
}

/// I posti dei fiori e i fotogrammi di una tavola.
const PLACES: usize = 6;
const FRAMES: usize = 7;

/// Gli sprite della stagione mostrata, pronti da comporre.
struct Tiles {
    blossoms: [Tile; PLACES * FRAMES],
    frost: Tile,
}

impl Tiles {
    /// Ritaglia i fiori della tavola e il bocciolo con la brina.
    fn cut(&mut self, sheet: &Sheet, frost: &Cell) {
        let row_stride = usize::from(sheet.bytes_per_row);
        for (index, tile) in self.blossoms.iter_mut().enumerate() {
            let (frame, place) = (index / PLACES, index % PLACES);
            *tile = Tile::cut(&Source {
                data: sheet.data,
                plane_stride: sheet.plane_size(),
                row_stride,
                start: frame * 16 * row_stride + place * 2,
                mask: sheet.plane_offset(usize::from(sheet.depth)),
            });
        }
        self.frost =
            Tile::cut(&Source { data: frost, plane_stride: 32, row_stride: 2, start: 0, mask: 8 * 32 });
    }
}

impl Art for Tiles {
    fn tile(&self, sprite: Sprite) -> Option<&Tile> {
        match sprite {
            Sprite::Blossom { place, frame } => {
                self.blossoms.get(frame_row(frame) as usize * PLACES + usize::from(place))
            }
            Sprite::Frost => Some(&self.frost),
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

/// Il campo in memoria nostra: il dipinto sotto ogni cella, e che cosa c'è in ogni cella di
/// ciascun buffer, per ridisegnare solo le celle cambiate.
struct Canvas {
    background: [field::Words; field::CELLS],
    cell: field::Words,
    tiles: Tiles,
    drawn: [[Option<Stack>; field::CELLS]; 2],
    ema: [Option<Ema>; 2],
}

/// Un Canvas in memoria allocata: sono 31 KB, troppi per la pila.
struct CanvasMemory(*mut Canvas);

impl CanvasMemory {
    #[allow(clippy::cast_possible_truncation, reason = "sono 31 KB")]
    const SIZE: u32 = core::mem::size_of::<Canvas>() as u32;

    #[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
    fn new() -> Option<Self> {
        let memory = exec::alloc_mem(Self::SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR).cast::<Canvas>();
        if memory.is_null() {
            return None;
        }
        // SAFETY: memoria nostra, azzerata: il fondo a zero va bene, il resto si scrive qui.
        unsafe {
            core::ptr::addr_of_mut!((*memory).drawn).write([[None; field::CELLS]; 2]);
            core::ptr::addr_of_mut!((*memory).ema).write([None; 2]);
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
    previous: u32,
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
    fade: Fade,
    redraw: [bool; 2],
    palette: Palette,
    blossoms: [ChipSheet; 4],
    frost: ChipSheet,
    frost_cell: Cell,
    font: ChipSheet,
    backdrop: Backdrop,
    canvas: CanvasMemory,
    stats: Stats,
    demo: Option<Demo>,
}

/// La dimostrazione: la partita di riferimento, con i suoi pulsanti tick per tick.
struct Demo {
    buttons: u32,
    ticks: u32,
    fingerprint: Fingerprint,
}

#[allow(clippy::cast_ptr_alignment, reason = "AllocMem allinea a 8 byte")]
fn run(task: Ptr, demo: bool) -> i32 {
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
    // La dimostrazione comincia sempre in primavera, per avere ogni volta le stesse immagini.
    let start = if demo { Season::on(0, Date { year: 2026, month: 4, day: 1 }) } else { today(dos) };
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
                fade: Fade::Still,
                redraw: [true; 2],
                palette: Palette::new(),
                blossoms: [ChipSheet::empty(), ChipSheet::empty(), ChipSheet::empty(), ChipSheet::empty()],
                frost: ChipSheet::empty(),
                frost_cell: [0; 9 * 32],
                font: ChipSheet::empty(),
                canvas,
                backdrop: Backdrop { bit_map: core::ptr::null_mut(), rast_port: RastPort::new() },
                stats: Stats::default(),
                demo: demo.then(|| Demo { buttons: BUTTONS_SEED, ticks: 0, fingerprint: Fingerprint::new() }),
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
        if !self.prepare() {
            say(b"HiraHira is out of chip memory.\n\0");
            return RETURN_FAIL;
        }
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
        self.backdrop.rast_port.init(self.gfx, self.backdrop.bit_map);
        self.backdrop.paint(self.gfx, &painting, u8::try_from(self.shown).unwrap_or(0));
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

    /// Le tavole in Chip RAM: i fiori delle quattro stagioni, la brina e il font.
    fn prepare(&mut self) -> bool {
        for season in 0..4 {
            let Some(sheet) = Sheet::parse(assets::blossoms(season)) else {
                return false;
            };
            if !self.blossoms[season].load(self.gfx, &sheet, None) {
                return false;
            }
        }
        let Some(spring) = Sheet::parse(assets::blossoms(0)) else {
            return false;
        };
        let frost = frost_sheet(&spring, &mut self.frost_cell);
        let Some(font) = Sheet::parse(assets::font()) else {
            return false;
        };
        self.frost.load(self.gfx, &frost, Some(&self.frost_cell)) && self.font.load(self.gfx, &font, None)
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
        let events = self.game.step(buttons);
        let mut season_changed = false;
        for event in events.iter() {
            season_changed |= event == Event::SeasonChanged;
            if let Some(demo) = &mut self.demo {
                event.hash(&mut demo.fingerprint);
            }
        }
        self.look.observe(events.iter());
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
    fn fade_step(&mut self, display: &Display) {
        let painting = |season: usize| Ilbm::parse(assets::painting(season));
        self.fade = match self.fade {
            Fade::Still => Fade::Still,
            Fade::Out(frame) if frame <= FADE_FRAMES => {
                if let Some(painting) = painting(self.shown) {
                    let level = 16 - ((frame + 1) * 16 / FADE_FRAMES).min(16);
                    self.palette.fill(painting.colours, PAINTING_FIRST, level);
                    display.load(&self.palette);
                }
                Fade::Out(frame + 1)
            }
            Fade::Out(_) => {
                self.shown = self.target;
                if let Some(painting) = painting(self.shown) {
                    self.backdrop.paint(self.gfx, &painting, u8::try_from(self.shown).unwrap_or(0));
                    self.capture();
                }
                self.redraw = [true; 2];
                Fade::Dark(0)
            }
            Fade::Dark(frame) if frame < 2 => Fade::Dark(frame + 1),
            Fade::Dark(_) => Fade::In(0),
            Fade::In(frame) if frame <= FADE_FRAMES => {
                if let Some(painting) = painting(self.shown) {
                    self.palette.fill(
                        painting.colours,
                        PAINTING_FIRST,
                        ((frame + 1) * 16 / FADE_FRAMES).min(16),
                    );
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

    /// Copia in memoria nostra le celle del campo dal dipinto appena disegnato, e ritaglia i
    /// fiori della stagione.
    fn capture(&mut self) {
        // SAFETY: lo sfondo è una BitMap a 8 piani, finita di disegnare.
        let planes = unsafe { Planes::of(self.backdrop.bit_map) };
        // SAFETY: il Canvas è un'allocazione a parte, non tocca `frost_cell`.
        let canvas = unsafe { &mut *self.canvas.0 };
        for (index, cell) in canvas.background.iter_mut().enumerate() {
            *cell = planes.read(index);
        }
        if let Some(sheet) = Sheet::parse(assets::blossoms(self.shown)) {
            canvas.tiles.cut(&sheet, &self.frost_cell);
        }
    }

    /// Disegna il fotogramma nel buffer di dietro: le celle del campo cambiate dall'ultima volta
    /// in questo buffer, composte dalla CPU, e l'ema se sono cambiati anteprime o punteggio.
    fn draw(&mut self, display: &mut Display) {
        let back = display.back();
        let bit_map = display.bit_map(back);
        let gfx = self.gfx;
        if self.redraw[back] {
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
        let sprites = self.look.sprites(&self.game);
        // L'ema prima: il blitter lavora mentre la CPU compone il campo.
        let ema = Ema::of(sprites.as_slice(), self.game.score());
        let rast_port = display.back_rast_port();
        if self.canvas.get().ema[back] != Some(ema) {
            let corner = (EMA_CHANGING.x as u32, EMA_CHANGING.y as u32);
            let size = (EMA_CHANGING.width as u32, EMA_CHANGING.height as u32);
            // SAFETY: come sopra; il rettangolo sta nello schermo.
            unsafe {
                gfx.blt_bit_map(self.backdrop.bit_map, corner, bit_map, corner, size, graphics::MINTERM_COPY);
            };
            for placed in ema.previews.iter().flatten() {
                self.blit(*placed, self.shown, rast_port);
            }
            self.write_score(rast_port);
            self.canvas.get().ema[back] = Some(ema);
        }
        let stacks = field::stacks(sprites.as_slice());
        // SAFETY: il buffer è una BitMap a 8 piani.
        let planes = unsafe { Planes::of(bit_map) };
        let canvas = self.canvas.get();
        for (index, stack) in stacks.iter().enumerate() {
            if canvas.drawn[back][index] == Some(*stack) {
                continue;
            }
            field::compose(stack, &canvas.background[index], &canvas.tiles, &mut canvas.cell);
            planes.write(index, &canvas.cell);
            canvas.drawn[back][index] = Some(*stack);
        }
        gfx.wait_blit();
    }

    fn blit(&mut self, placed: Placed, season: usize, rast_port: Ptr) {
        let (sheet, column, row) = match placed.sprite {
            Sprite::Blossom { place, frame } => {
                (&mut self.blossoms[season], u32::from(place), frame_row(frame))
            }
            Sprite::Frost => (&mut self.frost, 0, 0),
        };
        let skip = u32::try_from(placed.skip).unwrap_or(0);
        let mask = sheet.mask;
        let bit_map = sheet.bit_map();
        // SAFETY: la tavola è in Chip RAM con la sua maschera; la cella sta nella tavola e lo
        // sprite nello schermo (prove di look).
        unsafe {
            self.gfx.blt_mask_bit_map_rast_port(
                bit_map,
                (column * 16, row * 16 + skip),
                rast_port,
                (u32::try_from(placed.x).unwrap_or(0), u32::try_from(placed.y).unwrap_or(0)),
                (16, 16 - skip),
                mask,
            );
        }
    }

    fn write_score(&mut self, rast_port: Ptr) {
        let Some(metrics) = Metrics::parse(assets::metrics()) else {
            return;
        };
        let mut buffer = [0; 10];
        let text = look::digits(self.game.score(), &mut buffer);
        let mut pen = u32::try_from(SCORE_PEN.0).unwrap_or(0) * 16;
        let top = u32::try_from(SCORE_PEN.1).unwrap_or(0) - u32::from(metrics.baseline);
        let mask = self.font.mask;
        let bit_map = self.font.bit_map();
        for &character in text {
            let Some((corner, advance)) = metrics.glyph(character) else {
                continue;
            };
            let x = (pen + 8) / 16 - u32::from(metrics.origin);
            // SAFETY: il font è in Chip RAM con la sua maschera; la cella sta nella tavola.
            unsafe {
                self.gfx.blt_mask_bit_map_rast_port(
                    bit_map,
                    (u32::from(corner.0), u32::from(corner.1)),
                    rast_port,
                    (x, top),
                    (u32::from(metrics.cell.0), u32::from(metrics.cell.1)),
                    mask,
                );
            }
            pen += u32::from(advance);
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
        if matches!(self.game.phase(), hirahira_core::Phase::Clearing(_) | hirahira_core::Phase::Sweeping) {
            stats.busy_max = stats.busy_max.max(work);
        }
        // Un fotogramma è in ritardo se dal precedente è passato più di un fotogramma e mezzo.
        if stats.previous != 0 && micros(begin.wrapping_sub(stats.previous)) > 30_000 {
            stats.late += 1;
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
    }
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
