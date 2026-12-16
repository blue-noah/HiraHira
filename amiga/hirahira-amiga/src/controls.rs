//! Il tempo e i comandi: 6 tick ogni 5 fotogrammi, i tasti e il joystick come pulsanti del core.

use hirahira_core::Buttons;

/// Il core avanza a 60 tick al secondo e lo schermo PAL a 50 fotogrammi: uno per fotogramma e
/// due nel quinto, 60 tick in 50 fotogrammi (piano, sezione 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    frame: u8,
}

impl Pace {
    /// I tick del prossimo fotogramma.
    pub const fn ticks(&mut self) -> u8 {
        self.frame = (self.frame + 1) % 5;
        if self.frame == 0 { 2 } else { 1 }
    }

    /// Di quanti quinti di tick il tempo vero del fotogramma è avanti rispetto ai tick fatti,
    /// dopo [`Pace::ticks`]: 1, 2, 3, 4 e 0 nei cinque fotogrammi. I tick fatti sono 1, 2, 3, 4 e
    /// 6, il tempo vero 1,2, 2,4, 3,6, 4,8 e 6: con i quinti la coppia scende di un tratto uguale a
    /// ogni fotogramma.
    #[must_use]
    pub const fn fifths(&self) -> u8 {
        self.frame
    }
}

/// Quanti fotogrammi del video sono passati da un giro all'altro, dall'EClock: se il disegno
/// non sta in un fotogramma, il core fa comunque i tick del tempo vero. Ogni giro comincia
/// dopo un vblank, quindi basta arrotondare, senza portarsi dietro resti: il periodo stimato
/// dall'EClock non è mai esatto, e un resto accumulato conterebbe prima o poi un fotogramma in
/// più. Al massimo tre per volta: dopo una pausa lunga, come il cambio di dipinto, il gioco
/// non salta avanti.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frames {
    last: Option<u32>,
}

impl Frames {
    /// Il massimo di fotogrammi contati in un giro.
    pub const MAX: u32 = 3;

    /// I fotogrammi passati fino a `now`, in tick dell'EClock, con `period` tick per
    /// fotogramma: arrotondati, almeno uno e al massimo [`Frames::MAX`].
    pub fn passed(&mut self, now: u32, period: u32) -> u32 {
        let period = period.max(1);
        let Some(last) = self.last.replace(now) else {
            return 1;
        };
        let elapsed = now.wrapping_sub(last);
        (elapsed.saturating_add(period / 2) / period).clamp(1, Self::MAX)
    }
}

/// Un tasto della tastiera dell'Amiga, per codice raw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Left,
    Right,
    Clockwise,
    CounterClockwise,
    Drop,
    Quit,
}

/// Il tasto di un codice raw, senza il bit del rilascio.
const fn key(code: u8) -> Option<Key> {
    match code {
        // A e D no: D è del livello di debug. W, S e Q restano, senza le loro compagne.
        0x4F => Some(Key::Left),                    // ←
        0x4E => Some(Key::Right),                   // →
        0x4C | 0x32 | 0x11 => Some(Key::Clockwise), // ↑, X e W
        0x31 | 0x10 => Some(Key::CounterClockwise), // Z e Q
        0x4D | 0x21 => Some(Key::Drop),             // ↓ e S
        0x45 => Some(Key::Quit),                    // Esc
        _ => None,
    }
}

/// Il bit del rilascio nei codici raw.
const RELEASE: u16 = 0x80;

/// I tasti tenuti premuti, dagli eventi `IDCMP_RAWKEY`, e il joystick letto a ogni fotogramma.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls {
    /// Un bit per codice raw: il tasto è giù. Un bit e non un contatore, perché la ripetizione
    /// automatica della tastiera manda più pressioni per un solo rilascio.
    down: u128,
    quit: bool,
}

/// I codici raw di un'azione, come bit di [`Controls::down`].
const fn codes(wanted: Key) -> u128 {
    let mut mask = 0;
    let mut code = 0;
    while code < 128 {
        if let Some(found) = key(code)
            && found as u8 == wanted as u8
        {
            mask |= 1 << code;
        }
        code += 1;
    }
    mask
}

impl Controls {
    /// Un evento della tastiera: il codice raw, con il bit del rilascio.
    pub fn key(&mut self, code: u16) {
        let Some(raw) = u8::try_from(code & !RELEASE).ok().filter(|raw| key(*raw).is_some()) else {
            return;
        };
        if code & RELEASE == 0 {
            self.down |= 1 << raw;
            self.quit |= key(raw) == Some(Key::Quit);
        } else {
            self.down &= !(1 << raw);
        }
    }

    /// Dimentica i tasti tenuti, per esempio quando la finestra perde la tastiera.
    pub const fn release_all(&mut self) {
        self.down = 0;
    }

    /// Vero dopo Esc.
    #[must_use]
    pub const fn quit(&self) -> bool {
        self.quit
    }

    /// I pulsanti del core, con i bit del joystick di `ReadJoyPort` (zero se non c'è).
    #[must_use]
    pub fn buttons(&self, joystick: Joystick) -> Buttons {
        // I codici di ogni azione si contano mentre si compila: qui, a ogni semiquadro, il ciclo
        // sui 128 codici con le maschere a 128 bit costava al 68020 qualche millesimo di secondo.
        const LEFT: u128 = codes(Key::Left);
        const RIGHT: u128 = codes(Key::Right);
        const CLOCKWISE: u128 = codes(Key::Clockwise);
        const COUNTER_CLOCKWISE: u128 = codes(Key::CounterClockwise);
        const DROP: u128 = codes(Key::Drop);
        let pressed = |codes: u128| self.down & codes != 0;
        let mut buttons = Buttons::NONE;
        if pressed(LEFT) || joystick.left {
            buttons = buttons.with(Buttons::LEFT);
        }
        if pressed(RIGHT) || joystick.right {
            buttons = buttons.with(Buttons::RIGHT);
        }
        if pressed(CLOCKWISE) || joystick.fire || joystick.up {
            buttons = buttons.with(Buttons::ROTATE_CLOCKWISE);
        }
        if pressed(COUNTER_CLOCKWISE) || joystick.blue {
            buttons = buttons.with(Buttons::ROTATE_COUNTER_CLOCKWISE);
        }
        if pressed(DROP) || joystick.down {
            buttons = buttons.with(Buttons::SOFT_DROP);
        }
        buttons
    }
}

/// Il joystick, o il pad CD32, nella porta 2.
#[allow(clippy::struct_excessive_bools, reason = "un bit per direzione e pulsante, come l'hardware")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joystick {
    /// Sinistra.
    pub left: bool,
    /// Destra.
    pub right: bool,
    /// Su: gira in senso orario, come ↑.
    pub up: bool,
    /// Giù: scende più veloce.
    pub down: bool,
    /// Il fuoco, o il rosso del pad: gira in senso orario.
    pub fire: bool,
    /// Il blu del pad CD32: gira in senso antiorario.
    pub blue: bool,
}

impl Joystick {
    /// Dai bit di `ReadJoyPort` di lowlevel.library: solo joystick e pad, non il mouse.
    #[must_use]
    pub const fn from_port(bits: u32) -> Self {
        let kind = bits & 0xF000_0000;
        if kind != 1 << 28 && kind != 3 << 28 {
            return Self::NONE;
        }
        Self {
            left: bits & 1 << 1 != 0,
            right: bits & 1 != 0,
            up: bits & 1 << 3 != 0,
            down: bits & 1 << 2 != 0,
            fire: bits & 1 << 22 != 0,
            blue: bits & 1 << 23 != 0,
        }
    }

    /// Dai registri, senza lowlevel.library: `JOY1DAT` e il bit /FIR1 della porta A del CIA-A,
    /// basso quando il fuoco è premuto.
    #[must_use]
    pub const fn from_registers(joy1dat: u16, ciaa_pra: u8) -> Self {
        let right = joy1dat & 1 << 1 != 0;
        let left = joy1dat & 1 << 9 != 0;
        let x1 = joy1dat & 1 << 1 != 0;
        let y1 = joy1dat & 1 << 9 != 0;
        let x0 = joy1dat & 1 != 0;
        let y0 = joy1dat & 1 << 8 != 0;
        Self { left, right, up: y1 ^ y0, down: x1 ^ x0, fire: ciaa_pra & 1 << 7 == 0, blue: false }
    }

    /// Nessun controller.
    pub const NONE: Self =
        Self { left: false, right: false, up: false, down: false, fire: false, blue: false };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d_is_left_to_the_debug_layer_and_a_moves_nothing() {
        let mut controls = Controls::default();
        controls.key(0x22);
        controls.key(0x20);
        assert_eq!(controls, Controls::default());
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn frames_follow_the_clock() {
        let mut frames = Frames::default();
        assert_eq!(frames.passed(1000, 100), 1);
        // Puntuale, poco prima e poco dopo: un fotogramma.
        assert_eq!(frames.passed(1100, 100), 1);
        assert_eq!(frames.passed(1197, 100), 1);
        assert_eq!(frames.passed(1300, 100), 1);
        // Due fotogrammi, anche con un periodo stimato un poco corto.
        assert_eq!(frames.passed(1504, 100), 2);
        // Una pausa lunga ne conta al massimo tre.
        assert_eq!(frames.passed(5000, 100), Frames::MAX);
        // L'EClock che gira da 0xFFFF_FFFF a zero.
        let mut frames = Frames::default();
        frames.passed(u32::MAX - 49, 100);
        assert_eq!(frames.passed(150, 100), 2);
    }

    #[test]
    fn six_ticks_go_in_every_five_frames() {
        let mut pace = Pace::default();
        let ticks: Vec<u8> = (0..10).map(|_| pace.ticks()).collect();
        assert_eq!(ticks, [1, 1, 1, 1, 2, 1, 1, 1, 1, 2]);
        assert_eq!(ticks.iter().map(|&t| u32::from(t)).sum::<u32>(), 12);
    }

    #[test]
    fn arrows_and_letters_press_the_buttons_until_released() {
        let mut controls = Controls::default();
        controls.key(0x4F);
        controls.key(0x31);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::LEFT.with(Buttons::ROTATE_COUNTER_CLOCKWISE));
        controls.key(0x4F | 0x80);
        controls.key(0x31 | 0x80);
        controls.key(0x32);
        controls.key(0x21);
        controls.key(0x4E);
        assert_eq!(
            controls.buttons(Joystick::NONE),
            Buttons::RIGHT.with(Buttons::ROTATE_CLOCKWISE).with(Buttons::SOFT_DROP)
        );
        controls.release_all();
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn two_keys_for_the_same_button_release_together() {
        let mut controls = Controls::default();
        controls.key(0x4D);
        controls.key(0x21);
        controls.key(0x4D | 0x80);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::SOFT_DROP);
        controls.key(0x21 | 0x80);
        controls.key(0x21 | 0x80);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn a_key_held_until_it_repeats_is_released_by_one_release() {
        let mut controls = Controls::default();
        // ↓ tenuto: la ripetizione automatica manda altre pressioni, poi un solo rilascio.
        for _ in 0..5 {
            controls.key(0x4D);
        }
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::SOFT_DROP);
        controls.key(0x4D | 0x80);
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
    }

    #[test]
    fn escape_quits_and_other_keys_do_nothing() {
        let mut controls = Controls::default();
        controls.key(0x40);
        controls.key(0x1FF);
        assert!(!controls.quit());
        assert_eq!(controls.buttons(Joystick::NONE), Buttons::NONE);
        controls.key(0x45);
        assert!(controls.quit());
    }

    #[test]
    fn the_joystick_moves_drops_and_fire_turns_clockwise() {
        let stick = Joystick::from_port(3 << 28 | 1 << 1 | 1 << 2 | 1 << 22);
        assert_eq!(
            Controls::default().buttons(stick),
            Buttons::LEFT.with(Buttons::ROTATE_CLOCKWISE).with(Buttons::SOFT_DROP)
        );
        let pad = Joystick::from_port(1 << 28 | 1 | 1 << 3 | 1 << 23);
        assert_eq!(
            Controls::default().buttons(pad),
            Buttons::RIGHT.with(Buttons::ROTATE_CLOCKWISE).with(Buttons::ROTATE_COUNTER_CLOCKWISE)
        );
    }

    #[test]
    fn a_mouse_or_an_empty_port_is_not_a_joystick() {
        assert_eq!(Joystick::from_port(2 << 28 | 0xFF), Joystick::NONE);
        assert_eq!(Joystick::from_port(0x00FF_FFFF), Joystick::NONE);
    }

    #[test]
    fn the_registers_give_directions_and_fire() {
        // Destra: bit 1; sinistra: bit 9; giù: bit 1 xor bit 0; su: bit 9 xor bit 8.
        let only = |bits| Controls::default().buttons(Joystick::from_registers(bits, 0xFF));
        assert_eq!(only(0b11), Buttons::RIGHT);
        assert_eq!(only(0b11 << 8), Buttons::LEFT);
        assert_eq!(only(0b01), Buttons::SOFT_DROP);
        assert_eq!(only(0b01 << 8), Buttons::ROTATE_CLOCKWISE);
        assert!(Joystick::from_registers(0, 0x7F).fire);
        assert_eq!(Joystick::from_registers(0, 0xFF), Joystick::NONE);
    }
}
