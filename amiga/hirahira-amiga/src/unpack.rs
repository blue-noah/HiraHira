//! Il decodificatore del formato LZ degli asset: dipinti `.hhp` e tavole `.hhs`.
//!
//! Il codificatore è `pack.rs` di `hirahira_assets`, che include questo file nei suoi test con
//! `#[path]` per provare l'andata e il ritorno: per questo usa solo `core`, non alloca e non ha
//! codice `unsafe`.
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
struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
    held: Option<u8>,
}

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

    /// Un numero esteso: `base` più un nibble, poi `base + 15` più un byte, poi una parola.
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
        // `at` non supera mai la fine: ogni lettura avanza solo dopo averla controllata.
        let slice = self.bytes[self.at..].get(..count)?;
        self.at += count;
        Some(slice)
    }
}

/// Da quanti byte una copia che non si sovrappone passa a `copy_within`.
const LONG_COPY: usize = 32;

/// Decodifica `packed` in `out` e dice quanti byte ha scritto. Nulla se il flusso è rotto: finisce
/// prima della fine, copia da prima dell'inizio, ripete una distanza che non c'è o non sta in `out`.
#[must_use]
pub fn unpack(packed: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut input = Input { bytes: packed, at: 0, held: None };
    let mut written = 0_usize;
    let mut distance = 0_usize;
    loop {
        let token = input.byte()?;
        let mut literals = usize::from(token >> 3 & 3);
        if literals == 3 {
            literals = input.extended(3)?;
        }
        let end = written + literals;
        out.get_mut(written..end)?.copy_from_slice(input.take(literals)?);
        written = end;
        let mut length = usize::from(token & 7) + 2;
        if length == 9 {
            length = input.extended(9)?;
            if length == 0 {
                return Some(written);
            }
            if length == 1 {
                continue;
            }
        }
        let kind = token >> 5;
        let z = usize::from(kind & 1);
        distance = match kind >> 1 {
            0 => (usize::from(input.nibble()?) << 1 | z) + 1,
            1 => (z << 8 | usize::from(input.byte()?)) + 1,
            2 => (usize::from(input.nibble()?) << 9 | z << 8 | usize::from(input.byte()?)) + 513,
            _ if kind == 6 => input.word()? + 1,
            _ if distance == 0 => return None,
            _ => distance,
        };
        let from = written.checked_sub(distance)?;
        let end = written + length;
        if end > out.len() {
            return None;
        }
        if distance >= length && length >= LONG_COPY {
            out.copy_within(from..from + length, written);
        } else if distance == 1 && length >= LONG_COPY {
            let byte = out[from];
            out[written..end].fill(byte);
        } else {
            // Le copie corte, quasi tutte, byte per byte qui: chiamare memmove costa di più.
            // Va bene anche quando la copia si sovrappone a ciò che scrive.
            let window = &mut out[from..end];
            for at in distance..window.len() {
                window[at] = window[at - distance];
            }
        }
        written = end;
    }
}
