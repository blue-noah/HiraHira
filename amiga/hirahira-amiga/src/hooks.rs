//! The places, in the system's copper lists, from which the game swaps buffers without
//! `ChangeScreenBuffer`.
//!
//! When interlaced the View has two lists, one for the long field and one for the short one
//! (`LOFCprList` and `SHFCprList`). Shortly before the first line of the screen each writes the
//! bitplane pointers for its field: the short one's a line lower. Then, at the first line, our
//! `UCopList` jumps to our list ([`crate::copper`]). The game's two changes, the buffer to show and
//! the list with the new colours, are therefore a few values of those `MOVE`s: 12 words for the six
//! planes and 2 for the jump, in each of the two lists.
//!
//! Why not in our list: the copper gets there at the first line of the screen, around the middle
//! of colour clock 20, and the bitplanes start fetching at `DDFSTRT`, `$38`. Twelve `MOVE`s take
//! 96: the first line would start from the system's pointers and all the others would inherit
//! the shift.
//!
//! Here the places are searched in a list, word by word, without touching the memory: the search
//! is tested on the Mac too.

/// The screen's planes.
pub const PLANES: usize = 6;
/// The words to write in a list: two per plane and two for the jump.
pub const WRITES: usize = 2 * PLANES + 2;
/// The `BPL1PTH` register; the plane pointers follow 4 bytes apart.
const BPL1PTH: u16 = 0x0E0;
/// The registers of the jump to the second list.
const COP2LCH: u16 = 0x084;
const COP2LCL: u16 = 0x086;

/// The places of a system list, as indices of the value words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hooks {
    /// For each plane, the values of `BPLxPTH` and `BPLxPTL`.
    pub planes: [[usize; 2]; PLANES],
    /// How far the system's pointer is from the plane: 0, or one row in the short field.
    pub offsets: [i32; PLANES],
    /// The values of `COP2LCH` and `COP2LCL` of the jump to our list.
    pub jump: [usize; 2],
    /// The beam lines, from the first wait before these `MOVE`s to the last: the copper runs them
    /// there, or shortly after.
    pub lines: (u16, u16),
}

/// The planes of a buffer, the addresses of their first bytes.
pub type Planes = [u32; PLANES];

impl Hooks {
    /// Searches the places in `words`, a copper list that ends with `$FFFF $FFFE`. The pointers
    /// are those of `shown` within `reach` bytes; the jump goes to one of the `lists`.
    #[must_use]
    pub fn find(words: &[u16], shown: &Planes, lists: &[u32; 2], reach: u32) -> Option<Self> {
        let mut planes: [Option<[usize; 2]>; PLANES] = [None; PLANES];
        let mut offsets = [0; PLANES];
        let mut jump = None;
        // The last value seen for each half of each pointer, and for COP2LCH.
        let mut last: [[Option<usize>; 2]; PLANES] = [[None; 2]; PLANES];
        let mut high_jump = None;
        // The line of the last wait, and how many times the 8-bit counter has restarted from 0.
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
                // A wait, or a conditional skip: only the line of the waits counts.
                if value & 1 == 0 {
                    let low = code >> 8;
                    // After line 255 the counter restarts from 0.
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

    /// The words to write, index and value, for the list to show `planes` and jump to `list`.
    #[must_use]
    pub fn writes(&self, planes: &Planes, list: u32) -> [(usize, u16); WRITES] {
        let mut writes = [(0, 0); WRITES];
        for (plane, ((place, offset), base)) in self.planes.iter().zip(self.offsets).zip(planes).enumerate() {
            let pointer = base.wrapping_add_signed(offset);
            #[allow(clippy::cast_possible_truncation, reason = "the two halves of an address")]
            {
                writes[2 * plane] = (place[0], (pointer >> 16) as u16);
                writes[2 * plane + 1] = (place[1], pointer as u16);
            }
        }
        #[allow(clippy::cast_possible_truncation, reason = "the two halves of an address")]
        {
            writes[2 * PLANES] = (self.jump[0], (list >> 16) as u16);
            writes[2 * PLANES + 1] = (self.jump[1], list as u16);
        }
        writes
    }

    /// The registers of the places, with the index of the code word: if the list no longer has them,
    /// the system has rebuilt it.
    #[must_use]
    pub fn registers(&self) -> [(usize, u16); WRITES] {
        let mut registers = [(0, 0); WRITES];
        for (plane, place) in self.planes.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation, reason = "at most 8 planes")]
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
#[allow(clippy::cast_possible_truncation, reason = "tests on small, known addresses")]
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

    /// A list like the Kickstart's: first the high halves, then the low ones, then the jump.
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
