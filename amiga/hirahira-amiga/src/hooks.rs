//! I posti, nelle liste del copper del sistema, da cui il gioco cambia buffer senza
//! `ChangeScreenBuffer`.
//!
//! Con l'interlacciato la View ha due liste, una per il semiquadro lungo e una per quello corto
//! (`LOFCprList` e `SHFCprList`). Poco prima della prima riga dello schermo ognuna scrive i
//! puntatori dei bitplane, per il suo semiquadro: quella del corto una riga più in basso. Poi, alla
//! prima riga, la nostra `UCopList` salta alla nostra lista ([`crate::copper`]). I due cambi del
//! gioco, il buffer da mostrare e la lista con i colori nuovi, sono quindi pochi valori di quei
//! `MOVE`: 12 parole per i sei piani e 2 per il salto, in ognuna delle due liste.
//!
//! Perché non nella nostra lista: il copper ci arriva alla prima riga dello schermo, a metà del
//! colour clock 20 circa, e i bitplane cominciano a leggere a `DDFSTRT`, `$38`. Dodici `MOVE` ne
//! prendono 96: il primo rigo partirebbe dai puntatori del sistema e tutti gli altri ne
//! erediterebbero lo spostamento.
//!
//! Qui si cercano i posti in una lista, parola per parola, senza toccare la memoria: la ricerca si
//! prova anche sul Mac.

/// I piani dello schermo.
pub const PLANES: usize = 6;
/// Le parole da scrivere in una lista: due per piano e due per il salto.
pub const WRITES: usize = 2 * PLANES + 2;
/// Il registro `BPL1PTH`; i puntatori dei piani seguono a 4 byte l'uno dall'altro.
const BPL1PTH: u16 = 0x0E0;
/// I registri del salto alla seconda lista.
const COP2LCH: u16 = 0x084;
const COP2LCL: u16 = 0x086;

/// I posti di una lista del sistema, come indici delle parole dei valori.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hooks {
    /// Per ogni piano, i valori di `BPLxPTH` e `BPLxPTL`.
    pub planes: [[usize; 2]; PLANES],
    /// Quanto il puntatore del sistema dista dal piano: 0, o una riga nel semiquadro corto.
    pub offsets: [i32; PLANES],
    /// I valori di `COP2LCH` e `COP2LCL` del salto alla nostra lista.
    pub jump: [usize; 2],
    /// Le righe del fascio, dalla prima attesa prima di questi `MOVE` all'ultima: il copper li
    /// esegue lì, o poco dopo.
    pub lines: (u16, u16),
}

/// I piani di un buffer, gli indirizzi dei loro primi byte.
pub type Planes = [u32; PLANES];

impl Hooks {
    /// Cerca i posti in `words`, una lista del copper che finisce con `$FFFF $FFFE`. I puntatori
    /// sono quelli di `shown` a meno di `reach` byte; il salto va a una delle `lists`.
    #[must_use]
    pub fn find(words: &[u16], shown: &Planes, lists: &[u32; 2], reach: u32) -> Option<Self> {
        let mut planes: [Option<[usize; 2]>; PLANES] = [None; PLANES];
        let mut offsets = [0; PLANES];
        let mut jump = None;
        // L'ultimo valore visto per ogni metà di ogni puntatore, e per COP2LCH.
        let mut last: [[Option<usize>; 2]; PLANES] = [[None; 2]; PLANES];
        let mut high_jump = None;
        // La riga dell'ultima attesa, e quante volte il contatore a 8 bit è ripartito da 0.
        let (mut wait, mut line, mut first, mut final_line) = (0_u16, 0_u16, u16::MAX, 0_u16);
        let mut found_at = |line: u16| {
            first = first.min(line);
            final_line = final_line.max(line);
        };
        for (at, &[code, value]) in words.as_chunks::<2>().0.iter().enumerate() {
            if code == 0xFFFF && value == 0xFFFE {
                break;
            }
            if code & 1 == 1 {
                // Un'attesa, o un salto condizionato: conta solo la riga delle attese.
                if value & 1 == 0 {
                    let low = code >> 8;
                    // Dopo la riga 255 il contatore riparte da 0.
                    if low < wait {
                        line += 0x100;
                    }
                    wait = low;
                    line = line & !0xFF | low;
                }
                continue;
            }
            let register = code & 0x1FE;
            let index = 2 * at + 1;
            if register == COP2LCH {
                high_jump = Some(index);
            } else if register == COP2LCL {
                if let Some(high) = high_jump {
                    let target = u32::from(words[high]) << 16 | u32::from(value);
                    if jump.is_none() && lists.contains(&target) {
                        jump = Some([high, index]);
                        found_at(line);
                    }
                }
            } else if let Some(plane) = register.checked_sub(BPL1PTH).map(|offset| usize::from(offset / 4))
                && plane < PLANES
            {
                last[plane][usize::from(register & 2 != 0)] = Some(index);
                if let ([Some(high), Some(low)], None) = (last[plane], planes[plane]) {
                    let pointer = u32::from(words[high]) << 16 | u32::from(words[low]);
                    let offset = pointer.wrapping_sub(shown[plane]).cast_signed();
                    if offset.unsigned_abs() <= reach {
                        planes[plane] = Some([high, low]);
                        offsets[plane] = offset;
                        found_at(line);
                    }
                }
            }
        }
        if planes.iter().any(Option::is_none) {
            return None;
        }
        Some(Self {
            planes: planes.map(Option::unwrap_or_default),
            offsets,
            jump: jump?,
            lines: (first, final_line),
        })
    }

    /// Le parole da scrivere, indice e valore, perché la lista mostri `planes` e salti a `list`.
    #[must_use]
    pub fn writes(&self, planes: &Planes, list: u32) -> [(usize, u16); WRITES] {
        let mut writes = [(0, 0); WRITES];
        for (plane, ((place, offset), base)) in self.planes.iter().zip(self.offsets).zip(planes).enumerate() {
            let pointer = base.wrapping_add_signed(offset);
            #[allow(clippy::cast_possible_truncation, reason = "le due metà di un indirizzo")]
            {
                writes[2 * plane] = (place[0], (pointer >> 16) as u16);
                writes[2 * plane + 1] = (place[1], pointer as u16);
            }
        }
        #[allow(clippy::cast_possible_truncation, reason = "le due metà di un indirizzo")]
        {
            writes[2 * PLANES] = (self.jump[0], (list >> 16) as u16);
            writes[2 * PLANES + 1] = (self.jump[1], list as u16);
        }
        writes
    }

    /// I registri dei posti, con l'indice della parola del codice: se la lista non li ha più, il
    /// sistema l'ha rifatta.
    #[must_use]
    pub fn registers(&self) -> [(usize, u16); WRITES] {
        let mut registers = [(0, 0); WRITES];
        for (plane, place) in self.planes.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation, reason = "al più 8 piani")]
            let high = BPL1PTH + 4 * plane as u16;
            registers[2 * plane] = (place[0] - 1, high);
            registers[2 * plane + 1] = (place[1] - 1, high + 2);
        }
        registers[2 * PLANES] = (self.jump[0] - 1, COP2LCH);
        registers[2 * PLANES + 1] = (self.jump[1] - 1, COP2LCL);
        registers
    }
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation, reason = "prove su indirizzi piccoli e noti")]
mod tests {
    use super::*;

    const ROW: u32 = 480;
    const SHOWN: Planes = [0x0003_FF80, 0x0003_FFD0, 0x0004_0020, 0x0004_0070, 0x0004_00C0, 0x0004_0110];
    const LISTS: [u32; 2] = [0x000B_21A0, 0x000B_2800];

    fn wait(words: &mut Vec<u16>, line: u16) {
        words.extend([(line & 0xFF) << 8 | 1, 0xFFFE]);
    }

    fn mv(words: &mut Vec<u16>, register: u16, value: u32) {
        words.extend([register, value as u16]);
    }

    /// Una lista come quella della Kickstart: prima le metà alte, poi le basse, poi il salto.
    fn kickstart(offset: u32, jump: u32) -> Vec<u16> {
        let mut words = vec![];
        wait(&mut words, 43);
        mv(&mut words, 0x108, 872);
        for (plane, base) in SHOWN.iter().enumerate() {
            mv(&mut words, BPL1PTH + 4 * plane as u16, (base + offset) >> 16);
        }
        for (plane, base) in SHOWN.iter().enumerate() {
            mv(&mut words, BPL1PTH + 2 + 4 * plane as u16, (base + offset) & 0xFFFF);
        }
        wait(&mut words, 44);
        mv(&mut words, COP2LCH, jump >> 16);
        mv(&mut words, COP2LCL, jump & 0xFFFF);
        mv(&mut words, 0x08A, 0);
        words.extend([0xFFFF, 0xFFFE]);
        words
    }

    #[test]
    fn finds_the_pointers_and_the_jump_of_the_long_field() {
        let words = kickstart(0, LISTS[1]);

        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();

        assert_eq!(hooks.planes, [[5, 17], [7, 19], [9, 21], [11, 23], [13, 25], [15, 27]]);
        assert_eq!(hooks.offsets, [0; PLANES]);
        assert_eq!(hooks.jump, [31, 33]);
        assert_eq!(hooks.lines, (43, 44));
    }

    #[test]
    fn keeps_the_row_of_the_short_field() {
        let words = kickstart(ROW, LISTS[0]);

        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();

        assert_eq!(hooks.offsets, [ROW.cast_signed(); PLANES]);
    }

    #[test]
    fn writes_the_other_buffer_with_the_same_row_and_the_new_list() {
        let words = kickstart(ROW, LISTS[0]);
        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();
        let other: Planes = [0x0012_0000, 0x0012_0050, 0x0012_00A0, 0x0012_00F0, 0x0012_0140, 0x0012_0190];

        let writes = hooks.writes(&other, LISTS[1]);

        let mut changed = words.clone();
        for (at, value) in writes {
            changed[at] = value;
        }
        assert_eq!(changed, {
            let mut expected = kickstart(ROW, LISTS[1]);
            for (plane, base) in other.iter().enumerate() {
                expected[5 + 2 * plane] = ((base + ROW) >> 16) as u16;
                expected[17 + 2 * plane] = (base + ROW) as u16;
            }
            expected
        });
    }

    #[test]
    fn pairs_halves_written_one_after_the_other() {
        let mut words = vec![];
        wait(&mut words, 40);
        for (plane, base) in SHOWN.iter().enumerate() {
            mv(&mut words, BPL1PTH + 4 * plane as u16, base >> 16);
            mv(&mut words, BPL1PTH + 2 + 4 * plane as u16, base & 0xFFFF);
        }
        wait(&mut words, 44);
        mv(&mut words, COP2LCH, LISTS[0] >> 16);
        mv(&mut words, COP2LCL, LISTS[0] & 0xFFFF);
        words.extend([0xFFFF, 0xFFFE]);

        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();

        assert_eq!(hooks.planes, [[3, 5], [7, 9], [11, 13], [15, 17], [19, 21], [23, 25]]);
        assert_eq!(hooks.lines, (40, 44));
    }

    #[test]
    fn skips_the_pointers_of_another_screen() {
        let mut words = vec![];
        wait(&mut words, 20);
        for plane in 0..PLANES as u16 {
            mv(&mut words, BPL1PTH + 4 * plane, 0x0001);
            mv(&mut words, BPL1PTH + 2 + 4 * plane, 0x0000);
        }
        words.extend(kickstart(0, LISTS[0]));

        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();

        assert_eq!(hooks.planes[0], [31, 43]);
        assert_eq!(hooks.lines, (43, 44));
    }

    #[test]
    fn finds_nothing_without_the_jump() {
        let mut words = kickstart(0, 0x0001_0000);

        assert_eq!(Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW), None);
        words.truncate(10);
        words.extend([0xFFFF, 0xFFFE]);
        assert_eq!(Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW), None);
    }

    #[test]
    fn stops_at_the_end_of_the_list() {
        let mut words = vec![0xFFFF, 0xFFFE];
        words.extend(kickstart(0, LISTS[0]));

        assert_eq!(Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW), None);
    }

    #[test]
    fn counts_lines_after_the_wrap_of_the_beam() {
        let mut words = vec![];
        wait(&mut words, 0xFF);
        wait(&mut words, 0x10);
        words.extend(kickstart(0, LISTS[0]));

        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();

        assert_eq!(hooks.lines, (256 + 43, 256 + 44));
    }

    #[test]
    fn names_the_registers_of_its_places() {
        let words = kickstart(0, LISTS[0]);
        let hooks = Hooks::find(&words, &SHOWN, &LISTS, 2 * ROW).unwrap();

        for (at, register) in hooks.registers() {
            assert_eq!(words[at], register);
        }
    }
}
