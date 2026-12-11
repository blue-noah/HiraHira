//! Generatore casuale deterministico: xorshift a 32 bit, facile da riscrivere su Amiga e MSX.

/// Sequenza pseudo-casuale riproducibile a partire da un seme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Random {
    state: u32,
}

/// Lo stato zero resterebbe zero per sempre: un seme zero usa questo valore.
const ZERO_SEED_REPLACEMENT: u32 = 0x9E37_79B9;

impl Random {
    pub(crate) const fn new(seed: u32) -> Self {
        Self { state: if seed == 0 { ZERO_SEED_REPLACEMENT } else { seed } }
    }

    pub(crate) const fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Un numero da 0 a `bound` - 1; con `bound` zero restituisce zero.
    #[allow(clippy::cast_possible_truncation, reason = "il resto è minore di bound, che è un u8")]
    pub(crate) const fn below(&mut self, bound: u8) -> u8 {
        if bound == 0 {
            return 0;
        }
        (self.next_u32() % bound as u32) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_sequence() {
        let mut first = Random::new(42);
        let mut second = Random::new(42);
        for _ in 0..100 {
            assert_eq!(first.next_u32(), second.next_u32());
        }
    }

    #[test]
    fn the_sequence_is_the_reference_xorshift() {
        let mut random = Random::new(1);
        assert_eq!(random.next_u32(), 270_369);
        assert_eq!(random.next_u32(), 67_634_689);
    }

    #[test]
    fn a_zero_seed_still_produces_numbers() {
        let mut random = Random::new(0);
        assert_eq!(random, Random::new(ZERO_SEED_REPLACEMENT));
        assert_ne!(random.next_u32(), 0);
    }

    #[test]
    fn below_stays_under_the_bound_and_covers_it() {
        let mut random = Random::new(7);
        let mut seen = [false; 5];
        for _ in 0..1000 {
            let value = random.below(5);
            assert!(value < 5);
            seen[usize::from(value)] = true;
        }
        assert!(seen.iter().all(|seen| *seen));
    }

    #[test]
    fn below_zero_is_zero_and_consumes_nothing() {
        let mut random = Random::new(7);
        assert_eq!(random.below(0), 0);
        assert_eq!(random, Random::new(7));
    }
}
