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
//! la lista di sistema carica solo i colori 0–63. Poi, a ogni fascia, il gruppo che cambia, e un
//! posto per cambiare a una riga il banco di `BPLCON4` della coppia che cade ([`SPLITS`],
//! [`Program::split_banks`]). Dopo il campo i banchi dei fiori, 64–175: servono solo agli sprite
//! della coppia, nel campo, e i registri li tengono fino al semiquadro dopo.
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
    /// Aspetta la riga `line` di semiquadro del ViewPort, dall'inizio della riga.
    Wait {
        /// La riga di semiquadro.
        line: u16,
    },
    /// Scrive `value` nel registro `register`.
    Move {
        /// Il registro, da `$DFF000`.
        register: u16,
        /// Il valore.
        value: u16,
    },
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
    /// Le istruzioni che cambiano banco alla coppia lungo lo schermo: per ogni riga di
    /// [`SPLITS`] l'attesa e il `MOVE` di `BPLCON4`.
    splits: [(u16, u16); BANDS + 1],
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
        instructions: [Instruction::Wait { line: 0 }; MAX_INSTRUCTIONS],
        len: 0,
        painting: [[Slots { high: 0, low: 0 }; GROUP]; SETS],
        screen: [Slots { high: 0, low: 0 }; BLOOM_COUNT + SPRITE_COUNT + FLOWER_COUNT],
        splits: [(0, 0); BANDS + 1],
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
        // Le fasce: all'inizio della fascia `band`, il posto del suo insieme nuovo; poi, dopo i
        // colori, il posto per cambiare il banco della coppia a una riga della fascia.
        for (at, line) in SPLITS.into_iter().enumerate() {
            let band = usize::from(line) / (BAND_ROWS / 2);
            if line > 0 && usize::from(line) == band * BAND_ROWS / 2 {
                program.wait(line);
                let set = band + 1;
                let slot = slot_of_set(set);
                program.bank(1, |program, high| {
                    for index in 0..GROUP {
                        let at = program.colour_move(slot * GROUP + index);
                        program.note(Colour::Painting { set, index }, at, high);
                    }
                });
            }
            let wait = program.push(Instruction::Wait { line });
            let switch =
                program.push(Instruction::Move { register: registers::BPLCON4, value: BPLCON4_BANKS });
            program.splits[at] = (wait, switch);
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
        self.push(Instruction::Wait { line });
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
                Instruction::Wait { line: next } => (line, moves) = (next, 0),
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

    /// I banchi della coppia lungo lo schermo: `BPLCON4` vale `upper` dalla cima e, se c'è
    /// `lower`, il suo valore dalla sua riga di semiquadro in giù. Le parole cambiate della lista
    /// vera, con lo schermo che comincia alla riga `top` del fascio: la posizione e il valore.
    pub fn split_banks(
        &mut self,
        top: u16,
        upper: u16,
        lower: Option<(u16, u16)>,
    ) -> [(usize, u16); 2 * (BANDS + 1) + 1] {
        let mut words = [(0, 0); 2 * (BANDS + 1) + 1];
        if self.wrap.0 != top {
            self.wrap = (top, self.wrap_index(top));
        }
        let wrap = self.wrap.1;
        let set = |program: &mut Self, at: u16, instruction: Instruction| -> (usize, u16) {
            if let Some(slot) = program.instructions.get_mut(usize::from(at)) {
                *slot = instruction;
            }
            let word = 2 * usize::from(at) + 2 * usize::from(usize::from(at) >= wrap);
            match instruction {
                Instruction::Wait { line } => (word, ((top + line) & 0xFF) << 8 | 0x01),
                Instruction::Move { value, .. } => (word + 1, value),
            }
        };
        let top_move = Instruction::Move { register: registers::BPLCON4, value: upper };
        words[0] = set(self, 2, top_move);
        for (at, line) in SPLITS.into_iter().enumerate() {
            let end = SPLITS.get(at + 1).copied().unwrap_or(u16::MAX);
            let (wait, value) = match lower {
                Some((from, value)) if from < end => (if from >= line { from } else { line }, value),
                _ => (line, upper),
            };
            let (wait_at, move_at) = self.splits[at];
            words[1 + 2 * at] = set(self, wait_at, Instruction::Wait { line: wait });
            words[2 + 2 * at] = set(self, move_at, Instruction::Move { register: registers::BPLCON4, value });
        }
        words
    }

    /// L'istruzione prima della quale la lista vera, con lo schermo che comincia alla riga `top`
    /// del fascio, aspetta la riga 255: la prima attesa oltre ([`crate::display`]). Da lì ogni
    /// istruzione sta due parole più in là.
    #[must_use]
    pub fn wrap_index(&self, top: u16) -> usize {
        self.instructions()
            .iter()
            .position(|instruction| matches!(instruction, Instruction::Wait { line } if top + line > 255))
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

/// Il programma come lo legge il copper, parola per parola a `emit` con la sua posizione, con le
/// righe del fascio dalla prima dello schermo, `top`: l'attesa della riga 255 prima della prima
/// riga oltre, e la fine. Quante parole, al più [`LIST_WORDS`].
pub fn raw(program: &Program, top: u16, mut emit: impl FnMut(usize, u16)) -> usize {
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
            Instruction::Wait { line } => {
                let line = top + line;
                if line > 255 && !wrapped {
                    push(0xFFDF);
                    push(0xFFFE);
                    wrapped = true;
                }
                push((line & 0xFF) << 8 | 0x01);
                push(0xFFFE);
            }
            Instruction::Move { register, value } => {
                push(register & 0x1FE);
                push(value);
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
            .position(|i| *i == Instruction::Wait { line: FLOWER_LINE })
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

    #[test]
    fn the_pair_changes_bank_at_its_line_and_the_words_follow_the_wait_of_line_255() {
        let mut program = Program::new(&channels());
        let top = 44;
        let wrap = program.wrap_index(top);
        assert_eq!(program.instructions()[wrap], Instruction::Wait { line: WRAP_LINE });
        // Il fiore di sotto comincia alla riga 100, nella fascia della riga 96.
        let words = program.split_banks(top, 0xE5, Some((100, 0xE7)));
        let mut list = [0_u16; 2 * (MAX_INSTRUCTIONS + 2)];
        let length = raw(&program, top, |at, word| list[at] = word);
        for (at, word) in words {
            assert!(at < length);
            assert_eq!(list[at], word, "la parola {at}");
        }
        let lines: Vec<(u16, u16)> = program
            .splits
            .iter()
            .map(|(wait, switch)| {
                let Instruction::Wait { line } = program.instructions()[usize::from(*wait)] else { panic!() };
                (line, program.value(*switch))
            })
            .collect();
        assert_eq!(lines[0], (0, 0xE5));
        assert_eq!(lines[5], (80, 0xE5));
        assert_eq!(lines[6], (100, 0xE7), "aspetta la riga del fiore di sotto");
        assert_eq!(lines[7], (112, 0xE7));
        assert_eq!(lines[16], (240, 0xE7));
        assert_eq!(program.value(2), 0xE5, "in cima il fiore di sopra");
        // Senza fiore di sotto, tutto in un banco; e oltre la riga 255 del fascio.
        let words = program.split_banks(top, 0xE6, None);
        assert!(program.splits.iter().all(|(_, switch)| program.value(*switch) == 0xE6));
        let length = raw(&program, top, |at, word| list[at] = word);
        assert!(words.iter().all(|(at, word)| *at < length && list[*at] == *word));
        let words = program.split_banks(top, 0xE6, Some((220, 0xE8)));
        raw(&program, top, |at, word| list[at] = word);
        assert!(words.iter().all(|(at, word)| list[*at] == *word));
        assert_eq!(
            words[2 * 14 + 1],
            (2 * usize::from(program.splits[14].0) + 2, (top + 220 - 256) << 8 | 1)
        );
        assert_eq!(Program::EMPTY.wrap_index(top), usize::MAX);
    }

    #[test]
    fn the_bloom_and_sprite_colours_are_rewritten_where_the_list_has_them_around_line_255() {
        let mut program = Program::new(&channels());
        program.set(Colour::Screen(BLOOM_FIRST), [0x12, 0x34, 0x56]);
        program.set(Colour::Screen(SPRITE_FIRST + 7), [0xAB, 0xCD, 0xEF]);
        for top in [44, 20] {
            let mut list = [0_u16; LIST_WORDS];
            raw(&program, top, |at, word| list[at] = word);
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
                Instruction::Wait { line } => Some(*line),
                Instruction::Move { .. } => None,
            })
            .collect();
        // Ogni fascia aspetta la sua riga due volte: per ricaricare i colori, e il posto dove la
        // coppia cambia banco; poi la riga 212, la 256 del fascio, e la riga dopo il campo.
        let mut expected: Vec<u16> = (0..16).flat_map(|band| [band * 16; 2]).collect();
        expected.insert(expected.iter().position(|line| *line == 224).unwrap(), WRAP_LINE);
        expected.push(FLOWER_LINE);
        assert_eq!(waits, expected);
        // Dopo l'attesa della fascia 1: banco 1, 16 colori alti dal 16 (posto B), LOCT, 16 bassi.
        let at = program.instructions().iter().position(|i| *i == Instruction::Wait { line: 16 }).unwrap();
        let block = &program.instructions()[at + 1..at + 36];
        assert_eq!(block[0], Instruction::Move { register: 0x106, value: 0x2C80 });
        assert_eq!(block[1], Instruction::Move { register: 0x180 + 2 * 16, value: 0 });
        assert_eq!(block[17], Instruction::Move { register: 0x106, value: 0x2E80 });
        assert_eq!(block[34], Instruction::Move { register: 0x106, value: 0x0C80 });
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
