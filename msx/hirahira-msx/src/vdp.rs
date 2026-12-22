//! The V9968's ports and registers.

unsafe extern "C" {
    /// `OUT (port), value`.
    fn port_out(port: u8, value: u8);
    /// `IN (port)`.
    fn port_in(port: u8) -> u8;
}

/// The ports of the VDP built into the machine. A V9968 on a cartridge answers from 88h (plan,
/// phase 7).
const BASE: u8 = 0x98;
/// The registers and the status.
const CONTROL: u8 = BASE + 1;
/// The V9968's own port: the interrupt flags and the lock of the extended registers.
const INTERRUPTS: u8 = BASE + 4;
/// The ID the V9968 gives in S#1 when it is unlocked and in its extended mode.
const V9968: u8 = 3;

fn output(port: u8, value: u8) {
    // SAFETY: only the VDP's ports, with the interrupts off.
    unsafe { port_out(port, value) };
}

fn register(number: u8, value: u8) {
    output(CONTROL, value);
    output(CONTROL, 0x80 | number);
}

/// Status register `number`; then S#0 again, as the BIOS expects.
fn status(number: u8) -> u8 {
    register(15, number);
    // SAFETY: as in `output`.
    let value = unsafe { port_in(CONTROL) };
    register(15, 0);
    value
}

/// Unlocks the V9968's extended registers and puts it in its extended mode, as its Technical Data
/// Book says (sections 2.7 and 3.1): whether it is a V9968.
pub fn unlock() -> bool {
    output(INTERRUPTS, 0); // bit 7 = 0: the lock off
    register(21, 0x3A); // V58 = 0: the extended mode; the other bits as HRA!'s demos have them
    (status(1) >> 1) & 0x1F == V9968
}
