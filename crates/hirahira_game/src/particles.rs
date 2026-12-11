//! Petali e stelline: decorazioni che vivono qualche secondo e non toccano la partita.

use hirahira_core::Cell;

use crate::scene::{Image, Sprite, Tint};

/// Una decorazione in volo.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Particle {
    image: Image,
    x: f32,
    y: f32,
    speed_x: f32,
    speed_y: f32,
    rotation: f32,
    spin: f32,
    scale: f32,
    growth: f32,
    age: u16,
    life: u16,
}

impl Particle {
    fn tick(&mut self) {
        self.age += 1;
        self.x += self.speed_x;
        self.y += self.speed_y;
        self.rotation += self.spin;
        self.scale += self.growth;
        if matches!(self.image, Image::Petal(..)) {
            self.speed_x += WIND;
            self.speed_y -= GRAVITY;
        }
    }

    fn is_alive(&self) -> bool {
        self.age < self.life
    }

    /// Si dissolve nell'ultimo terzo della vita.
    fn opacity(&self) -> f32 {
        let left = f32::from(self.life - self.age.min(self.life));
        (3.0 * left / f32::from(self.life)).min(1.0)
    }

    fn sprite(&self) -> Sprite {
        Sprite {
            rotation: self.rotation,
            opacity: self.opacity(),
            ..Sprite::new(self.image, self.x, self.y).scaled(self.scale)
        }
    }
}

/// Quanto il vento spinge i petali verso destra, a ogni tick.
const WIND: f32 = 0.000_8;
/// Quanto i petali scendono, a ogni tick.
const GRAVITY: f32 = 0.000_6;
const PETALS_PER_CELL: u8 = 3;
const PETAL_SHAPES: u32 = 3;
const PETAL_LIFE: u16 = 100;
const SPARKLE_LIFE: u16 = 24;

/// Tutte le decorazioni in volo.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Particles {
    items: Vec<Particle>,
    random: u32,
}

impl Default for Particles {
    fn default() -> Self {
        Self { items: Vec::new(), random: 0x2545_F491 }
    }
}

impl Particles {
    /// Il vento porta via la cella al centro (x, y): una stellina e qualche petalo.
    pub(crate) fn burst(&mut self, cell: Cell, x: f32, y: f32) {
        let tint = match cell {
            Cell::Empty => return,
            Cell::Blossom(blossom) => Tint::Blossom(blossom),
            Cell::Frost => Tint::Frost,
        };
        self.items.push(Particle {
            image: Image::Sparkle,
            x,
            y,
            speed_x: 0.0,
            speed_y: 0.0,
            rotation: 0.0,
            spin: 0.02,
            scale: 0.6,
            growth: 0.025,
            age: 0,
            life: SPARKLE_LIFE,
        });
        for _ in 0..PETALS_PER_CELL {
            let shape = u8::try_from(self.next() % PETAL_SHAPES).unwrap_or(0);
            let petal = Particle {
                image: Image::Petal(shape, tint),
                x: x + self.between(-0.3, 0.3),
                y: y + self.between(-0.3, 0.3),
                speed_x: self.between(0.01, 0.05),
                speed_y: self.between(0.0, 0.03),
                rotation: self.between(0.0, core::f32::consts::TAU),
                spin: self.between(-0.08, 0.08),
                scale: self.between(0.35, 0.55),
                growth: 0.0,
                age: 0,
                life: PETAL_LIFE,
            };
            self.items.push(petal);
        }
    }

    /// Avanza di un tick e dimentica le decorazioni finite.
    pub(crate) fn tick(&mut self) {
        for particle in &mut self.items {
            particle.tick();
        }
        self.items.retain(Particle::is_alive);
    }

    /// Le decorazioni da disegnare.
    pub(crate) fn sprites(&self) -> impl Iterator<Item = Sprite> + '_ {
        self.items.iter().map(Particle::sprite)
    }

    /// Quante decorazioni sono in volo.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// Un numero tra `low` e `high`: il caso dei petali è solo estetico, separato da quello della partita.
    fn between(&mut self, low: f32, high: f32) -> f32 {
        let unit = f32::from(u16::try_from(self.next() >> 16).unwrap_or(0)) / 65_536.0;
        low + (high - low) * unit
    }

    fn next(&mut self) -> u32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::tests::close;
    use hirahira_core::Blossom;

    fn burst(cell: Cell) -> Particles {
        let mut particles = Particles::default();
        particles.burst(cell, 2.5, 3.5);
        particles
    }

    #[test]
    fn a_blossom_bursts_into_a_sparkle_and_petals_of_its_colour() {
        let particles = burst(Cell::Blossom(Blossom::Wisteria));
        let sprites: Vec<_> = particles.sprites().collect();
        assert_eq!(sprites.len(), 1 + usize::from(PETALS_PER_CELL));
        assert_eq!(sprites[0].image, Image::Sparkle);
        assert!(close(sprites[0].x, 2.5) && close(sprites[0].y, 3.5));
        for petal in &sprites[1..] {
            assert!(
                matches!(petal.image, Image::Petal(shape, Tint::Blossom(Blossom::Wisteria)) if shape < 3)
            );
            assert!((petal.x - 2.5).abs() <= 0.3 && (petal.y - 3.5).abs() <= 0.3);
            assert!((0.35..=0.55).contains(&petal.scale_x) && close(petal.scale_y, petal.scale_x));
            assert!(close(petal.opacity, 1.0));
        }
    }

    #[test]
    fn frost_bursts_into_white_petals_and_empty_cells_into_nothing() {
        assert!(
            burst(Cell::Frost)
                .sprites()
                .skip(1)
                .all(|petal| matches!(petal.image, Image::Petal(_, Tint::Frost)))
        );
        assert_eq!(burst(Cell::Empty).len(), 0);
    }

    #[test]
    fn petals_drift_with_the_wind_and_fade_away() {
        let mut particles = burst(Cell::Blossom(Blossom::Sakura));
        let start: Vec<_> = particles.sprites().collect();
        particles.tick();
        let after: Vec<_> = particles.sprites().collect();
        let (petal, moved) = (start[1], after[1]);
        assert!(moved.x > petal.x);
        assert!(close(moved.rotation - petal.rotation, particles.items[1].spin));
        assert!(particles.items[1].speed_x > 0.01);
        assert!(close(after[0].scale_x - start[0].scale_x, 0.025));
        assert!(close(after[0].x, start[0].x) && close(after[0].y, start[0].y));
        for _ in 1..PETAL_LIFE - 1 {
            particles.tick();
        }
        assert_eq!(particles.len(), usize::from(PETALS_PER_CELL));
        assert!(particles.sprites().all(|petal| petal.opacity < 0.05));
        particles.tick();
        assert_eq!(particles.len(), 0);
    }

    #[test]
    fn sparkles_fade_in_their_last_third() {
        let mut particles = burst(Cell::Frost);
        let sparkle = |particles: &Particles| particles.sprites().next().unwrap().opacity;
        for _ in 0..SPARKLE_LIFE / 3 * 2 {
            particles.tick();
        }
        assert!(close(sparkle(&particles), 1.0));
        particles.tick();
        assert!(sparkle(&particles) < 1.0);
        assert!(close(particles.items[0].speed_y, 0.0));
    }

    #[test]
    fn petals_vary_from_one_another() {
        let particles = burst(Cell::Blossom(Blossom::Jade));
        let petals: Vec<_> = particles.sprites().skip(1).collect();
        assert!(!close(petals[0].x, petals[1].x));
        assert!(!close(petals[1].rotation, petals[2].rotation));
    }
}
