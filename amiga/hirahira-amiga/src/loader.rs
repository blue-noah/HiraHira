//! Gli asset delle stagioni dal disco: il dipinto, la tavola dei fiori e i fiori per gli sprite di
//! una stagione, letti da `HiraHira.dat` accanto all'eseguibile ([`crate::assets`]).
//!
//! Nell'eseguibile i quattro dipinti e le loro tavole pesavano 640 KB, e sull'A1200 di serie,
//! senza Fast RAM, stavano tutti in Chip RAM: con lo schermo aperto ne restavano liberi 21 KB.
//! Ora c'è un solo blocco, grande quanto la stagione più grande, che tiene una stagione alla
//! volta: quella da dipingere, e appena dipinta la prossima, letta mentre si gioca.
//!
//! La lettura della prossima non ferma il gioco: si mandano al gestore del file i pacchetti di
//! AmigaDOS, `ACTION_SEEK` e poi `ACTION_READ`, senza aspettare la risposta, e a ogni semiquadro
//! si guarda se è arrivata ([`Loader::poll`]). Il gestore e trackdisk.device lavorano nei loro
//! task, la CPU per il gioco resta quasi tutta. Solo all'inizio, o se la stagione arriva prima
//! della sua lettura, si aspetta ([`Loader::wait`]).
//!
//! Dopo il blocco, la testa del dipinto a schermo, con le sue misure e i suoi colori: serve per
//! tutta la stagione, anche quando nel blocco arriva già la stagione dopo ([`Loader::keep_head`]).

use crate::assets;
use crate::sys::dos::Dos;
use crate::sys::{Ptr, exec, offsets, peek32, poke16, poke32};

const ACTION_READ: u32 = 82;
const ACTION_SEEK: u32 = 1008;
const OFFSET_BEGINNING: u32 = u32::MAX;
/// La misura del messaggio nel pacchetto, per `mn_Length`.
#[allow(clippy::cast_possible_truncation, reason = "68 byte")]
const MESSAGE_LENGTH: u16 = offsets::STANDARD_PACKET_SIZE as u16;
/// I byte della testa di un dipinto, misure e colori senza i pixel: 912 nei dipinti del giardino.
const HEAD_BYTES: u32 = 1024;
/// Dove sta, nella testa, la misura dei pixel compressi.
const PACKED_AT: usize = 20;

/// Che cosa fa il pacchetto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Niente in viaggio.
    Idle,
    /// Si sposta all'inizio della stagione.
    Seek,
    /// Legge la stagione.
    Read,
}

/// Il file dei dati aperto, il pacchetto e il blocco della stagione.
pub struct Loader {
    dos: Dos,
    file: u32,
    port: Ptr,
    packet: Ptr,
    buffer: Ptr,
    size: u32,
    step: Step,
    /// La stagione nel blocco, o in arrivo, e se è arrivata tutta.
    season: Option<usize>,
    ready: bool,
}

/// Perché le stagioni non si leggono.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// Manca il file, o la memoria.
    Open,
    /// Il file è corto o rotto.
    Read,
}

impl Loader {
    /// Apre `HiraHira.dat` nella cartella dell'eseguibile e prepara il blocco, nella memoria che
    /// c'è: la Fast RAM se c'è, se no la Chip RAM.
    pub fn open(dos: Dos) -> Result<Self, Problem> {
        let mut loader = Self {
            dos,
            file: dos.open_old(b"PROGDIR:HiraHira.dat\0"),
            port: exec::create_msg_port(),
            packet: exec::alloc_mem(offsets::STANDARD_PACKET_SIZE, exec::MEMF_PUBLIC | exec::MEMF_CLEAR),
            buffer: core::ptr::null_mut(),
            size: assets::SEASON_BYTES,
            step: Step::Idle,
            season: None,
            ready: false,
        };
        loader.buffer = exec::alloc_mem(loader.size + HEAD_BYTES, exec::MEMF_PUBLIC | exec::MEMF_CLEAR);
        if loader.file == 0 || loader.port.is_null() || loader.packet.is_null() || loader.buffer.is_null() {
            return Err(Problem::Open);
        }
        Ok(loader)
    }

    /// La stagione `season`, tutta nel blocco: quella che arriva, o letta adesso.
    pub fn wait(&mut self, season: usize) -> Result<&[u8], Problem> {
        if self.season != Some(season) {
            self.finish();
            self.start(season);
        }
        while !self.ready {
            if self.step == Step::Idle {
                return Err(Problem::Read);
            }
            // SAFETY: la nostra porta, con il pacchetto in viaggio.
            unsafe { exec::wait_port(self.port) };
            self.poll();
        }
        Ok(self.bytes())
    }

    /// Comincia a leggere la stagione `season`, se non c'è già e non si sta già leggendo altro.
    pub fn start(&mut self, season: usize) {
        if self.step != Step::Idle || self.season == Some(season) {
            return;
        }
        self.season = Some(season);
        self.ready = false;
        self.send(Step::Seek, assets::season_offset(season), OFFSET_BEGINNING);
    }

    /// Se il pacchetto è tornato, il passo dopo.
    pub fn poll(&mut self) {
        if self.step == Step::Idle {
            return;
        }
        // SAFETY: la nostra porta; ci arriva solo il nostro pacchetto.
        if unsafe { exec::get_msg(self.port) }.is_null() {
            return;
        }
        // SAFETY: il pacchetto è tornato: è di nuovo nostro.
        let result = unsafe { peek32(self.packet, offsets::PACKET_RES1) };
        let season = self.season.unwrap_or(0);
        match self.step {
            Step::Seek if result != u32::MAX => {
                self.send(Step::Read, self.buffer as u32, assets::season_bytes(season));
            }
            Step::Read if result == assets::season_bytes(season) => {
                self.step = Step::Idle;
                self.ready = true;
            }
            _ => {
                self.step = Step::Idle;
                self.season = None;
            }
        }
    }

    /// Aspetta che il pacchetto in viaggio torni, senza cominciare altro.
    fn finish(&mut self) {
        while self.step != Step::Idle {
            // SAFETY: la nostra porta, con il pacchetto in viaggio.
            unsafe { exec::wait_port(self.port) };
            self.poll();
        }
    }

    /// Manda il pacchetto per il passo `step`, con i due argomenti dopo il file.
    fn send(&mut self, step: Step, second: u32, third: u32) {
        let packet = self.packet;
        // SAFETY: il file è aperto: dal BPTR il FileHandle, con la porta del gestore e il suo
        // argomento; il pacchetto è nostro e non è in viaggio.
        unsafe {
            let handle = (self.file << 2) as Ptr;
            let handler = peek32(handle, offsets::FILE_HANDLE_TYPE) as Ptr;
            poke32(packet, offsets::MESSAGE_NAME, packet.add(offsets::PACKET) as u32);
            poke32(packet, offsets::MESSAGE_REPLY_PORT, self.port as u32);
            poke16(packet, offsets::MESSAGE_LENGTH, MESSAGE_LENGTH);
            poke32(packet, offsets::PACKET_LINK, packet as u32);
            poke32(packet, offsets::PACKET_PORT, self.port as u32);
            let action = if step == Step::Seek { ACTION_SEEK } else { ACTION_READ };
            poke32(packet, offsets::PACKET_TYPE, action);
            poke32(packet, offsets::PACKET_ARG1, peek32(handle, offsets::FILE_HANDLE_ARG1));
            poke32(packet, offsets::PACKET_ARG2, second);
            poke32(packet, offsets::PACKET_ARG3, third);
            self.step = step;
            exec::put_msg(handler, packet);
        }
    }

    /// I byte della stagione nel blocco, senza legarli al prestito del caricatore.
    ///
    /// # Safety
    ///
    /// La stagione è arrivata ([`Loader::wait`]) e i byte non si usano più dopo il prossimo
    /// [`Loader::start`] o [`Loader::wait`], che scrivono nel blocco.
    pub unsafe fn season(&self) -> &'static [u8] {
        let bytes = self.bytes();
        // SAFETY: il blocco vive quanto il caricatore; il resto lo promette chi chiama.
        unsafe { core::slice::from_raw_parts(bytes.as_ptr(), bytes.len()) }
    }

    /// Copia dopo il blocco i primi `length` byte della stagione, la testa del suo dipinto, con
    /// la misura dei pixel a zero: i pixel non vengono con lei. Falso se la testa non ci sta.
    pub fn keep_head(&mut self, length: usize) -> bool {
        if length > HEAD_BYTES as usize || length < PACKED_AT + 4 || self.bytes().len() < length {
            return false;
        }
        // SAFETY: il blocco è nostro, lungo `size` più la testa, e nessun pacchetto ci scrive:
        // la stagione è arrivata e ha almeno `length` byte.
        unsafe {
            let head = self.buffer.add(self.size as usize);
            core::ptr::copy_nonoverlapping(self.buffer, head, length);
            head.add(PACKED_AT).cast::<[u8; 4]>().write([0; 4]);
        }
        true
    }

    /// La testa del dipinto a schermo, da [`Loader::keep_head`].
    #[must_use]
    pub fn head(&self) -> &[u8] {
        // SAFETY: la testa dopo il blocco, nostra; i pacchetti scrivono solo nel blocco.
        unsafe { core::slice::from_raw_parts(self.buffer.add(self.size as usize), HEAD_BYTES as usize) }
    }

    fn bytes(&self) -> &[u8] {
        let length = self.season.map_or(0, assets::season_bytes);
        // SAFETY: il blocco è nostro, lungo `size`, e nessun pacchetto ci scrive.
        unsafe { core::slice::from_raw_parts(self.buffer, length.min(self.size) as usize) }
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.finish();
        // SAFETY: tutto nostro, nessun pacchetto in viaggio.
        unsafe {
            if self.file != 0 {
                self.dos.close(self.file);
            }
            if !self.buffer.is_null() {
                exec::free_mem(self.buffer, self.size + HEAD_BYTES);
            }
            if !self.packet.is_null() {
                exec::free_mem(self.packet, offsets::STANDARD_PACKET_SIZE);
            }
            if !self.port.is_null() {
                exec::delete_msg_port(self.port);
            }
        }
    }
}
