//! Il codificatore LZ degli asset dell'Amiga: dipinti `.hhp` e tavole `.hhs`.
//!
//! Il formato è descritto con il decodificatore, `amiga/hirahira-amiga/src/unpack.rs`: a byte e
//! nibble come LZ4 e LZSA2, copie da 2 byte, distanze corte in un nibble o un byte, la distanza
//! ripetuta senza byte e la fine scritta nel flusso. Il 68030 lo decodifica senza moltiplicazioni
//! né bit da spostare uno alla volta.
//!
//! La scelta delle sequenze è ottima rispetto alle copie trovate: si cercano le copie con catene
//! di hash su due byte ([`DEPTH`] candidati per posizione, distanza fino a [`WINDOW`]), poi una
//! programmazione dinamica in avanti tiene per ogni posizione i [`ARRIVALS`] arrivi più economici,
//! in bit, con distanze ripetute diverse: così vede quando conviene ripetere una distanza. Le
//! copie lunghe almeno [`LONG`] si prendono intere, e le posizioni che coprono non cercano copie.

/// La distanza più grande.
pub const WINDOW: usize = 65_536;
/// I candidati che si guardano in ogni catena.
pub const DEPTH: usize = 96;
/// La lunghezza da cui una copia si prende intera.
pub const LONG: usize = 64;
/// Gli arrivi tenuti per ogni posizione.
pub const ARRIVALS: usize = 4;
/// La copia più lunga: la parola di 16 bit.
const MAX_LENGTH: usize = 65_535;
/// La copia più corta.
const MIN_LENGTH: usize = 2;
/// I letterali più lunghi di una sequenza: la parola di 16 bit.
const MAX_LITERALS: usize = 65_535;

/// Un modo di arrivare a una posizione: quanto costa, la distanza da ripetere, i letterali ancora
/// da scrivere, e da dove si viene (posizione, arrivo, lunghezza della copia; 0 per un letterale).
#[derive(Clone, Copy, Debug)]
struct Arrival {
    cost: u32,
    distance: u32,
    literals: u32,
    from: u32,
    slot: u8,
    length: u32,
}

/// I bit in più per `count` letterali.
const fn literal_bits(count: usize) -> u32 {
    if count < 3 {
        0
    } else if count < 18 {
        4
    } else if count < 273 {
        12
    } else {
        28
    }
}

/// I bit in più per una copia lunga `length`.
const fn length_bits(length: usize) -> u32 {
    if length < 9 {
        0
    } else if length < 24 {
        4
    } else if length < 279 {
        12
    } else {
        28
    }
}

/// I bit della distanza `distance`, se la distanza ripetuta è `repeat`.
const fn distance_bits(distance: usize, repeat: usize) -> u32 {
    if distance == repeat {
        0
    } else if distance <= 32 {
        4
    } else if distance <= 512 {
        8
    } else if distance <= 8704 {
        12
    } else {
        16
    }
}

/// Quanto sono uguali `data[at..]` e `data[at - distance..]`, fino a `limit`.
fn common(data: &[u8], at: usize, distance: usize, limit: usize) -> usize {
    let end = (at + limit).min(data.len());
    (at..end).take_while(|&next| data[next] == data[next - distance]).count()
}

/// La lunghezza della copia alla distanza `distance` in `at`. `ends` ricorda per ogni distanza
/// dove finisce l'ultima copia trovata: le posizioni vanno in avanti, e dentro una copia la fine
/// è la stessa, così una corsa lunga si misura una volta sola.
fn repeat_length(
    data: &[u8],
    at: usize,
    distance: usize,
    ends: &mut std::collections::HashMap<usize, usize>,
) -> usize {
    let end = match ends.get(&distance) {
        Some(&end) if end > at => end,
        _ => {
            let end = at + common(data, at, distance, data.len());
            ends.insert(distance, end);
            end
        }
    };
    (end - at).min(MAX_LENGTH)
}

/// Le copie possibili in ogni posizione: per ogni lunghezza nuova, la distanza più corta che la
/// raggiunge, in ordine di lunghezza.
fn matches(data: &[u8]) -> Vec<Vec<(usize, usize)>> {
    let mut heads = vec![usize::MAX; 1 << 16];
    let mut previous = vec![usize::MAX; data.len()];
    let mut found = vec![Vec::new(); data.len()];
    let mut skip_until = 0;
    for at in 0..data.len().saturating_sub(1) {
        let key = usize::from(data[at]) << 8 | usize::from(data[at + 1]);
        if at >= skip_until {
            let mut candidate = heads[key];
            let mut best = MIN_LENGTH - 1;
            for _ in 0..DEPTH {
                if candidate == usize::MAX || at - candidate > WINDOW {
                    break;
                }
                let length = common(data, at, at - candidate, MAX_LENGTH);
                if length > best {
                    best = length;
                    found[at].push((length, at - candidate));
                    if length >= LONG {
                        skip_until = at + length;
                        break;
                    }
                }
                candidate = previous[candidate];
            }
        }
        previous[at] = heads[key];
        heads[key] = at;
    }
    found
}

/// Mette l'arrivo `new` tra quelli di una posizione, se è tra i più economici: uno solo per
/// distanza ripetuta, in ordine di costo.
fn arrive(arrivals: &mut Vec<Arrival>, new: Arrival) {
    if let Some(same) = arrivals.iter().position(|arrival| arrival.distance == new.distance) {
        if arrivals[same].cost <= new.cost {
            return;
        }
        arrivals.remove(same);
    } else if arrivals.len() == ARRIVALS {
        if arrivals[ARRIVALS - 1].cost <= new.cost {
            return;
        }
        arrivals.pop();
    }
    let place = arrivals.iter().position(|arrival| arrival.cost > new.cost).unwrap_or(arrivals.len());
    arrivals.insert(place, new);
}

/// Un passo della scelta: letterale (`length` 0) o copia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Step {
    length: usize,
    distance: usize,
}

/// I passi più economici per `data`.
#[allow(clippy::cast_possible_truncation, reason = "posizioni e lunghezze stanno in u32")]
fn parse(data: &[u8]) -> Vec<Step> {
    let found = matches(data);
    let mut ends = std::collections::HashMap::new();
    let mut arrivals: Vec<Vec<Arrival>> = vec![Vec::with_capacity(ARRIVALS); data.len() + 1];
    arrivals[0].push(Arrival { cost: 0, distance: 0, literals: 0, from: 0, slot: 0, length: 0 });
    for at in 0..data.len() {
        let here = core::mem::take(&mut arrivals[at]);
        for (slot, arrival) in here.iter().enumerate() {
            let literals = arrival.literals as usize;
            let mut literal = *arrival;
            literal.cost += 8 + literal_bits(literals + 1) - literal_bits(literals);
            literal.literals += 1;
            literal.from = at as u32;
            literal.slot = slot as u8;
            literal.length = 0;
            arrive(&mut arrivals[at + 1], literal);
            let base = arrival.cost + 8 + literal_bits(literals);
            let repeat = arrival.distance as usize;
            let copy = |length: usize, distance: usize, arrivals: &mut [Vec<Arrival>]| {
                let cost = base + length_bits(length) + distance_bits(distance, repeat);
                let new = Arrival {
                    cost,
                    distance: distance as u32,
                    literals: 0,
                    from: at as u32,
                    slot: slot as u8,
                    length: length as u32,
                };
                arrive(&mut arrivals[at + length], new);
            };
            if repeat != 0 && repeat <= at {
                let longest = repeat_length(data, at, repeat, &mut ends);
                let shortest = if longest >= LONG { longest } else { MIN_LENGTH };
                for length in shortest..=longest {
                    copy(length, repeat, &mut arrivals);
                }
            }
            let mut shortest = MIN_LENGTH;
            for &(longest, distance) in &found[at] {
                let first = if longest >= LONG { longest } else { shortest };
                for length in first..=longest {
                    copy(length, distance, &mut arrivals);
                }
                shortest = longest + 1;
            }
        }
        arrivals[at] = here;
    }
    let last = &arrivals[data.len()];
    let (mut at, mut slot) = (
        data.len(),
        (0..last.len())
            .min_by_key(|&slot| last[slot].cost + literal_bits(last[slot].literals as usize))
            .unwrap_or(0),
    );
    let mut steps = Vec::new();
    while at > 0 {
        let arrival = arrivals[at][slot];
        steps.push(Step { length: arrival.length as usize, distance: arrival.distance as usize });
        (at, slot) = (arrival.from as usize, usize::from(arrival.slot));
    }
    steps.reverse();
    steps
}

/// Il flusso in uscita, con il posto del nibble che aspetta la sua metà bassa.
struct Output {
    bytes: Vec<u8>,
    held: Option<usize>,
}

impl Output {
    fn nibble(&mut self, value: usize) {
        let value = u8::try_from(value).unwrap_or(15) & 15;
        if let Some(at) = self.held.take() {
            self.bytes[at] |= value;
        } else {
            self.held = Some(self.bytes.len());
            self.bytes.push(value << 4);
        }
    }

    fn byte(&mut self, value: usize) {
        self.bytes.push(u8::try_from(value).unwrap_or(u8::MAX));
    }

    fn word(&mut self, value: usize) {
        self.bytes.extend(u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes());
    }

    /// Un numero esteso a partire da `base`: nibble, byte o parola.
    fn extended(&mut self, value: usize, base: usize) {
        if value < base + 15 {
            self.nibble(value - base);
        } else {
            self.nibble(15);
            if value < base + 15 + 255 {
                self.byte(value - base - 15);
            } else {
                self.byte(255);
                self.word(value);
            }
        }
    }

    /// Una sequenza: i letterali `literals`, poi la copia `length` alla distanza `distance`, con la
    /// distanza ripetuta `repeat`. Se `length` è 0 è la fine del flusso, se è 1 non c'è copia.
    fn sequence(&mut self, literals: &[u8], length: usize, distance: usize, repeat: usize) {
        let kind = match distance {
            _ if length < MIN_LENGTH || distance == repeat => 0b111,
            1..=32 => (distance - 1) & 1,
            33..=512 => 0b010 | (distance - 1) >> 8,
            513..=8704 => 0b100 | ((distance - 513) >> 8 & 1),
            _ => 0b110,
        };
        let count = literals.len();
        // Senza copia, la lunghezza è sempre «di più»: 7.
        let short = if length < MIN_LENGTH { 7 } else { (length - MIN_LENGTH).min(7) };
        let token = kind << 5 | count.min(3) << 3 | short;
        self.byte(token);
        if count >= 3 {
            self.extended(count, 3);
        }
        self.bytes.extend_from_slice(literals);
        if length < MIN_LENGTH {
            self.nibble(15);
            self.byte(255);
            self.word(length);
            return;
        }
        if length >= 9 {
            self.extended(length, 9);
        }
        match kind >> 1 {
            0 => self.nibble((distance - 1) >> 1),
            1 => self.byte((distance - 1) & 255),
            2 => {
                self.nibble((distance - 513) >> 9);
                self.byte((distance - 513) & 255);
            }
            _ if kind == 0b110 => self.word(distance - 1),
            _ => {}
        }
    }
}

/// `data` compresso: il flusso che `unpack` riporta a `data`.
#[must_use]
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut output = Output { bytes: Vec::new(), held: None };
    let (mut at, mut start, mut repeat) = (0, 0, 0);
    for step in parse(data) {
        if step.length == 0 {
            at += 1;
            if at - start == MAX_LITERALS {
                output.sequence(&data[start..at], 1, 0, repeat);
                start = at;
            }
            continue;
        }
        output.sequence(&data[start..at], step.length, step.distance, repeat);
        repeat = step.distance;
        at += step.length;
        start = at;
    }
    output.sequence(&data[start..at], 0, 0, repeat);
    output.bytes
}

#[cfg(test)]
#[path = "../../../../amiga/hirahira-amiga/src/unpack.rs"]
pub(crate) mod unpack;

#[cfg(test)]
mod tests {
    use super::unpack::{unpack, unpack_rows};
    use super::*;

    /// Codifica, decodifica e controlla che torni uguale; dice quanti byte pesa.
    fn round_trip(data: &[u8]) -> usize {
        let packed = pack(data);
        let mut out = vec![0xAA; data.len()];
        assert_eq!(unpack(&packed, &mut out), Some(data.len()));
        assert_eq!(out, data);
        assert_eq!(by_rows(&packed, 64, ROWS_BUFFER), Some(data.to_vec()), "riga per riga");
        packed.len()
    }

    /// Un buffer per [`unpack_rows`] che basta sempre: 64 KB di finestra, la sequenza più lunga,
    /// 65 535 letterali e una copia di 65 535 byte, e qualche riga.
    const ROWS_BUFFER: usize = 3 * 65_536 + 64 * 4;

    /// Decodifica riga per riga con un buffer di `buffer` byte e righe di `row`: le righe in
    /// ordine, attaccate, o nulla.
    fn by_rows(packed: &[u8], row: usize, buffer: usize) -> Option<Vec<u8>> {
        let mut buffer = vec![0x55; buffer];
        let mut out = Vec::new();
        let mut next = 0;
        let written = unpack_rows(packed, &mut buffer, row, |index, bytes| {
            assert_eq!(index, next, "le righe arrivano in ordine");
            next += 1;
            out.extend_from_slice(bytes);
        })?;
        assert_eq!(written, out.len());
        Some(out)
    }

    #[test]
    fn rows_need_a_buffer_longer_than_the_window_and_every_sequence() {
        let data = [noise(300, 256, 1), noise(300, 256, 1)].concat();
        let packed = pack(&data);
        assert_eq!(by_rows(&packed, 0, 4), None, "righe vuote");
        assert_eq!(by_rows(&packed, 16, 0), None, "buffer vuoto");
        assert_eq!(by_rows(&packed, 7, 7 * 99).map(|out| out == data), Some(true), "tutto nel buffer");
        assert_eq!(by_rows(&packed, 16, 30), None, "il buffer non tiene una sequenza");
        assert_eq!(by_rows(&packed, 16, 16 * 8), None, "la copia viene da più indietro del buffer");
        assert_eq!(by_rows(&packed[..packed.len() - 1], 64, ROWS_BUFFER), None, "il flusso finisce prima");
    }

    #[test]
    fn rows_longer_than_the_buffer_move_the_window_back_and_go_on() {
        // 300 KB di rumore poco vario, con copie a ogni distanza fino a 64 KB, in righe dispari:
        // il buffer di poco più di due finestre si sposta più volte.
        let mut data = noise(300_000, 6, 3);
        for at in (70_000..300_000).step_by(9_001) {
            let back = at - 65_536 + at % 7;
            data.copy_within(back..back + 500, at);
        }
        let packed = pack(&data);
        assert_eq!(by_rows(&packed, 641, ROWS_BUFFER).map(|out| out == data), Some(true));
        assert_eq!(
            by_rows(&packed, 641, 65_536 + 641).map(|out| out == data),
            Some(true),
            "una riga alla volta"
        );
        assert_eq!(by_rows(&packed, 641, 65_536), None, "il buffer tiene solo la finestra");
    }

    /// Byte pseudocasuali da `0` a `range - 1`, sempre gli stessi.
    fn noise(length: usize, range: u32, seed: u32) -> Vec<u8> {
        let mut state = seed.wrapping_mul(2_654_435_761) | 1;
        (0..length)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                u8::try_from(state % range).unwrap()
            })
            .collect()
    }

    #[test]
    fn nothing_packs_to_the_end_marker_alone() {
        let packed = pack(&[]);
        assert_eq!(packed, [0b1110_0111, 0xF0, 0xFF, 0, 0]);
        assert_eq!(unpack(&packed, &mut []), Some(0));
    }

    #[test]
    fn short_and_random_data_comes_back_as_literals() {
        for length in [1, 2, 3, 17, 18, 272, 273, 300, 1000] {
            let data = noise(length, 256, u32::try_from(length).unwrap());
            let size = round_trip(&data);
            assert!(size <= length + 8, "{length}: {size}");
        }
    }

    #[test]
    fn more_than_a_word_of_literals_is_split_into_sequences_without_copies() {
        // Una sequenza di de Bruijn: ogni coppia di byte compare una volta sola, niente copie.
        let mut data = Vec::new();
        let byte = |value: u16| u8::try_from(value).unwrap();
        for first in 0..256_u16 {
            data.push(byte(first));
            for second in first + 1..256 {
                data.extend([byte(first), byte(second)]);
            }
        }
        data.push(0);
        assert_eq!(data.len(), 65_537);
        let size = round_trip(&data);
        assert!(size < data.len() + 16, "{size}");
    }

    #[test]
    fn a_run_packs_to_a_few_bytes_with_an_overlapping_copy() {
        for length in [2, 9, 24, 279, 5000, 70_000] {
            let size = round_trip(&vec![7; length]);
            assert!(size < 16 + length / 10_000, "{length}: {size}");
        }
        assert!(round_trip(&b"abababababababababababab".repeat(40)) < 20, "una copia a distanza 2");
    }

    #[test]
    fn every_kind_of_distance_and_the_repeated_one_come_back() {
        // Un blocco casuale ripetuto a ogni distanza: corta, media, lunga e oltre 8704.
        for gap in [5, 31, 32, 33, 200, 511, 512, 513, 700, 8704, 8705, 30_000, 65_536] {
            let block = noise(40, 256, u32::try_from(gap).unwrap());
            let mut data = block.clone();
            data.extend(noise(gap - 40.min(gap), 256, 99));
            data.extend(&block);
            data.truncate(gap + 40);
            round_trip(&data);
        }
        // La stessa distanza due volte con un letterale diverso in mezzo: la seconda è ripetuta.
        let mut data = noise(300, 256, 5);
        let copy: Vec<u8> = data[..300].to_vec();
        data.extend(&copy[..100]);
        data.push(!copy[100]);
        data.extend(&copy[101..]);
        let size = round_trip(&data);
        assert!(size < 300 + 16, "{size}");
    }

    #[test]
    fn dithered_pixels_pack_well() {
        // Quattro colori retinati a caso in righe da 640 che si somigliano: come un dipinto.
        let row = noise(640, 4, 11);
        let mut data = Vec::new();
        for line in 0..64 {
            let mut next = row.clone();
            for (at, byte) in noise(640, 16, line).into_iter().enumerate() {
                if byte == 0 {
                    next[at] = (next[at] + 1) % 4;
                }
            }
            data.extend(next);
        }
        let (size, length) = (round_trip(&data), data.len());
        assert!(size < length / 3, "{size} di {length}");
    }

    #[test]
    fn a_broken_stream_is_refused() {
        let data = b"hirahira hirahira hirahira".repeat(4);
        let packed = pack(&data);
        let mut out = vec![0; data.len()];
        for cut in 0..packed.len() {
            assert_eq!(unpack(&packed[..cut], &mut out), None, "tagliato a {cut}");
            assert_eq!(by_rows(&packed[..cut], 8, 8 * 64), None, "riga per riga, tagliato a {cut}");
        }
        assert_eq!(unpack(&packed, &mut out[..data.len() - 1]), None, "non ci sta");
        assert_eq!(unpack(&pack(b"abc"), &mut [0; 2]), None, "i letterali non ci stanno");
        // Una copia prima dell'inizio: niente letterali, copia di 2 a distanza 1.
        assert_eq!(unpack(&[0b0000_0000, 0x00], &mut [0; 4]), None);
        assert_eq!(by_rows(&[0b0000_0000, 0x00], 4, 16), None);
        // Una distanza ripetuta prima di ogni copia.
        assert_eq!(unpack(&[0b1110_1000, b'a', 0x00], &mut [0; 4]), None);
        assert_eq!(by_rows(&[0b1110_1000, b'a', 0x00], 4, 16), None);
        // Il flusso finisce dove serve la distanza, di ogni tipo.
        for stream in
            [&[0b0000_0000][..], &[0b0100_0000], &[0b1000_0000], &[0b1000_0000, 0], &[0b1100_0000, 0]]
        {
            assert_eq!(unpack(stream, &mut [0; 4]), None, "{stream:?}");
            assert_eq!(by_rows(stream, 4, 16), None, "riga per riga, {stream:?}");
        }
    }

    #[test]
    fn the_costs_follow_the_format() {
        assert_eq!([0, 2, 3, 17, 18, 272, 273].map(literal_bits), [0, 0, 4, 4, 12, 12, 28]);
        assert_eq!([2, 8, 9, 23, 24, 278, 279].map(length_bits), [0, 0, 4, 4, 12, 12, 28]);
        assert_eq!(
            [(5, 5), (32, 0), (33, 0), (512, 0), (513, 0), (8704, 0), (8705, 0)]
                .map(|(distance, repeat)| distance_bits(distance, repeat)),
            [0, 4, 8, 8, 12, 12, 16]
        );
    }

    #[test]
    fn only_the_cheapest_arrivals_are_kept_one_per_repeated_distance() {
        let arrival = |cost, distance| Arrival { cost, distance, literals: 0, from: 0, slot: 0, length: 0 };
        let mut arrivals = Vec::new();
        for (cost, distance) in [(50, 1), (40, 2), (60, 3), (45, 4), (70, 5), (30, 1), (35, 1), (55, 6)] {
            arrive(&mut arrivals, arrival(cost, distance));
        }
        let kept: Vec<(u32, u32)> = arrivals.iter().map(|arrival| (arrival.cost, arrival.distance)).collect();
        assert_eq!(kept, [(30, 1), (40, 2), (45, 4), (55, 6)]);
    }
}
