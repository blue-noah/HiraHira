//! Il decodificatore del formato LZ degli asset: dipinti `.hhp` e tavole `.hhs`.
//!
//! Il codificatore è `pack.rs` di `hirahira_assets`, che include questo file nei suoi test con
//! `#[path]` per provare l'andata e il ritorno: per questo usa solo `core`, non alloca, e fuori
//! dall'Amiga non ha codice `unsafe`.
//!
//! Sull'Amiga le sequenze le decodifica l'assembler di `call.s` (`hirahira_unpack`), che fa le
//! stesse cose di [`Decoder::step`] qui sotto. Sull'A1200 di serie il codice sta in Chip RAM, e il
//! 68020 legge dalla sua cache di 256 byte solo i giri stretti: il decodificatore in Rust, con
//! tutti i controlli, costava circa 3000 cicli a sequenza, e un dipinto 11 secondi.
//!
//! Il formato è a byte e nibble, come LZ4 e LZSA2. Il flusso è una serie di sequenze; ognuna ha
//! dei letterali, copiati così come sono, e poi una copia di byte già scritti:
//!
//! 1. il **token**, un byte `OOO LL MMM`: il tipo di distanza (`OOO`), i letterali da 0 a 2 o 3
//!    per «di più» (`LL`), la lunghezza della copia meno 2, da 0 a 6, o 7 per «di più» (`MMM`);
//! 2. se `LL` è 3, i letterali sono 3 più un nibble; se il nibble è 15, 18 più un byte; se il byte
//!    è 255, una parola di 16 bit;
//! 3. i letterali;
//! 4. se `MMM` è 7, la lunghezza è 9 più un nibble; se il nibble è 15, 24 più un byte; se il byte
//!    è 255, una parola di 16 bit. La parola 0 è la **fine** del flusso, la parola 1 dice che la
//!    sequenza non ha copia (serve dopo 65 535 letterali di fila);
//! 5. la distanza all'indietro, secondo `OOO` (`Z` è il bit basso di `OOO`):
//!    - `00Z`: un nibble, `((nibble << 1) | Z) + 1`, da 1 a 32;
//!    - `01Z`: un byte, `((Z << 8) | byte) + 1`, da 1 a 512;
//!    - `10Z`: un nibble e un byte, `((nibble << 9) | (Z << 8) | byte) + 513`, da 513 a 8704;
//!    - `110`: una parola, `parola + 1`, da 1 a 65 536;
//!    - `111`: la stessa distanza della copia precedente.
//!
//! Le parole sono big-endian. I nibble vanno a coppie in un byte, prima quello alto: il primo
//! nibble di una coppia prende il byte successivo del flusso, il secondo usa la metà bassa dello
//! stesso byte, ovunque si trovi. Una copia può sovrapporsi a ciò che scrive (distanza minore della
//! lunghezza): si copia un byte alla volta, in avanti, e ripete gli ultimi byte.

/// Il flusso da leggere: la posizione e il nibble basso rimasto da un byte già letto.
#[derive(Clone, Copy)]
struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
    held: Option<u8>,
}

#[cfg(not(target_arch = "m68k"))]
impl<'a> Input<'a> {
    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn nibble(&mut self) -> Option<u8> {
        if let Some(low) = self.held.take() {
            return Some(low);
        }
        let byte = self.byte()?;
        self.held = Some(byte & 15);
        Some(byte >> 4)
    }

    fn word(&mut self) -> Option<usize> {
        let high = self.byte()?;
        let low = self.byte()?;
        Some(usize::from(u16::from_be_bytes([high, low])))
    }

    /// Un numero esteso: `base` più un nibble; se il nibble è 15, `base + 15` più un byte; se il
    /// byte è 255, una parola.
    fn extended(&mut self, base: usize) -> Option<usize> {
        let nibble = self.nibble()?;
        if nibble < 15 {
            return Some(base + usize::from(nibble));
        }
        let byte = self.byte()?;
        if byte < 255 {
            return Some(base + 15 + usize::from(byte));
        }
        self.word()
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let slice = self.bytes[self.at..].get(..count)?;
        self.at += count;
        Some(slice)
    }
}

/// Com'è finito un giro di [`Decoder::step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// La prossima sequenza non sta nell'uscita: il flusso si è fermato prima di lei.
    Full,
    /// Il flusso è finito.
    End,
    /// Il flusso è rotto: finisce prima della fine, copia da prima dell'inizio dell'uscita o
    /// ripete una distanza che non c'è.
    Broken,
}

/// Lo stato tra un giro e l'altro: il flusso e l'ultima distanza.
struct Decoder<'a> {
    input: Input<'a>,
    distance: usize,
}

impl<'a> Decoder<'a> {
    const fn new(packed: &'a [u8]) -> Self {
        Self { input: Input { bytes: packed, at: 0, held: None }, distance: 0 }
    }

    /// Decodifica sequenze intere in `out` da `*written` in avanti, finché il flusso finisce o la
    /// prossima non ci sta; allora la lascia com'era, per il giro dopo.
    #[cfg(not(target_arch = "m68k"))]
    fn step(&mut self, out: &mut [u8], written: &mut usize) -> Step {
        loop {
            let (input, distance) = (self.input, self.distance);
            match self.sequence(out, written) {
                Ok(()) => {}
                Err(Step::Full) => {
                    (self.input, self.distance) = (input, distance);
                    return Step::Full;
                }
                Err(stop) => return stop,
            }
        }
    }

    /// Una sequenza, o perché ci si ferma prima della prossima.
    #[cfg(not(target_arch = "m68k"))]
    fn sequence(&mut self, out: &mut [u8], written: &mut usize) -> Result<(), Step> {
        let input = &mut self.input;
        let token = input.byte().ok_or(Step::Broken)?;
        let mut literals = usize::from(token >> 3 & 3);
        if literals == 3 {
            literals = input.extended(3).ok_or(Step::Broken)?;
        }
        let end = *written + literals;
        if end > out.len() {
            return Err(Step::Full);
        }
        out[*written..end].copy_from_slice(input.take(literals).ok_or(Step::Broken)?);
        let mut length = usize::from(token & 7) + 2;
        if length == 9 {
            length = input.extended(9).ok_or(Step::Broken)?;
            if length < 2 {
                // La parola 0 è la fine; la parola 1, una sequenza senza copia.
                *written = end;
                return if length == 0 { Err(Step::End) } else { Ok(()) };
            }
        }
        let kind = token >> 5;
        let z = usize::from(kind & 1);
        let distance = match kind >> 1 {
            0 => input.nibble().map(|nibble| (usize::from(nibble) << 1 | z) + 1),
            1 => input.byte().map(|byte| (z << 8 | usize::from(byte)) + 1),
            2 => input
                .nibble()
                .zip(input.byte())
                .map(|(nibble, byte)| (usize::from(nibble) << 9 | z << 8 | usize::from(byte)) + 513),
            _ if kind == 6 => input.word().map(|word| word + 1),
            _ => (self.distance > 0).then_some(self.distance),
        }
        .ok_or(Step::Broken)?;
        let from = end.checked_sub(distance).ok_or(Step::Broken)?;
        let finish = end + length;
        if finish > out.len() {
            return Err(Step::Full);
        }
        self.distance = distance;
        if distance >= length {
            out.copy_within(from..from + length, end);
        } else {
            // La copia si sovrappone a ciò che scrive: in avanti, un byte alla volta, ripete.
            let window = &mut out[from..finish];
            for at in distance..window.len() {
                window[at] = window[at - distance];
            }
        }
        *written = finish;
        Ok(())
    }

    /// Lo stesso giro, con l'assembler di `call.s`.
    #[cfg(target_arch = "m68k")]
    fn step(&mut self, out: &mut [u8], written: &mut usize) -> Step {
        let range = out.as_mut_ptr_range();
        let mut state = State {
            input: self.input.bytes[self.input.at.min(self.input.bytes.len())..].as_ptr(),
            input_end: self.input.bytes.as_ptr_range().end,
            out: range.start.wrapping_add(*written),
            out_start: range.start,
            out_end: range.end,
            distance: u32::try_from(self.distance).unwrap_or(0),
            held: self.input.held.map_or(-1, i32::from),
        };
        // SAFETY: i puntatori vengono da `packed` e da `out`, validi e lunghi quanto dicono;
        // l'assembler legge solo il flusso fino alla fine della sequenza e scrive solo in `out`.
        let result = unsafe { hirahira_unpack(&raw mut state) };
        self.input.at = (state.input as usize).wrapping_sub(self.input.bytes.as_ptr() as usize);
        self.input.held = u8::try_from(state.held).ok();
        self.distance = state.distance as usize;
        *written = (state.out as usize).wrapping_sub(range.start as usize);
        match result {
            0 => Step::Full,
            1 => Step::End,
            _ => Step::Broken,
        }
    }
}

/// Lo stato del decodificatore in assembler, in quest'ordine (`call.s`).
#[cfg(target_arch = "m68k")]
#[repr(C)]
struct State {
    input: *const u8,
    input_end: *const u8,
    out: *mut u8,
    out_start: *mut u8,
    out_end: *mut u8,
    distance: u32,
    held: i32,
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" {
    /// Decodifica sequenze intere fino alla fine del flusso o dell'uscita: 0 se la prossima non
    /// ci sta, 1 alla fine, 2 se il flusso è rotto.
    fn hirahira_unpack(state: *mut State) -> u32;
}

/// Decodifica `packed` in `out` e dice quanti byte ha scritto. Nulla se il flusso è rotto: finisce
/// prima della fine, copia da prima dell'inizio, ripete una distanza che non c'è o non sta in `out`.
#[must_use]
pub fn unpack(packed: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut written = 0;
    match Decoder::new(packed).step(out, &mut written) {
        Step::End => Some(written),
        Step::Full | Step::Broken => None,
    }
}

/// La distanza più lunga del formato: quanto dell'uscita deve restare dietro la sequenza.
const WINDOW: usize = 65_536;

/// Decodifica `packed` come [`unpack`], ma senza tenere tutta l'uscita: la scrive in `buffer`, e
/// passa a `emit` ogni riga di `row` byte appena finita, con il suo numero; alla fine anche
/// l'ultima riga a metà, se c'è. Quando `buffer` è pieno, gli ultimi 64 KB, la distanza più
/// lunga, tornano all'inizio, e si continua dopo. `buffer` deve tenere 64 KB più la sequenza più
/// lunga, al più altri 128 KB; con un buffer di 240 KB un dipinto di 320 KB si sposta una volta
/// sola. Dice quanti byte ha scritto; nulla se il flusso è rotto o il buffer è corto.
pub fn unpack_rows(
    packed: &[u8],
    buffer: &mut [u8],
    row: usize,
    mut emit: impl FnMut(usize, &[u8]),
) -> Option<usize> {
    if row == 0 {
        return None;
    }
    let mut decoder = Decoder::new(packed);
    let (mut written, mut emitted, mut rows, mut moved) = (0, 0, 0, 0);
    loop {
        let step = decoder.step(buffer, &mut written);
        while emitted + row <= written {
            emit(rows, &buffer[emitted..emitted + row]);
            emitted += row;
            rows += 1;
        }
        match step {
            Step::End => {
                if emitted < written {
                    emit(rows, &buffer[emitted..written]);
                }
                return Some(moved + written);
            }
            Step::Broken => return None,
            Step::Full => {
                let keep = written.saturating_sub(WINDOW).min(emitted);
                if keep == 0 {
                    return None;
                }
                buffer.copy_within(keep..written, 0);
                (written, emitted, moved) = (written - keep, emitted - keep, moved + keep);
            }
        }
    }
}
