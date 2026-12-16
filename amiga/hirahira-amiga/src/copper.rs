//! La lista del copper del gioco: i colori che il sistema non carica e quelli che cambiano lungo
//! lo schermo. È una `UCopList` di sistema ([`crate::display`]); qui c'è il programma, senza
//! chiamate, e si prova sul Mac.
//!
//! **Lo schermo ha 64 colori su 6 piani**, e il dipinto ne vede di più: due gruppi di 16, A nei
//! colori 32–47 e B in 48–63, che il copper ricarica a turno ogni [`BAND_ROWS`] righe di quadro
//! (16 righe di semiquadro). Ogni gruppo vive due fasce, 64 righe, e ogni fascia vede 32 colori
//! del dipinto: in tutto [`SETS`] insiemi da 16 colori. L'insieme 0 vive solo nella prima fascia,
//! nel posto B; l'insieme k ≥ 1 si carica all'inizio della fascia k − 1, nel posto A se k − 1 è
//! pari e in B se è dispari ([`slot_of_set`]). Nelle prime righe di una fascia il gruppo che si
//! ricarica non si usa: lo ha già deciso la quantizzazione di `hirahira_assets`.
//!
//! **Un colore a 24 bit** si scrive in due volte, con `BPLCON3`: il banco di 32 colori e `LOCT`
//! a zero per i quattro bit alti di ogni canale, poi `LOCT` a uno per i quattro bassi ([`split`]).
//!
//! **Cosa carica la lista in cima**, prima della prima riga del campo: i puntatori dei canali
//! alle loro catene con la riga finta, `BPLCON4` con i banchi degli sprite, i colori della prima
//! fascia, gli 8 colori dello sboccio (24–31) e i due banchi degli sprite (224–255): con 6 piani
//! la lista di sistema carica solo i colori 0–63. Poi, a ogni fascia, il gruppo che cambia, e i
//! posti per cambiare il banco di `BPLCON4` della coppia che cade ([`ENTRIES`], [`Program::pair`]).
//! Dopo il campo i banchi dei fiori, 64–175: servono solo agli sprite della coppia, nel campo, e i
//! registri li tengono fino al semiquadro dopo.
//!
//! **I banchi della coppia** cambiano riga per riga, anche a metà riga: ogni fiore prende i colori
//! dal suo banco, e due fiori diversi sulle stesse righe si dividono la riga in un punto vuoto tra
//! loro, sulla griglia di 8 pixel del copper ([`Plan`]). All'inizio di ogni posto di [`SPLITS`] la
//! lista ha un `MOVE` di `BPLCON4` per l'inizio della riga; nelle due righe della ricarica di una
//! fascia, dentro la ricarica, tre posti fissi, attesa e `MOVE`, per il punto della prima riga,
//! l'inizio della seconda e il suo punto ([`RELOAD_CUTS`]); poi un salto, `COP2LC` e `COPJMP2`, a
//! un blocco fuori dalla lista con gli altri cambi del posto, che torna con un altro salto. Senza
//! cambi il salto va a un blocco che torna e basta. Blocchi e ritorni sono del gioco
//! ([`crate::display`]), qui c'è solo dove stanno i salti ([`Instruction::Jump`]) e dove tornano
//! ([`Program::resume`]): il blocco dell'ultimo posto prima della riga 256 del fascio torna
//! all'attesa della riga 255, perché le attese dopo hanno solo gli 8 bit bassi della riga.
//!
//! **Il tempo del copper**: ogni istruzione prende [`CLOCKS_PER_INSTRUCTION`] colour clock con 6
//! piani hires, e un `MOVE` dopo un'attesa cambia il pixel della posizione dell'attesa (misurato in
//! Copperline: 0 ± 1 pixel). [`Program::pair`] rifà il conto per ogni cambio, e dice quanti
//! arrivano dopo il loro ultimo pixel.
//!
//! **Le dissolvenze** cambiano i valori delle istruzioni, non le istruzioni: [`Program::colour`]
//! dice quali istruzioni portano un colore, e il gioco le riscrive nella lista che non è sullo
//! schermo, poi le scambia ([`crate::display`]). Così nessuna fascia resta a metà.

/// Le righe di quadro di una fascia.
pub const BAND_ROWS: usize = 32;
/// Le fasce dello schermo, alto 512 righe.
pub const BANDS: usize = 16;
/// Gli insiemi di colori del dipinto: uno in più delle fasce.
pub const SETS: usize = BANDS + 1;
/// I colori di un gruppo.
pub const GROUP: usize = 16;
/// Il primo colore del dipinto: il gruppo A, poi B.
pub const PAINTING_FIRST: usize = 32;
/// I colori riservati allo sboccio.
pub const BLOOM_FIRST: usize = 24;
/// Quanti colori ha lo sboccio.
pub const BLOOM_COUNT: usize = 8;
/// Il primo colore dei banchi degli sprite: 224–239 per i pari da soli, 240–255 per i dispari e
/// per quelli uniti.
pub const SPRITE_FIRST: usize = 224;
/// I colori dei due banchi degli sprite.
pub const SPRITE_COUNT: usize = 32;
/// Il primo colore dei banchi dei fiori, uno per fiore della stagione: 16 colori l'uno, con il
/// primo trasparente.
pub const FLOWER_FIRST: usize = 64;
/// I banchi dei fiori: i sei posti e la brina.
pub const FLOWER_BANKS: usize = 7;
/// I colori dei banchi dei fiori, trasparenti compresi.
pub const FLOWER_COUNT: usize = 16 * FLOWER_BANKS;
/// Le righe di semiquadro da cui `BPLCON4` può cambiare banco per la coppia che cade: l'inizio
/// di ogni fascia, e la prima riga oltre la 255 del fascio (lo schermo comincia alla 44), dove
/// la lista aspetta l'ultima riga prima di contare da zero.
pub const SPLITS: [u16; BANDS + 1] = {
    let mut lines = [0; BANDS + 1];
    let mut band = 0;
    let mut at = 0;
    while band < BANDS {
        #[allow(clippy::cast_possible_truncation, reason = "righe di semiquadro")]
        let line = (band * BAND_ROWS / 2) as u16;
        if line > WRAP_LINE && at == band {
            lines[at] = WRAP_LINE;
            at += 1;
        }
        lines[at] = line;
        at += 1;
        band += 1;
    }
    lines
};
/// La riga di semiquadro dello schermo che è la 256 del fascio, con lo schermo PAL in cima.
pub const WRAP_LINE: u16 = 256 - 44;
/// La riga dopo il campo: da qui il copper carica i banchi dei fiori, che servono solo nel campo e
/// restano nei registri fino al semiquadro dopo.
pub const FLOWER_LINE: u16 = 248;
/// I posti della coppia, uno per riga di [`SPLITS`].
pub const ENTRIES: usize = BANDS + 1;
/// Le istruzioni della ricarica di un gruppo: `BPLCON3`, i 16 colori alti, `BPLCON3` con `LOCT`, i
/// 16 bassi e `BPLCON3` di base.
pub const RELOAD_MOVES: usize = 3 + 2 * GROUP;
/// Dopo quante istruzioni della ricarica stanno i tre posti fissi della coppia: il punto della
/// prima riga della fascia, l'inizio della seconda e il suo punto. Contati con
/// [`CLOCKS_PER_INSTRUCTION`]: il primo arriva prima del colour clock 108 (il primo punto possibile,
/// 8 pixel dopo un fiore all'orlo sinistro del campo), il secondo prima del primo pixel della riga
/// dopo anche se il primo punto è all'orlo destro, e la ricarica finisce prima del primo pixel
/// della terza riga, che è la prima a usarla.
pub const RELOAD_CUTS: [usize; 3] = [7, 21, 24];
/// I colour clock di un'istruzione del copper con 6 piani hires: misurati, 8 per `MOVE`.
pub const CLOCKS_PER_INSTRUCTION: i32 = 8;
/// I colour clock in più di un salto, mentre il copper legge dal nuovo indirizzo.
pub const JUMP_CLOCKS: i32 = 8;
/// I colour clock di una riga PAL.
pub const LINE_CLOCKS: i32 = 227;
/// Da dove si vede un `MOVE` di `BPLCON4` dopo un'attesa al colour clock `at` della riga: dal
/// pixel hires dello schermo `4 * at - SWITCH_ORIGIN`. Il `MOVE` scrive 4 colour clock dopo
/// l'attesa, e il banco nuovo arriva 2 colour clock dopo il pixel di quel momento: misurato in
/// Copperline con la cattura VCD dei registri e lo schermo dello stesso semiquadro.
pub const SWITCH_ORIGIN: i32 = 248;
/// I cambi di banco della coppia in un semiquadro, al più.
pub const MAX_CHANGES: usize = 64;

/// I registri del chipset, come offset da `$DFF000` (la `UCopList` li vuole così).
pub mod registers {
    /// `BPLCON3`: banco dei colori, `LOCT`, risoluzione degli sprite.
    pub const BPLCON3: u16 = 0x106;
    /// `BPLCON4`: i banchi dei colori degli sprite.
    pub const BPLCON4: u16 = 0x10C;
    /// `COLOR00`: il primo dei 32 registri del banco scelto.
    pub const COLOR00: u16 = 0x180;
    /// `SPR0PTH`: i puntatori dei canali, quattro byte l'uno.
    pub const SPR0PTH: u16 = 0x120;
    /// `SPR0POS`: posizione e controllo dei canali, otto byte l'uno.
    pub const SPR0POS: u16 = 0x140;
    /// `FMODE`: quante parole il chipset legge per ogni accesso ai bitplane e agli sprite.
    pub const FMODE: u16 = 0x1FC;
    /// `NO-OP`: un registro che non fa niente.
    pub const NO_OP: u16 = 0x1FE;
    /// `COP2LCH` e `COP2LCL`: dove salta il copper con `COPJMP2`.
    pub const COP2LCH: u16 = 0x084;
    /// La metà bassa di `COP2LC`.
    pub const COP2LCL: u16 = 0x086;
    /// `COPJMP2`: scriverci fa saltare il copper a `COP2LC`.
    pub const COPJMP2: u16 = 0x08A;
}

/// I bit di `FMODE` degli sprite larghi 64: `SPR32` e `SPAGEM`.
pub const FMODE_WIDE_SPRITES: u16 = 0x000C;

/// `BPLCON3` di base: `PF2OF` al valore di sistema (3) e gli sprite hires, `SPRES` = 10.
pub const BPLCON3_BASE: u16 = 0x0C00 | 0x0080;
/// `LOCT`: le scritture dei colori cambiano i quattro bit bassi.
const LOCT: u16 = 0x0200;
/// `BPLCON4`: gli sprite pari da 224, i dispari e gli uniti da 240.
pub const BPLCON4_BANKS: u16 = 0x00EF;
const _: () = assert!(BPLCON4_BANKS as usize == (SPRITE_FIRST >> 4 << 4) | ((SPRITE_FIRST + 16) >> 4));

/// `BPLCON4` con gli sprite pari da 224 e i dispari e gli uniti dal banco del fiore `kind`.
#[must_use]
pub const fn flower_bplcon4(kind: usize) -> u16 {
    #[allow(clippy::cast_possible_truncation, reason = "sedici banchi")]
    let odd = ((FLOWER_FIRST / 16 + kind % FLOWER_BANKS) & 15) as u16;
    (BPLCON4_BANKS & 0xF0) | odd
}

/// Un'istruzione della lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instruction {
    /// Aspetta la riga `line` di semiquadro del ViewPort, dal colour clock `at`, pari: 0 per
    /// l'inizio della riga.
    Wait {
        /// La riga di semiquadro.
        line: u16,
        /// Il colour clock.
        at: u8,
    },
    /// Scrive `value` nel registro `register`.
    Move {
        /// Il registro, da `$DFF000`.
        register: u16,
        /// Il valore.
        value: u16,
    },
    /// Scrive in `COP2LCL` la metà bassa del blocco del posto `entry` della coppia, diversa per
    /// ognuna delle due liste vere ([`Program::set_jumps`]).
    Jump {
        /// Il posto.
        entry: u8,
    },
}

/// Il posto di una riga di [`SPLITS`] per i banchi della coppia: le sue istruzioni.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// La riga di semiquadro.
    pub line: u16,
    /// Il `MOVE` di `BPLCON4` dopo l'attesa della riga: l'inizio della riga.
    pub start: u16,
    /// Se la riga è la prima di una fascia, con la ricarica di un gruppo.
    pub reload: bool,
    /// I tre posti fissi dentro la ricarica, attesa e `MOVE` di `BPLCON4`.
    pub slots: [(u16, u16); 3],
    /// Il primo dei tre `MOVE` del salto: `COP2LCH`, `COP2LCL` e `COPJMP2`. Il ritorno è
    /// all'istruzione dopo.
    pub hook: u16,
}

/// Un cambio di banco della coppia, nel semiquadro.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// La riga di semiquadro del ViewPort.
    pub line: u16,
    /// Il colour clock dell'attesa, pari: 0 all'inizio della riga, prima di ogni pixel.
    pub at: u8,
    /// Il valore di `BPLCON4`.
    pub value: u16,
    /// L'ultimo pixel hires dello schermo da cui il banco nuovo può cominciare senza sbagliare un
    /// pixel del fiore che lo usa.
    pub limit: i16,
}

/// I banchi della coppia lungo un semiquadro: le righe in cui si vede, la prima e l'ultima, e i
/// cambi in ordine, il primo all'inizio della prima riga. Fuori da quelle righe `BPLCON4` può
/// avere qualunque banco: lì la lista resta com'è, e un semiquadro dopo l'altro si riscrive poco.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// La prima e l'ultima riga di semiquadro in cui si vede un fiore della coppia.
    pub lines: (u16, u16),
    /// I cambi, per riga e colour clock.
    pub changes: [Change; MAX_CHANGES],
    /// Quanti cambi.
    pub len: usize,
    /// Le righe in cui due fiori diversi non lasciano un punto della griglia tra loro: lì uno dei
    /// due ha i colori dell'altro.
    pub blind: u16,
}

impl Plan {
    /// Nessun fiore e nessun cambio.
    pub const EMPTY: Self = Self {
        lines: (1, 0),
        changes: [Change { line: 0, at: 0, value: 0, limit: 0 }; MAX_CHANGES],
        len: 0,
        blind: 0,
    };

    /// Un banco solo, `value`, nelle righe `lines`.
    #[must_use]
    pub const fn single(lines: (u16, u16), value: u16) -> Self {
        let mut plan = Self::EMPTY;
        plan.make_single(lines, value);
        plan
    }

    /// Diventa un banco solo, `value`, nelle righe `lines`.
    pub const fn make_single(&mut self, lines: (u16, u16), value: u16) {
        self.lines = lines;
        self.changes[0] = Change { line: lines.0, at: 0, value, limit: i16::MAX };
        self.len = 1;
        self.blind = 0;
    }

    /// I cambi.
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes[..self.len.min(MAX_CHANGES)]
    }

    /// Torna senza fiori né cambi, senza copiare i cambi.
    pub const fn clear(&mut self) {
        self.lines = Self::EMPTY.lines;
        self.len = 0;
        self.blind = 0;
    }

    /// Diventa uguale a `other` per [`Plan::same`], copiando solo i cambi che ci sono: tutto il
    /// piano sono più di 1000 byte.
    pub fn copy_from(&mut self, other: &Self) {
        let changes = other.changes();
        self.changes[..changes.len()].copy_from_slice(changes);
        (self.lines, self.len, self.blind) = (other.lines, changes.len(), other.blind);
    }

    /// Se dice gli stessi banchi di `other`: le righe e i cambi, senza quelli oltre la fine.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self.lines == other.lines && self.blind == other.blind && self.changes() == other.changes()
    }

    /// Aggiunge un cambio: falso se non c'è posto.
    pub fn push(&mut self, change: Change) -> bool {
        let Some(slot) = self.changes.get_mut(self.len) else {
            return false;
        };
        *slot = change;
        self.len += 1;
        true
    }
}

/// Dove [`Program::pair`] ha messo i cambi: per ogni posto quelli del suo blocco, come intervallo
/// dei cambi del piano, e quanti arrivano tardi per il conto del tempo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// I cambi del blocco di ogni posto.
    pub blocks: [(u8, u8); ENTRIES],
    /// I cambi che il copper fa dopo il loro ultimo pixel.
    pub late: u16,
}

/// I quattro bit alti e i quattro bassi di ogni canale di un colore, come li vogliono i registri
/// AGA: `0RGB` per ciascuna metà.
#[must_use]
pub const fn split(rgb: [u8; 3]) -> (u16, u16) {
    let [red, green, blue] = rgb;
    let high = ((red as u16 >> 4) << 8) | ((green as u16 >> 4) << 4) | (blue as u16 >> 4);
    let low = ((red as u16 & 15) << 8) | ((green as u16 & 15) << 4) | (blue as u16 & 15);
    (high, low)
}

/// Il posto, 0 per A e 1 per B, in cui sta l'insieme `set`.
#[must_use]
pub const fn slot_of_set(set: usize) -> usize {
    if set == 0 { 1 } else { (set - 1) % 2 }
}

/// Il colore dello schermo del posto `slot` e del colore `index` del gruppo.
#[must_use]
pub const fn colour_of(slot: usize, index: usize) -> usize {
    PAINTING_FIRST + slot * GROUP + index
}

/// I due insiemi che si vedono nella fascia `band`, nel posto A e nel posto B.
#[must_use]
pub const fn sets_in_band(band: usize) -> [usize; 2] {
    let newest = band + 1;
    let other = band;
    if slot_of_set(newest) == 0 { [newest, other] } else { [other, newest] }
}

/// Le istruzioni di un colore: quella dei bit alti e quella dei bassi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slots {
    /// L'indice dell'istruzione con i bit alti.
    pub high: u16,
    /// L'indice dell'istruzione con i bit bassi.
    pub low: u16,
}

/// Le righe di semiquadro di [`Program::banked_lines`].
pub const BANKED_LINES: usize = 320;

/// Le istruzioni al più.
pub const MAX_INSTRUCTIONS: usize = 1100;

/// Che cosa porta il colore di un'istruzione.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// Il colore `index` dell'insieme `set` del dipinto.
    Painting {
        /// L'insieme.
        set: usize,
        /// Il colore nel gruppo.
        index: usize,
    },
    /// Il colore `index` dello schermo, fuori dal dipinto: lo sboccio e i banchi degli sprite.
    Screen(usize),
}

/// Il programma intero, con dove sta ogni colore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    instructions: [Instruction; MAX_INSTRUCTIONS],
    len: usize,
    painting: [[Slots; GROUP]; SETS],
    screen: [Slots; BLOOM_COUNT + SPRITE_COUNT + FLOWER_COUNT],
    /// I posti della coppia, uno per riga di [`SPLITS`].
    entries: [Entry; ENTRIES],
    /// La metà bassa dell'indirizzo a cui salta ogni posto, nella lista vera 0 e nella 1: il suo
    /// blocco, o il suo ritorno se non ha cambi ([`crate::display`]).
    jumps: [[u16; ENTRIES]; 2],
    /// L'istruzione prima della quale la lista vera aspetta la riga 255, per lo schermo che
    /// comincia alla riga del fascio `.0`: calcolata una volta.
    wrap: (u16, usize),
}

/// I puntatori e la riga finta di un canale degli sprite, scritti in cima.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Channel {
    /// Il numero del canale, da 0 a 7.
    pub number: u16,
    /// L'indirizzo della sua catena in Chip RAM.
    pub chain: u32,
    /// Le parole di controllo della riga finta.
    pub control: (u16, u16),
}

impl Program {
    /// Il programma vuoto: un valore costante, che si copia senza passare dalla pila.
    pub const EMPTY: Self = Self {
        instructions: [Instruction::Wait { line: 0, at: 0 }; MAX_INSTRUCTIONS],
        len: 0,
        painting: [[Slots { high: 0, low: 0 }; GROUP]; SETS],
        screen: [Slots { high: 0, low: 0 }; BLOOM_COUNT + SPRITE_COUNT + FLOWER_COUNT],
        entries: [Entry { line: 0, start: 0, reload: false, slots: [(0, 0); 3], hook: 0 }; ENTRIES],
        jumps: [[0; ENTRIES]; 2],
        wrap: (0, 0),
    };

    /// Il programma per questi canali degli sprite, con i colori tutti neri.
    #[must_use]
    pub fn new(channels: &[Channel]) -> Self {
        let mut program = Self::EMPTY;
        program.rebuild(channels);
        program
    }

    /// Rifà il programma sul posto per questi canali degli sprite, con i colori tutti neri. Sul
    /// posto perché è grande, circa 7 KB: una copia in più sulla pila la sfonda.
    pub fn rebuild(&mut self, channels: &[Channel]) {
        let program = self;
        program.len = 0;
        program.wrap = (0, 0);
        program.wait(0);
        // Il posto di `FMODE`, che resta un `NO-OP` finché non serve ([`Program::widen_sprites`]).
        program.push(Instruction::Move { register: registers::NO_OP, value: 0 });
        // Prima i canali: il DMA legge la riga finta poche righe più sotto.
        program.push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
        for channel in channels {
            let pointer = registers::SPR0PTH + 4 * channel.number;
            #[allow(clippy::cast_possible_truncation, reason = "le due metà dell'indirizzo")]
            {
                program.push(Instruction::Move { register: pointer, value: (channel.chain >> 16) as u16 });
                program.push(Instruction::Move { register: pointer + 2, value: channel.chain as u16 });
            }
            let position = registers::SPR0POS + 8 * channel.number;
            program.push(Instruction::Move { register: position, value: channel.control.0 });
            program.push(Instruction::Move { register: position + 2, value: channel.control.1 });
        }
        // La prima fascia: i due insiemi dei posti A e B, nel banco 1.
        let [first_a, first_b] = sets_in_band(0);
        program.bank(1, |program, high| {
            for (slot, set) in [first_a, first_b].into_iter().enumerate() {
                for index in 0..GROUP {
                    let at = program.colour_move(slot * GROUP + index);
                    program.note(Colour::Painting { set, index }, at, high);
                }
            }
        });
        // Lo sboccio, nel banco 0, poi gli sprite: si vedono solo dalla riga del campo.
        program.bank(0, |program, high| {
            for index in BLOOM_FIRST..BLOOM_FIRST + BLOOM_COUNT {
                let at = program.colour_move(index);
                program.note(Colour::Screen(index), at, high);
            }
        });
        program.bank(SPRITE_FIRST / 32, |program, high| {
            for index in SPRITE_FIRST..SPRITE_FIRST + SPRITE_COUNT {
                let at = program.colour_move(index % 32);
                program.note(Colour::Screen(index), at, high);
            }
        });
        // I posti della coppia: l'attesa della riga e il banco all'inizio della riga; nelle fasce
        // la ricarica del posto del loro insieme nuovo, con dentro i tre posti fissi; poi il salto.
        for (entry, line) in SPLITS.into_iter().enumerate() {
            let band = usize::from(line) / (BAND_ROWS / 2);
            let reload = line > 0 && usize::from(line) == band * BAND_ROWS / 2;
            program.wait(line);
            let start =
                program.push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
            let mut slots = [(0, 0); 3];
            if reload {
                let set = band + 1;
                let mut cut = 0;
                for (index, (instruction, colour)) in reload_moves(set).into_iter().enumerate() {
                    if let Some(slot) = slots.get_mut(cut)
                        && RELOAD_CUTS[cut] == index
                    {
                        let wait = program.push(Instruction::Wait { line, at: 0 });
                        let switch = program
                            .push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
                        *slot = (wait, switch);
                        cut += 1;
                    }
                    let at = program.push(instruction);
                    if let Some((colour, high)) = colour {
                        program.note(colour, at, high);
                    }
                }
            }
            let hook = program.push(Instruction::Move { register: registers::COP2LCH, value: 0 });
            #[allow(clippy::cast_possible_truncation, reason = "18 posti")]
            program.push(Instruction::Jump { entry: entry as u8 });
            program.push(Instruction::Move { register: registers::COPJMP2, value: 0 });
            program.entries[entry] = Entry { line, start, reload, slots, hook };
        }
        // Dopo il campo i banchi dei fiori, quattro banchi di 32 colori di `BPLCON3`.
        program.wait(FLOWER_LINE);
        for bank in FLOWER_FIRST / 32..(FLOWER_FIRST + FLOWER_COUNT).div_ceil(32) {
            program.bank(bank, |program, high| {
                let colours = (bank * 32..bank * 32 + 32).filter(|index| {
                    (FLOWER_FIRST..FLOWER_FIRST + FLOWER_COUNT).contains(index) && index % 16 != 0
                });
                for index in colours {
                    let at = program.colour_move(index % 32);
                    program.note(Colour::Screen(index), at, high);
                }
            });
        }
    }

    fn push(&mut self, instruction: Instruction) -> u16 {
        let at = self.len;
        if let Some(slot) = self.instructions.get_mut(at) {
            *slot = instruction;
            self.len += 1;
        }
        u16::try_from(at).unwrap_or(u16::MAX)
    }

    fn wait(&mut self, line: u16) {
        self.push(Instruction::Wait { line, at: 0 });
    }

    fn colour_move(&mut self, register: usize) -> u16 {
        #[allow(clippy::cast_possible_truncation, reason = "32 registri")]
        self.push(Instruction::Move { register: registers::COLOR00 + 2 * (register % 32) as u16, value: 0 })
    }

    /// I colori di un banco: prima i bit alti, con `LOCT` a zero, poi i bassi, poi `BPLCON3` di
    /// base.
    fn bank(&mut self, bank: usize, mut colours: impl FnMut(&mut Self, bool)) {
        #[allow(clippy::cast_possible_truncation, reason = "otto banchi")]
        let select = BPLCON3_BASE | ((bank as u16 & 7) << 13);
        self.push(Instruction::Move { register: registers::BPLCON3, value: select });
        colours(self, true);
        self.push(Instruction::Move { register: registers::BPLCON3, value: select | LOCT });
        colours(self, false);
        self.push(Instruction::Move { register: registers::BPLCON3, value: BPLCON3_BASE });
    }

    fn note(&mut self, colour: Colour, at: u16, high: bool) {
        let slots = match colour {
            Colour::Painting { set, index } => &mut self.painting[set][index],
            Colour::Screen(index) => {
                let at = if index >= SPRITE_FIRST {
                    BLOOM_COUNT + index - SPRITE_FIRST
                } else if index >= FLOWER_FIRST {
                    BLOOM_COUNT + SPRITE_COUNT + index - FLOWER_FIRST
                } else {
                    index - BLOOM_FIRST
                };
                &mut self.screen[at]
            }
        };
        if high {
            slots.high = at;
        } else {
            slots.low = at;
        }
    }

    /// Copia da `other` i valori di tutti i colori.
    pub fn copy_colours(&mut self, other: &Self) {
        let painting = (0..SETS).flat_map(|set| (0..GROUP).map(move |index| Colour::Painting { set, index }));
        for colour in painting.chain(screen_colours()) {
            if let (Some(mine), Some(theirs)) = (self.colour(colour), other.colour(colour)) {
                for (at, from) in [(mine.high, theirs.high), (mine.low, theirs.low)] {
                    let value = other.value(from);
                    if let Some(Instruction::Move { value: slot, .. }) =
                        self.instructions.get_mut(usize::from(at))
                    {
                        *slot = value;
                    }
                }
            }
        }
    }

    /// Fa scrivere in cima `FMODE` come lo scrive il sistema, `system`, ma con gli sprite larghi
    /// 64. Serve con la Kickstart 3.1: lì il puntatore largo 64 della finestra non basta, e il
    /// sistema lascia gli sprite larghi 16 (`FMODE` 3), che leggono le nostre catene a 64 bit
    /// come un pezzo vuoto. I bit dei bitplane restano quelli del sistema.
    pub fn widen_sprites(&mut self, system: u16) {
        let wide = Instruction::Move { register: registers::FMODE, value: system | FMODE_WIDE_SPRITES };
        if let Some(slot) = self.instructions.iter_mut().take(self.len).find(|instruction| {
            matches!(instruction, Instruction::Move { register: registers::NO_OP | registers::FMODE, .. })
        }) {
            *slot = wide;
        }
    }

    /// Le istruzioni, in ordine.
    #[must_use]
    pub fn instructions(&self) -> &[Instruction] {
        &self.instructions[..self.len]
    }

    /// Le istruzioni che portano un colore; nulla se il colore non è nella lista.
    #[must_use]
    pub fn colour(&self, colour: Colour) -> Option<Slots> {
        match colour {
            Colour::Painting { set, index } => self.painting.get(set)?.get(index).copied(),
            Colour::Screen(index @ BLOOM_FIRST..32) => self.screen.get(index - BLOOM_FIRST).copied(),
            Colour::Screen(index @ SPRITE_FIRST..256) => {
                self.screen.get(BLOOM_COUNT + index - SPRITE_FIRST).copied()
            }
            Colour::Screen(index @ FLOWER_FIRST..SPRITE_FIRST)
                if index < FLOWER_FIRST + FLOWER_COUNT && index % 16 != 0 =>
            {
                self.screen.get(BLOOM_COUNT + SPRITE_COUNT + index - FLOWER_FIRST).copied()
            }
            Colour::Screen(_) => None,
        }
    }

    /// Mette il colore `rgb` nelle sue istruzioni.
    pub fn set(&mut self, colour: Colour, rgb: [u8; 3]) {
        let Some(slots) = self.colour(colour) else {
            return;
        };
        let (high, low) = split(rgb);
        for (at, value) in [(slots.high, high), (slots.low, low)] {
            if let Some(Instruction::Move { value: slot, .. }) = self.instructions.get_mut(usize::from(at)) {
                *slot = value;
            }
        }
    }

    /// Le righe di semiquadro, dalla prima del ViewPort, in cui `BPLCON3` può avere un banco
    /// diverso dal primo o `LOCT`: lì una scrittura della CPU in `COLOR00` cambierebbe un altro
    /// colore. Un bit per riga, fino a [`BANKED_LINES`]; ogni riga ha al più `moves_per_line`
    /// istruzioni del copper, e si segna anche la riga prima.
    #[must_use]
    pub fn banked_lines(&self, moves_per_line: u16) -> [u32; BANKED_LINES / 32] {
        let mut lines = [0; BANKED_LINES / 32];
        let mut mark = |line: u16| {
            if let Some(word) = lines.get_mut(usize::from(line) / 32) {
                *word |= 1 << (line % 32);
            }
        };
        let (mut line, mut moves, mut banked) = (0, 0, false);
        for instruction in self.instructions() {
            match *instruction {
                Instruction::Wait { line: next, .. } => (line, moves) = (next, 0),
                Instruction::Jump { .. } => moves += 1,
                Instruction::Move { register, value } => {
                    let now = line + moves / moves_per_line.max(1);
                    moves += 1;
                    if banked {
                        mark(now);
                    }
                    if register == registers::BPLCON3 {
                        banked = value != BPLCON3_BASE;
                        if banked {
                            mark(now.saturating_sub(1));
                            mark(now);
                        }
                    }
                }
            }
        }
        lines
    }

    /// Punta il canale `channel`, nell'ordine di [`Self::rebuild`], alla catena in `address`: le due
    /// istruzioni cambiate e i loro valori nuovi, da riscrivere nelle liste vere.
    pub fn point(&mut self, channel: usize, address: u32) -> [(u16, u16); 2] {
        #[allow(clippy::cast_possible_truncation, reason = "le due metà dell'indirizzo")]
        let halves = [(address >> 16) as u16, address as u16];
        // Dopo l'attesa, il posto di `FMODE` e `BPLCON4`.
        let first = 3 + 4 * channel;
        core::array::from_fn(|half| {
            let at = u16::try_from(first + half).unwrap_or(u16::MAX);
            if let Some(Instruction::Move { value, .. }) = self.instructions.get_mut(first + half) {
                *value = halves[half];
            }
            (at, halves[half])
        })
    }

    /// I posti della coppia, uno per riga di [`SPLITS`].
    #[must_use]
    pub const fn entries(&self) -> &[Entry; ENTRIES] {
        &self.entries
    }

    /// Fa saltare ogni posto della lista vera `list` alla metà bassa `jumps`, nella pagina di 64 KB
    /// `page`: la metà alta, uguale per tutti i salti, così il copper non legge mai un indirizzo a
    /// metà ([`crate::display`]).
    pub fn set_jumps(&mut self, list: usize, page: u16, jumps: [u16; ENTRIES]) {
        if let Some(slot) = self.jumps.get_mut(list) {
            *slot = jumps;
        }
        for entry in self.entries {
            if let Some(Instruction::Move { value, .. }) = self.instructions.get_mut(usize::from(entry.hook))
            {
                *value = page;
            }
        }
    }

    /// Cambia il salto del posto `entry` nella lista vera `list`: la parola da riscrivere, con lo
    /// schermo che comincia alla riga `top` del fascio, e il valore; nulla se non cambia.
    pub fn jump(&mut self, top: u16, list: usize, entry: usize, low: u16) -> Option<(usize, u16)> {
        let slot = self.jumps.get_mut(list)?.get_mut(entry)?;
        if *slot == low {
            return None;
        }
        *slot = low;
        let at = self.entries.get(entry)?.hook + 1;
        Some((self.word(top, at) + 1, low))
    }

    /// La parola della lista vera dell'istruzione `at`, con lo schermo che comincia alla riga `top`
    /// del fascio: due per istruzione, e due in più dopo l'attesa della riga 255.
    pub fn word(&mut self, top: u16, at: u16) -> usize {
        if self.wrap.0 != top {
            self.wrap = (top, self.wrap_index(top));
        }
        2 * usize::from(at) + 2 * usize::from(usize::from(at) >= self.wrap.1)
    }

    /// Tutte le parole della lista vera che [`Program::pair`] può cambiare, posizione e valore, a
    /// `emit`: per quando non si sa più quali sono cambiate.
    pub fn pair_words(&mut self, top: u16, mut emit: impl FnMut(usize, u16)) {
        for index in 0..ENTRIES {
            let entry = self.entries[index];
            let slots = entry.slots.iter().filter(|_| entry.reload);
            for at in core::iter::once(entry.start).chain(slots.flat_map(|(wait, switch)| [*wait, *switch])) {
                let word = self.word(top, at);
                match self.instructions.get(usize::from(at)) {
                    Some(Instruction::Wait { line, at }) => emit(word, wait_word(top, *line, *at)),
                    Some(Instruction::Move { value, .. }) => emit(word + 1, *value),
                    _ => {}
                }
            }
        }
    }

    /// La parola della lista vera a cui torna il blocco del posto `entry`, con lo schermo che
    /// comincia alla riga `top` del fascio: l'istruzione dopo il salto, o l'attesa della riga 255
    /// se l'istruzione dopo è la prima oltre. Senza quell'attesa il copper, ancora prima della 256,
    /// passerebbe subito le attese di tutte le righe oltre, che hanno solo gli 8 bit bassi.
    pub fn resume(&mut self, top: u16, entry: usize) -> usize {
        let back = self.entries.get(entry).map_or(0, |entry| entry.hook + 3);
        let word = self.word(top, back);
        if usize::from(back) == self.wrap.1 { word - 2 } else { word }
    }

    /// Mette i banchi della coppia `plan` nella lista, con lo schermo che comincia alla riga `top`
    /// del fascio: nei `MOVE` dell'inizio delle righe di [`SPLITS`] e nei posti fissi delle
    /// ricariche, solo nei posti con righe della coppia. A `emit` le parole della lista vera che
    /// cambiano, posizione e valore, da scrivere in tutte e due le liste. Gli altri cambi vanno nei
    /// blocchi dei posti, che scrive il gioco: [`Placed`] dice quali, e quanti cambi arrivano tardi
    /// per il conto del tempo.
    pub fn pair(&mut self, top: u16, plan: &Plan, mut emit: impl FnMut(usize, u16)) -> Placed {
        let changes = plan.changes();
        let mut placed = Placed { blocks: [(0, 0); ENTRIES], late: 0 };
        let mut set = |program: &mut Self, at: u16, instruction: Instruction| {
            let Some(slot) = program.instructions.get_mut(usize::from(at)) else {
                return;
            };
            if *slot == instruction {
                return;
            }
            *slot = instruction;
            let word = program.word(top, at);
            match instruction {
                Instruction::Wait { line, at } => emit(word, wait_word(top, line, at)),
                Instruction::Move { value, .. } => emit(word + 1, value),
                Instruction::Jump { .. } => {}
            }
        };
        let bplcon4 = |value| Instruction::Move { register: registers::BPLCON4, value };
        let (mut next, mut current) = (0, BPLCON4_BANKS);
        // Il tempo del copper, in colour clock dalla riga 0: l'attesa del posto 0 viene dopo la
        // cima della lista.
        let first = self.entries[0].start.saturating_sub(1);
        let mut clock = i32::from(first) * CLOCKS_PER_INSTRUCTION;
        let (from, to) = plan.lines;
        let mut late = 0_u16;
        // Il `MOVE` di un cambio al tempo `clock`: tardi se cambia il pixel dopo il suo limite.
        let mut check = |clock: i32, change: &Change| {
            let pixel = 4 * (clock - i32::from(change.line) * LINE_CLOCKS) - SWITCH_ORIGIN;
            if pixel > i32::from(change.limit) {
                late += 1;
            }
        };
        let wait = |clock: i32, line: u16, at: u8| {
            (clock + CLOCKS_PER_INSTRUCTION).max(i32::from(line) * LINE_CLOCKS + i32::from(at))
        };
        for index in 0..ENTRIES {
            let entry = self.entries[index];
            let end = SPLITS.get(index + 1).copied().unwrap_or(u16::MAX);
            let line = entry.line;
            if end <= from || line > to {
                continue;
            }
            // L'attesa della riga e l'inizio della riga.
            clock = wait(clock, line, 0);
            let mut take = |line: u16, split: bool| -> Option<Change> {
                let change = *changes.get(next)?;
                (change.line == line && (change.at > 0) == split).then(|| {
                    next += 1;
                    change
                })
            };
            let start = take(line, false);
            if let Some(change) = &start {
                check(clock, change);
                current = change.value;
            }
            set(self, entry.start, bplcon4(current));
            clock += CLOCKS_PER_INSTRUCTION;
            if entry.reload {
                let kinds = [(line, true), (line + 1, false), (line + 1, true)];
                let mut done = 0;
                for ((slot, (wait_at, switch)), (on, split)) in entry.slots.iter().enumerate().zip(kinds) {
                    clock += CLOCKS_PER_INSTRUCTION * i32::try_from(RELOAD_CUTS[slot] - done).unwrap_or(0);
                    done = RELOAD_CUTS[slot];
                    let change = take(on, split);
                    let (on, at) = change.map_or((line, 0), |change| (change.line, change.at));
                    set(self, *wait_at, Instruction::Wait { line: on, at });
                    clock = wait(clock, on, at);
                    if let Some(change) = &change {
                        check(clock, change);
                        current = change.value;
                    }
                    set(self, *switch, bplcon4(current));
                    clock += CLOCKS_PER_INSTRUCTION;
                }
                clock += CLOCKS_PER_INSTRUCTION * i32::try_from(RELOAD_MOVES - done).unwrap_or(0);
            }
            // Il salto e il blocco: i cambi che restano fino al posto dopo, poi il ritorno.
            clock += 3 * CLOCKS_PER_INSTRUCTION + JUMP_CLOCKS;
            let from = next;
            while let Some(change) = changes.get(next).filter(|change| change.line < end) {
                clock = wait(clock, change.line, change.at);
                check(clock, change);
                current = change.value;
                clock += CLOCKS_PER_INSTRUCTION;
                next += 1;
            }
            clock += 3 * CLOCKS_PER_INSTRUCTION + JUMP_CLOCKS;
            placed.blocks[index] =
                (u8::try_from(from).unwrap_or(u8::MAX), u8::try_from(next).unwrap_or(u8::MAX));
        }
        placed.late = late;
        placed
    }

    /// L'istruzione prima della quale la lista vera, con lo schermo che comincia alla riga `top`
    /// del fascio, aspetta la riga 255: la prima attesa oltre ([`crate::display`]). Da lì ogni
    /// istruzione sta due parole più in là.
    #[must_use]
    pub fn wrap_index(&self, top: u16) -> usize {
        self.instructions()
            .iter()
            .position(|instruction| matches!(instruction, Instruction::Wait { line, .. } if top + line > 255))
            .unwrap_or(usize::MAX)
    }

    /// Le parole dei colori dello sboccio e dei banchi degli sprite nella lista vera, con lo
    /// schermo che comincia alla riga `top` del fascio: la posizione e il valore, a `emit`. Quando
    /// cambiano solo questi colori basta riscrivere loro, non tutta la lista; i banchi dei fiori
    /// cambiano solo con il dipinto e la dissolvenza, che riscrivono tutto.
    pub fn screen_words(&self, top: u16, mut emit: impl FnMut(usize, u16)) {
        let wrap = if self.wrap.0 == top { self.wrap.1 } else { self.wrap_index(top) };
        let changing =
            (BLOOM_FIRST..BLOOM_FIRST + BLOOM_COUNT).chain(SPRITE_FIRST..SPRITE_FIRST + SPRITE_COUNT);
        for slots in changing.filter_map(|index| self.colour(Colour::Screen(index))) {
            for at in [slots.high, slots.low] {
                let at = usize::from(at);
                emit(
                    2 * at + 1 + 2 * usize::from(at >= wrap),
                    self.value(u16::try_from(at).unwrap_or(u16::MAX)),
                );
            }
        }
    }

    /// Il valore dell'istruzione `at`, per riscriverlo nella lista vera.
    #[must_use]
    pub fn value(&self, at: u16) -> u16 {
        match self.instructions.get(usize::from(at)) {
            Some(Instruction::Move { value, .. }) => *value,
            _ => 0,
        }
    }
}

/// I colori dello schermo che il programma carica: lo sboccio, i banchi degli sprite e quelli dei
/// fiori senza i trasparenti.
fn screen_colours() -> impl Iterator<Item = Colour> {
    (BLOOM_FIRST..BLOOM_FIRST + BLOOM_COUNT)
        .chain(SPRITE_FIRST..SPRITE_FIRST + SPRITE_COUNT)
        .chain((FLOWER_FIRST..FLOWER_FIRST + FLOWER_COUNT).filter(|index| index % 16 != 0))
        .map(Colour::Screen)
}

/// Le parole di una lista vera al più: due per istruzione, più l'attesa della riga 255 e la fine.
pub const LIST_WORDS: usize = 2 * (MAX_INSTRUCTIONS + 2);

/// La prima parola di un'attesa della riga `line` di semiquadro dal colour clock `at`, con lo
/// schermo che comincia alla riga `top` del fascio.
#[must_use]
pub const fn wait_word(top: u16, line: u16, at: u8) -> u16 {
    ((top + line) & 0xFF) << 8 | (at as u16 & 0xFE) | 1
}

/// Le istruzioni della ricarica dell'insieme `set` nel suo posto, nel banco 1 di `BPLCON3`, con il
/// colore di ognuna: i bit alti, poi i bassi.
fn reload_moves(set: usize) -> [(Instruction, Option<(Colour, bool)>); RELOAD_MOVES] {
    let select = BPLCON3_BASE | (1 << 13);
    let slot = slot_of_set(set);
    let mut moves = [(Instruction::Move { register: registers::BPLCON3, value: select }, None); RELOAD_MOVES];
    for (half, high) in [(0, true), (1, false)] {
        if high {
            moves[0].0 = Instruction::Move { register: registers::BPLCON3, value: select };
        } else {
            moves[1 + GROUP].0 = Instruction::Move { register: registers::BPLCON3, value: select | LOCT };
        }
        for index in 0..GROUP {
            #[allow(clippy::cast_possible_truncation, reason = "32 registri")]
            let register = registers::COLOR00 + 2 * ((slot * GROUP + index) % 32) as u16;
            moves[1 + half * (GROUP + 1) + index] =
                (Instruction::Move { register, value: 0 }, Some((Colour::Painting { set, index }, high)));
        }
    }
    moves[RELOAD_MOVES - 1].0 = Instruction::Move { register: registers::BPLCON3, value: BPLCON3_BASE };
    moves
}

/// Il programma come lo legge il copper nella lista vera `list`, 0 o 1, parola per parola a
/// `emit` con la sua posizione, con le righe del fascio dalla prima dello schermo, `top`: l'attesa
/// della riga 255 prima della prima riga oltre, e la fine. Quante parole, al più [`LIST_WORDS`].
pub fn raw(program: &Program, top: u16, list: usize, mut emit: impl FnMut(usize, u16)) -> usize {
    let mut at = 0;
    let mut push = |word: u16| {
        if at < LIST_WORDS {
            emit(at, word);
            at += 1;
        }
    };
    let mut wrapped = false;
    for instruction in program.instructions() {
        match *instruction {
            Instruction::Wait { line, at } => {
                if top + line > 255 && !wrapped {
                    push(0xFFDF);
                    push(0xFFFE);
                    wrapped = true;
                }
                push(wait_word(top, line, at));
                push(0xFFFE);
            }
            Instruction::Move { register, value } => {
                push(register & 0x1FE);
                push(value);
            }
            Instruction::Jump { entry } => {
                push(registers::COP2LCL);
                push(
                    program
                        .jumps
                        .get(list)
                        .and_then(|jumps| jumps.get(usize::from(entry)))
                        .copied()
                        .unwrap_or(0),
                );
            }
        }
    }
    push(0xFFFF);
    push(0xFFFE);
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels() -> [Channel; 2] {
        [
            Channel { number: 2, chain: 0x0012_3456, control: (0x2E40, 0x2F00) },
            Channel { number: 7, chain: 0x0001_0008, control: (1, 2) },
        ]
    }

    #[test]
    fn the_lines_with_another_bank_are_those_of_the_colour_loads() {
        let program = Program::new(&channels());
        let lines = program.banked_lines(16);
        let banked = |line: usize| lines[line / 32] >> (line % 32) & 1 == 1;
        // In cima si caricano i colori, poi ogni fascia dalla sua prima riga.
        assert!(banked(0) && banked(1));
        let band = BAND_ROWS / 2;
        for start in (1..BANDS - 1).map(|band_index| band_index * band) {
            assert!(banked(start), "la fascia della riga {start}");
            assert!(!banked(start + band / 2), "a metà della fascia della riga {start}");
        }
        assert!(banked(usize::from(FLOWER_LINE)), "i banchi dei fiori");
        assert!(!banked(usize::from(FLOWER_LINE) + 40), "a fine semiquadro");
        // Con poche istruzioni per riga, i caricamenti durano di più.
        let slow = program.banked_lines(1);
        assert!(
            slow.iter().map(|word| word.count_ones()).sum::<u32>()
                > lines.iter().map(|word| word.count_ones()).sum()
        );
        assert_eq!(Program::new(&[]).banked_lines(0).len(), BANKED_LINES / 32);
    }

    #[test]
    fn a_channel_points_to_another_chain_with_its_two_moves() {
        let mut program = Program::new(&channels());
        let changed = program.point(1, 0x0004_5678);
        assert_eq!(changed, [(7, 0x0004), (8, 0x5678)]);
        assert_eq!(
            program.instructions()[7..9],
            [
                Instruction::Move { register: registers::SPR0PTH + 4 * 7, value: 0x0004 },
                Instruction::Move { register: registers::SPR0PTH + 4 * 7 + 2, value: 0x5678 },
            ]
        );
        assert_eq!(program.value(3), 0x0012, "l'altro canale non cambia");
        let mut empty = Program::EMPTY;
        assert_eq!(empty.point(0, 1), [(3, 0), (4, 1)], "senza istruzioni, solo i valori");
    }

    #[test]
    fn a_colour_is_written_high_nibbles_first_then_low() {
        assert_eq!(split([0x12, 0x34, 0x56]), (0x0135, 0x0246));
        assert_eq!(split([0xFF, 0x00, 0x80]), (0x0F08, 0x0F00));
    }

    #[test]
    fn each_set_lives_two_bands_in_turn_in_a_and_b() {
        assert_eq!(sets_in_band(0), [1, 0]);
        assert_eq!(sets_in_band(1), [1, 2]);
        assert_eq!(sets_in_band(2), [3, 2]);
        assert_eq!(sets_in_band(15), [15, 16]);
        assert_eq!((slot_of_set(0), slot_of_set(1), slot_of_set(2), slot_of_set(16)), (1, 0, 1, 1));
        assert_eq!((colour_of(0, 0), colour_of(1, 15)), (32, 63));
        assert_eq!(BPLCON4_BANKS, 0x00EF);
    }

    #[test]
    fn the_flower_banks_are_loaded_after_the_field_without_their_transparent_colours() {
        let mut program = Program::new(&channels());
        assert!(program.colour(Colour::Screen(FLOWER_FIRST)).is_none(), "il trasparente");
        assert!(program.colour(Colour::Screen(FLOWER_FIRST + FLOWER_COUNT + 1)).is_none());
        program.set(Colour::Screen(FLOWER_FIRST + 16 * 6 + 15), [0x12, 0x34, 0x56]);
        let slots = program.colour(Colour::Screen(175)).unwrap();
        let after = program
            .instructions()
            .iter()
            .position(|i| *i == Instruction::Wait { line: FLOWER_LINE, at: 0 })
            .unwrap();
        assert!(usize::from(slots.high) > after);
        assert_eq!(
            program.instructions()[usize::from(slots.high)],
            Instruction::Move { register: 0x180 + 2 * 15, value: 0x135 }
        );
        assert_eq!(program.value(slots.low), 0x246);
        // Il banco di `BPLCON3` di 175 è il 5: la scrittura dei bit alti sta dopo il suo `BPLCON3`.
        let select = program.instructions()[..usize::from(slots.high)].iter().rev().find_map(|i| match i {
            Instruction::Move { register: 0x106, value } => Some(*value),
            _ => None,
        });
        assert_eq!(select, Some(BPLCON3_BASE | 5 << 13));
        let mut copy = Program::new(&channels());
        copy.copy_colours(&program);
        assert_eq!(copy.value(slots.low), 0x246, "si copiano anche i banchi dei fiori");
        assert_eq!((flower_bplcon4(0), flower_bplcon4(6), flower_bplcon4(7)), (0xE4, 0xEA, 0xE4));
    }

    fn plan(changes: &[Change]) -> Plan {
        let mut plan = Plan { lines: (changes[0].line, 230), ..Plan::EMPTY };
        for change in changes {
            assert!(plan.push(*change));
        }
        plan
    }

    fn change(line: u16, at: u8, value: u16) -> Change {
        Change { line, at, value, limit: 600 }
    }

    #[test]
    fn a_plan_copied_from_another_says_the_same_banks_with_old_changes_left_behind() {
        let mut long = Plan { lines: (10, 90), blind: 3, ..Plan::EMPTY };
        for line in 10..20 {
            assert!(long.push(change(line, 40, 0xE7)));
        }
        let mut short = Plan { lines: (20, 60), ..Plan::EMPTY };
        assert!(short.push(change(20, 8, 0x47)));
        let mut written = Plan::EMPTY;
        written.copy_from(&long);
        assert!(written.same(&long));
        written.copy_from(&short);
        assert!(written.same(&short) && !written.same(&long));
        assert_eq!(written.changes(), [change(20, 8, 0x47)]);
    }

    #[test]
    fn the_pair_changes_go_in_the_fixed_places_and_the_rest_in_the_blocks_around_line_255() {
        let mut program = Program::new(&channels());
        let top = 44;
        let wrap = program.wrap_index(top);
        assert_eq!(program.instructions()[wrap], Instruction::Wait { line: WRAP_LINE, at: 0 });
        // Nella fascia della riga 96: il punto della 96, l'inizio e il punto della 97 nei posti fissi
        // della ricarica; la riga 98 nel blocco. Poi un cambio oltre la riga 255 del fascio.
        let changes = [
            change(90, 0, 0xE5),
            change(96, 120, 0xE7),
            change(97, 0, 0xE5),
            change(97, 122, 0xE7),
            change(98, 0, 0xE5),
            change(98, 118, 0xE7),
            change(220, 0, 0xE8),
        ];
        let plan = plan(&changes);
        let mut words = Vec::new();
        let placed = program.pair(top, &plan, |at, word| words.push((at, word)));
        let mut list = [0_u16; LIST_WORDS];
        let length = raw(&program, top, 0, |at, word| list[at] = word);
        assert!(words.iter().all(|(at, word)| *at < length && list[*at] == *word), "le parole cambiate");
        assert_eq!(program.value(2), BPLCON4_BANKS, "in cima non cambia");
        let entry = program.entries()[6];
        assert_eq!((entry.line, entry.reload), (96, true));
        let slots: Vec<(Instruction, u16)> = entry
            .slots
            .iter()
            .map(|(wait, switch)| (program.instructions()[usize::from(*wait)], program.value(*switch)))
            .collect();
        assert_eq!(
            slots,
            [
                (Instruction::Wait { line: 96, at: 120 }, 0xE7),
                (Instruction::Wait { line: 97, at: 0 }, 0xE5),
                (Instruction::Wait { line: 97, at: 122 }, 0xE7)
            ]
        );
        assert_eq!(placed.blocks[5], (0, 1), "la riga 90 nel blocco della riga 80");
        assert_eq!(placed.blocks[6], (4, 6), "la riga 98 nel blocco della fascia");
        let after = SPLITS.iter().position(|line| *line == 212).unwrap();
        assert_eq!(placed.blocks[after], (6, 7), "la riga 220 nel blocco della riga 212");
        assert!(
            placed
                .blocks
                .iter()
                .enumerate()
                .all(|(at, (from, to))| [5, 6, after].contains(&at) || from == to)
        );
        assert_eq!(placed.late, 0);
        // Il banco all'inizio delle righe dei posti segue i cambi, solo nelle righe della coppia.
        assert_eq!(program.value(program.entries()[7].start), 0xE7);
        assert_eq!(program.value(program.entries()[after + 1].start), 0xE8);
        assert_eq!(program.value(program.entries()[4].start), BPLCON4_BANKS, "prima della coppia");
        let bottom = program.entries()[ENTRIES - 1];
        assert_eq!(program.value(bottom.start), BPLCON4_BANKS, "dopo la coppia");
        // Senza coppia non cambia nulla.
        words.clear();
        let placed = program.pair(top, &Plan::EMPTY, |at, word| words.push((at, word)));
        assert!(placed.blocks.iter().all(|(from, to)| from == to));
        assert_eq!(words, []);
        // Un banco solo: un cambio all'inizio della prima riga.
        let placed = program.pair(top, &Plan::single((100, 120), 0xEF), |at, word| words.push((at, word)));
        assert_eq!(placed.blocks[6], (0, 1));
        assert_eq!(program.value(program.entries()[7].start), 0xEF);
        raw(&program, top, 0, |at, word| list[at] = word);
        assert!(words.iter().all(|(at, word)| list[*at] == *word));
        assert_eq!(Program::EMPTY.wrap_index(top), usize::MAX);
    }

    #[test]
    fn a_change_the_copper_cannot_reach_in_time_is_counted_late() {
        let mut program = Program::new(&channels());
        // Il punto della prima riga di una fascia a x = 0: la ricarica è già cominciata.
        let mut early = change(96, 64, 0xE7);
        early.limit = 0;
        let placed = program.pair(44, &plan(&[early]), |_, _| {});
        assert_eq!(placed.late, 1);
        // Lo stesso punto a metà del campo arriva in tempo, anche nella riga dopo: dal pixel 272.
        let middle = Change { limit: 272, ..change(97, 130, 0xE7) };
        let placed =
            program.pair(44, &plan(&[change(96, 130, 0xE7), change(97, 0, 0xE5), middle]), |_, _| {});
        assert_eq!(placed.late, 0);
        // All'inizio di una riga il limite è il primo pixel del fiore.
        let start = Change { limit: 140, ..change(100, 0, 0xE7) };
        assert_eq!(program.pair(44, &plan(&[start]), |_, _| {}).late, 0);
    }

    #[test]
    fn each_real_list_jumps_to_its_own_blocks_from_the_same_page() {
        let mut program = Program::new(&channels());
        let lows: [u16; ENTRIES] = core::array::from_fn(|entry| 0x1000 + 6 * u16::try_from(entry).unwrap());
        program.set_jumps(0, 0x0003, lows);
        program.set_jumps(1, 0x0003, lows.map(|low| low + 0x800));
        let entry = program.entries()[4];
        for list in 0..2 {
            let mut words = [0_u16; LIST_WORDS];
            raw(&program, 44, list, |at, word| words[at] = word);
            let at = 2 * usize::from(entry.hook);
            assert_eq!(
                words[at..at + 6],
                [0x084, 3, 0x086, lows[4] + 0x800 * u16::try_from(list).unwrap(), 0x08A, 0]
            );
        }
        let (word, value) = program.jump(44, 1, 4, 0x2222).unwrap();
        assert_eq!((word, value), (2 * usize::from(entry.hook) + 3, 0x2222));
        assert_eq!(program.jump(44, 1, 4, 0x2222), None, "non cambia");
        let late = program.entries()[ENTRIES - 1];
        let (word, _) = program.jump(44, 0, ENTRIES - 1, 1).unwrap();
        assert_eq!(word, 2 * usize::from(late.hook) + 3 + 2, "dopo l'attesa della riga 255");
    }

    #[test]
    fn the_block_before_the_first_line_past_255_returns_to_the_wait_of_line_255() {
        let mut program = Program::new(&channels());
        let top = 44;
        let mut list = [0_u16; LIST_WORDS];
        raw(&program, top, 0, |at, word| list[at] = word);
        let before = SPLITS.iter().position(|line| *line == WRAP_LINE).unwrap() - 1;
        let back = program.resume(top, before);
        assert_eq!(list[back..back + 4], [0xFFDF, 0xFFFE, 0x0001, 0xFFFE]);
        // Gli altri tornano all'istruzione dopo il salto.
        let back = program.resume(top, before + 1);
        let hook = usize::from(program.entries()[before + 1].hook);
        assert_eq!(back, 2 * (hook + 3) + 2);
        let back = program.resume(top, 3);
        assert_eq!(list[back] & 1, 1, "l'attesa del posto dopo");
        assert_eq!(back, 2 * usize::from(program.entries()[3].hook + 3));
    }

    #[test]
    fn the_bloom_and_sprite_colours_are_rewritten_where_the_list_has_them_around_line_255() {
        let mut program = Program::new(&channels());
        program.set(Colour::Screen(BLOOM_FIRST), [0x12, 0x34, 0x56]);
        program.set(Colour::Screen(SPRITE_FIRST + 7), [0xAB, 0xCD, 0xEF]);
        for top in [44, 20] {
            let mut list = [0_u16; LIST_WORDS];
            raw(&program, top, 0, |at, word| list[at] = word);
            let mut count = 0;
            program.screen_words(top, |at, word| {
                assert_eq!(list[at], word, "la parola {at}");
                count += 1;
            });
            assert_eq!(count, 2 * (BLOOM_COUNT + SPRITE_COUNT));
        }
    }

    #[test]
    fn the_program_reloads_one_group_at_the_start_of_every_band() {
        let program = Program::new(&channels());
        let waits: Vec<u16> = program
            .instructions()
            .iter()
            .filter_map(|instruction| match instruction {
                Instruction::Wait { line, .. } => Some(*line),
                _ => None,
            })
            .collect();
        // In cima la riga 0; ogni fascia aspetta la sua riga, e nella ricarica i tre posti fissi
        // della coppia; poi la riga 212, la 256 del fascio, e la riga dopo il campo.
        let mut expected = vec![0, 0];
        expected.extend((1..16).flat_map(|band| [band * 16; 4]));
        expected.insert(expected.iter().position(|line| *line == 224).unwrap(), WRAP_LINE);
        expected.push(FLOWER_LINE);
        assert_eq!(waits, expected);
        // Dopo l'attesa della fascia 1: il banco della coppia, poi banco 1, 16 colori alti dal 16
        // (posto B), LOCT, 16 bassi, con i tre posti fissi dopo 7, 21 e 24 istruzioni; poi il salto.
        let at =
            program.instructions().iter().position(|i| *i == Instruction::Wait { line: 16, at: 0 }).unwrap();
        let block: Vec<Instruction> = program.instructions()[at + 2..at + 2 + 35 + 6]
            .iter()
            .copied()
            .filter(|i| !matches!(i, Instruction::Wait { .. } | Instruction::Move { register: 0x10C, .. }))
            .collect();
        assert_eq!(program.instructions()[at + 1], Instruction::Move { register: 0x10C, value: 0xEF });
        assert_eq!(block[0], Instruction::Move { register: 0x106, value: 0x2C80 });
        assert_eq!(block[1], Instruction::Move { register: 0x180 + 2 * 16, value: 0 });
        assert_eq!(block[17], Instruction::Move { register: 0x106, value: 0x2E80 });
        assert_eq!(block[34], Instruction::Move { register: 0x106, value: 0x0C80 });
        assert_eq!(program.instructions()[at + 2 + 7], Instruction::Wait { line: 16, at: 0 });
        assert_eq!(program.instructions()[at + 2 + 41], Instruction::Move { register: 0x084, value: 0 });
        assert_eq!(program.instructions()[at + 2 + 42], Instruction::Jump { entry: 1 });
        assert!(program.instructions().len() < MAX_INSTRUCTIONS);
    }

    #[test]
    fn the_top_points_the_sprite_channels_and_sets_the_banks() {
        let program = Program::new(&channels());
        let moves = program.instructions();
        let find = |register: u16| {
            moves.iter().find_map(|instruction| match instruction {
                Instruction::Move { register: r, value } if *r == register => Some(*value),
                _ => None,
            })
        };
        assert_eq!(find(0x10C), Some(0x00EF));
        assert_eq!(find(0x128), Some(0x0012));
        assert_eq!(find(0x12A), Some(0x3456));
        assert_eq!(find(0x150), Some(0x2E40));
        assert_eq!(find(0x152), Some(0x2F00));
        assert_eq!(find(0x13C), Some(0x0001));
        assert_eq!(find(0x17A), Some(2));
    }

    #[test]
    fn narrow_system_sprites_are_widened_at_the_top_without_moving_the_colours() {
        let mut program = Program::new(&channels());
        assert_eq!(program.instructions()[1], Instruction::Move { register: 0x1FE, value: 0 });
        let before = program.clone();
        program.widen_sprites(0x0003);
        assert_eq!(program.instructions()[1], Instruction::Move { register: 0x1FC, value: 0x000F });
        program.widen_sprites(0x0001);
        assert_eq!(program.instructions()[1], Instruction::Move { register: 0x1FC, value: 0x000D });
        let changed =
            program.instructions().iter().zip(before.instructions()).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 1, "i colori restano dove sono");
    }

    #[test]
    fn a_colour_change_rewrites_only_its_two_values() {
        let mut program = Program::new(&channels());
        let before = program.clone();
        program.set(Colour::Painting { set: 5, index: 3 }, [0xAB, 0xCD, 0xEF]);
        let slots = program.colour(Colour::Painting { set: 5, index: 3 }).unwrap();
        assert_eq!((program.value(slots.high), program.value(slots.low)), (0x0ACE, 0x0BDF));
        let changed =
            program.instructions().iter().zip(before.instructions()).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 2);
        // L'insieme 5 si carica all'inizio della fascia 4, nel posto A: registri 0–15 del banco 1.
        assert!(matches!(
            program.instructions()[usize::from(slots.high)],
            Instruction::Move { register: 0x186, .. }
        ));
        for colour in [Colour::Screen(24), Colour::Screen(31), Colour::Screen(224), Colour::Screen(255)] {
            let slots = program.colour(colour).unwrap();
            assert!(slots.high < slots.low);
        }
        assert_eq!(program.colour(Colour::Screen(40)), None);
        assert_eq!(program.colour(Colour::Painting { set: 17, index: 0 }), None);
        let still = program.clone();
        program.set(Colour::Screen(3), [1, 2, 3]);
        assert_eq!(program, still, "un colore che la lista non porta");
        assert_eq!(program.value(0), 0, "un'attesa non ha valore");
        let mut other = Program::new(&[]);
        other.copy_colours(&program);
        let slots = other.colour(Colour::Painting { set: 5, index: 3 }).unwrap();
        assert_eq!((other.value(slots.high), other.value(slots.low)), (0x0ACE, 0x0BDF));
    }

    #[test]
    fn the_sprite_banks_follow_their_registers() {
        let program = Program::new(&[]);
        let slots = program.colour(Colour::Screen(241)).unwrap();
        assert!(matches!(
            program.instructions()[usize::from(slots.low)],
            Instruction::Move { register: 0x1A2, .. }
        ));
        let slots = program.colour(Colour::Screen(27)).unwrap();
        assert!(matches!(
            program.instructions()[usize::from(slots.high)],
            Instruction::Move { register: 0x1B6, .. }
        ));
    }
}
