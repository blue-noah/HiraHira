//! Dai tocchi sullo schermo ai gesti (ADR 0019). Il riconoscitore è una macchina a stati pura:
//! riceve le dita che si posano, si muovono e si alzano, con il loro tempo, e restituisce gesti
//! che non sanno niente della partita. [`TouchPad`](crate::TouchPad) li traduce in pulsanti; con il
//! menu aperto i tocchi vanno al menu, e un dito tenuto fermo a lungo lo apre (ADR 0020).
//!
//! I gesti sono relativi e valgono su tutto lo schermo: conta quanto si muove il dito, non dove si
//! posa. Le misure sono in punti, i pixel CSS del browser.

use core::time::Duration;

/// Sotto questo movimento, in punti, un dito è fermo.
pub const TAP_SLOP: f32 = 10.0;
/// Un dito fermo che si alza entro questo tempo è un tocco; più tardi non è niente.
pub const TAP_TIME: Duration = Duration::from_millis(200);
/// Un dito solo che resta fermo almeno questo tempo è tenuto: [`Gesture::Hold`].
pub const HOLD_TIME: Duration = Duration::from_millis(600);

/// Che cosa fa un dito.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Finger {
    /// Si posa.
    Down,
    /// Si muove.
    Moved,
    /// Si alza.
    Up,
    /// Il sistema lo ha tolto, per esempio per una chiamata.
    Cancelled,
}

/// Un dito in un istante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Lo stesso finché il dito resta sullo schermo.
    pub id: u64,
    /// Che cosa fa.
    pub finger: Finger,
    /// Dove sta, in punti da sinistra.
    pub x: f32,
    /// Dove sta, in punti dall'alto.
    pub y: f32,
    /// Quando, da un istante qualsiasi purché sempre lo stesso.
    pub time: Duration,
}

/// Una direzione sullo schermo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Verso sinistra.
    Left,
    /// Verso destra.
    Right,
    /// Verso l'alto.
    Up,
    /// Verso il basso.
    Down,
}

/// Un gesto riconosciuto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gesture {
    /// Un dito si è posato e alzato in fretta, senza muoversi.
    Tap,
    /// Due dita si sono posate insieme e alzate in fretta, senza muoversi.
    TwoFingerTap,
    /// Un dito ha cominciato a trascinare in questa direzione. Fino a [`Gesture::Lift`] il
    /// trascinamento resta su questo asse: l'altro si ignora.
    Drag(Direction),
    /// Il dito che trascina ha percorso un'altra cella in questa direzione.
    Step(Direction),
    /// Il dito che trascinava si è alzato.
    Lift,
    /// Un dito solo è rimasto fermo per [`HOLD_TIME`]: arriva mentre è ancora giù, e quando si
    /// alza non ne viene altro.
    Hold,
}

/// L'asse di un trascinamento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// L'asse su cui il dito si è mosso di più; a pari merito vince l'orizzontale.
    fn of(dx: f32, dy: f32) -> Self {
        if dx.abs() >= dy.abs() { Self::Horizontal } else { Self::Vertical }
    }

    /// La coordinata su questo asse.
    const fn along(self, x: f32, y: f32) -> f32 {
        match self {
            Self::Horizontal => x,
            Self::Vertical => y,
        }
    }

    /// La direzione su questo asse: avanti è a destra o in basso.
    const fn direction(self, forwards: bool) -> Direction {
        match (self, forwards) {
            (Self::Horizontal, true) => Direction::Right,
            (Self::Horizontal, false) => Direction::Left,
            (Self::Vertical, true) => Direction::Down,
            (Self::Vertical, false) => Direction::Up,
        }
    }
}

/// Dove e quando si è posato un dito.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Landing {
    id: u64,
    x: f32,
    y: f32,
    time: Duration,
}

/// A che punto è il gesto.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// Nessun dito.
    Idle,
    /// Una o due dita posate e ancora ferme: può diventare un tocco o un trascinamento.
    /// `late` diventa vero se un dito è rimasto giù troppo a lungo per un tocco.
    Pending { landings: Vec<Landing>, late: bool },
    /// Un dito trascina su un asse. `anchor` è dove è stato fatto l'ultimo passo.
    Dragging { id: u64, axis: Axis, anchor: f32 },
    /// Il gesto non vale niente: troppe dita, due dita trascinate, un dito tolto dal sistema o il
    /// trascinamento già finito. Si aspetta che si alzino tutte.
    Spent,
}

/// Il riconoscitore dei gesti.
#[derive(Clone, Debug, PartialEq)]
pub struct Gestures {
    /// Le dita sullo schermo adesso.
    down: Vec<u64>,
    state: State,
}

impl Default for Gestures {
    fn default() -> Self {
        Self { down: Vec::new(), state: State::Idle }
    }
}

impl Gestures {
    /// Un dito si è posato, mosso o alzato; `cell` è il lato di una cella del campo, in punti.
    /// Restituisce i gesti che ne vengono, spesso nessuno.
    pub fn touch(&mut self, touch: Touch, cell: f32) -> Vec<Gesture> {
        let mut gestures = Vec::new();
        match touch.finger {
            Finger::Down => self.down(touch),
            Finger::Moved => self.moved(touch, cell, &mut gestures),
            Finger::Up | Finger::Cancelled => self.lifted(touch, &mut gestures),
        }
        gestures
    }

    /// Il tempo è arrivato a `time` senza che le dita si muovessero: se un dito solo è fermo da
    /// almeno [`HOLD_TIME`], è tenuto. Va chiesto spesso, per esempio a ogni frame.
    pub fn wait(&mut self, time: Duration) -> Option<Gesture> {
        let State::Pending { landings, .. } = &self.state else { return None };
        let [landing] = landings.as_slice() else { return None };
        if self.down.len() > 1 || time.saturating_sub(landing.time) < HOLD_TIME {
            return None;
        }
        self.state = State::Spent;
        Some(Gesture::Hold)
    }

    /// Dimentica tutte le dita, quando la finestra perde il fuoco: quelle ancora sullo schermo non
    /// contano più, finché non si alzano e si posano di nuovo.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    fn down(&mut self, touch: Touch) {
        if self.down.contains(&touch.id) {
            return;
        }
        self.down.push(touch.id);
        let landing = Landing { id: touch.id, x: touch.x, y: touch.y, time: touch.time };
        match &mut self.state {
            State::Idle => self.state = State::Pending { landings: vec![landing], late: false },
            State::Pending { landings, .. } if landings.len() == 1 => landings.push(landing),
            // Un terzo dito: non è un gesto che conosciamo.
            State::Pending { .. } => self.state = State::Spent,
            // Un dito in più mentre se ne trascina uno non cambia niente.
            State::Dragging { .. } | State::Spent => {}
        }
    }

    fn moved(&mut self, touch: Touch, cell: f32, gestures: &mut Vec<Gesture>) {
        match &mut self.state {
            State::Pending { landings, .. } => {
                let Some(landing) = landings.iter().find(|landing| landing.id == touch.id) else { return };
                let (dx, dy) = (touch.x - landing.x, touch.y - landing.y);
                if dx.hypot(dy) <= TAP_SLOP {
                    return;
                }
                if landings.len() > 1 {
                    // Due dita che si muovono non sono un gesto che conosciamo.
                    self.state = State::Spent;
                    return;
                }
                let axis = Axis::of(dx, dy);
                let mut anchor = axis.along(landing.x, landing.y);
                gestures.push(Gesture::Drag(axis.direction(axis.along(dx, dy) > 0.0)));
                steps(axis, &mut anchor, axis.along(touch.x, touch.y), cell, gestures);
                self.state = State::Dragging { id: touch.id, axis, anchor };
            }
            State::Dragging { id, axis, anchor } if *id == touch.id => {
                steps(*axis, anchor, axis.along(touch.x, touch.y), cell, gestures);
            }
            State::Idle | State::Dragging { .. } | State::Spent => {}
        }
    }

    fn lifted(&mut self, touch: Touch, gestures: &mut Vec<Gesture>) {
        let before = self.down.len();
        self.down.retain(|id| *id != touch.id);
        if self.down.len() == before {
            return;
        }
        match &mut self.state {
            State::Pending { .. } if touch.finger == Finger::Cancelled => self.state = State::Spent,
            State::Pending { landings, late } => {
                for landing in landings.iter().filter(|landing| landing.id == touch.id) {
                    *late |= touch.time.saturating_sub(landing.time) > TAP_TIME;
                }
            }
            State::Dragging { id, .. } if *id == touch.id => {
                gestures.push(Gesture::Lift);
                self.state = State::Spent;
            }
            State::Idle | State::Dragging { .. } | State::Spent => {}
        }
        if self.down.is_empty() {
            // Le dita di un tocco si sono alzate tutte, in tempo.
            if let State::Pending { landings, late: false } = &self.state {
                gestures.push(if landings.len() == 1 { Gesture::Tap } else { Gesture::TwoFingerTap });
            }
            self.state = State::Idle;
        }
    }
}

/// Un passo per ogni cella percorsa da `anchor`, dove è stato fatto l'ultimo. Per tornare indietro
/// di un passo il dito deve ripercorrere tutta la cella: un dito che trema sul confine non fa
/// avanti e indietro.
fn steps(axis: Axis, anchor: &mut f32, position: f32, cell: f32, gestures: &mut Vec<Gesture>) {
    let cell = cell.max(1.0);
    loop {
        let travel = position - *anchor;
        let forwards = travel >= cell;
        if !forwards && travel > -cell {
            return;
        }
        *anchor += if forwards { cell } else { -cell };
        gestures.push(Gesture::Step(axis.direction(forwards)));
    }
}

#[cfg(test)]
mod tests;
