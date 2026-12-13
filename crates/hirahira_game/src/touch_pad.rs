//! Dai gesti ai pulsanti della partita (ADR 0019): un tocco ruota, due dita ruotano indietro, ogni
//! cella trascinata in orizzontale sposta di una colonna e il dito trascinato in basso fa scendere
//! più in fretta finché non si alza.
//!
//! Un trascinamento veloce può percorrere più colonne in un frame, e un frame lento può contenere
//! molti tick. Per non perdere né raddoppiare niente, [`TouchPad::tick`] si chiede a ogni tick
//! ([`Session::advance_with`](crate::Session::advance_with)): ogni pressione breve resta premuta
//! esattamente un tick e lasciata il successivo, una dopo l'altra. Così il core la vede come un
//! tasto premuto e lasciato, e la ripetizione automatica non parte mai.

use std::collections::VecDeque;

use hirahira_core::Buttons;

use crate::gestures::{Direction, Gesture};

/// I pulsanti premuti dai gesti.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TouchPad {
    /// Tenuti finché il dito non si alza.
    held: Buttons,
    /// Le pressioni brevi in attesa.
    queue: VecDeque<Buttons>,
    /// Vero nel tick dopo una pressione breve, che resta lasciato.
    resting: bool,
}

impl TouchPad {
    /// Un gesto riconosciuto.
    pub fn gesture(&mut self, gesture: Gesture) {
        match gesture {
            Gesture::Tap => self.queue.push_back(Buttons::ROTATE_CLOCKWISE),
            Gesture::TwoFingerTap => self.queue.push_back(Buttons::ROTATE_COUNTER_CLOCKWISE),
            Gesture::Step(Direction::Left) => self.queue.push_back(Buttons::LEFT),
            Gesture::Step(Direction::Right) => self.queue.push_back(Buttons::RIGHT),
            Gesture::Drag(Direction::Down) => self.held = Buttons::SOFT_DROP,
            Gesture::Lift => self.held = Buttons::NONE,
            // Non c'è la caduta istantanea: in alto non succede niente, e scendere è già tenuto.
            // Tenere fermo un dito apre il menu: non è un pulsante della partita.
            Gesture::Drag(_) | Gesture::Step(Direction::Up | Direction::Down) | Gesture::Hold => {}
        }
    }

    /// I pulsanti premuti nel prossimo tick.
    pub fn tick(&mut self) -> Buttons {
        let pressed = if self.resting { None } else { self.queue.pop_front() };
        self.resting = pressed.is_some();
        self.held.with(pressed.unwrap_or(Buttons::NONE))
    }

    /// Dimentica tutto: in pausa o quando la finestra perde il fuoco.
    pub fn release_all(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
