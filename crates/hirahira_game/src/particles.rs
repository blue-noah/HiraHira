//! Petals and sparkles: decorations that live a few seconds and do not touch the game.

use hirahira_core::{Cell, Position, Variety};

use crate::motion::{between, breath, flutter, sway};
use crate::scene::{Bloom, Image, Sprite, Tint};

/// A decoration in flight.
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
    /// Comes from the previous season (ADR 0018).
    previous: bool,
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

    /// Fades out in the last third of its life.
    fn opacity(&self) -> f32 {
        let left = f32::from(self.life - self.age.min(self.life));
        (3.0 * left / f32::from(self.life)).min(1.0)
    }

    fn sprite(&self) -> Sprite {
        Sprite {
            rotation: self.rotation,
            opacity: self.opacity(),
            previous: self.previous,
            ..Sprite::new(self.image, self.x, self.y).scaled(self.scale)
        }
    }
}

/// A blossom, or a bud with frost, that the wind has carried away from the field: its petals
/// finish their flight. It continues the blossom of the gust, with the same size and the same
/// motion, so the hand-over does not show.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    image: Image,
    /// The cell it left from: it gives the phase of the breath, the sway and the flutter.
    position: Position,
    x: f32,
    y: f32,
    scale: f32,
    age: u16,
    /// The peel when the gust left it, and in how many ticks it goes from there to 1.
    from: f32,
    life: f32,
    /// It is a blossom of the previous season (ADR 0018).
    previous: bool,
}

impl Flight {
    fn is_alive(&self) -> bool {
        f32::from(self.age) < self.life
    }

    fn sprite(&self, time: f32, alpha: f32) -> Sprite {
        let peel = between((self.from, 1.0), ((f32::from(self.age) + alpha) / self.life).min(1.0));
        let sprite =
            Sprite { previous: self.previous, ..Sprite::new(self.image, self.x, self.y).scaled(self.scale) };
        // Frost stays still as in the field; blossoms keep breathing, swaying and fluttering.
        if self.image == Image::Frost {
            return Sprite { bloom: Bloom { peel, ..Bloom::OPEN }, ..sprite };
        }
        Sprite {
            rotation: sway(time, self.position),
            bloom: Bloom { peel, flutter: Some(flutter(time, self.position)), ..Bloom::OPEN },
            ..sprite.scaled(self.scale * breath(time, self.position))
        }
    }
}

/// How much the wind pushes the petals to the right, on every tick.
const WIND: f32 = 0.000_8;
/// How much the petals sink, on every tick.
const GRAVITY: f32 = 0.000_6;
const PETALS_PER_CELL: u8 = 3;
const PETAL_SHAPES: u32 = 3;
const PETAL_LIFE: u16 = 100;
const SPARKLE_LIFE: u16 = 24;

/// All the decorations in flight.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Particles {
    items: Vec<Particle>,
    flights: Vec<Flight>,
    random: u32,
}

impl Default for Particles {
    fn default() -> Self {
        Self { items: Vec::new(), flights: Vec::new(), random: 0x2545_F491 }
    }
}

impl Particles {
    /// The wind carries away the cell centred at (x, y): a sparkle and a few petals.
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
            previous: false,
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
                previous: false,
            };
            self.items.push(petal);
        }
    }

    /// The wind has carried away the blossom or frost `image` of the cell `position`, centred at
    /// (x, y), of size `scale` and stripped as far as the peel `from`: its petals finish coming off
    /// and fly away in `life` ticks.
    pub(crate) fn blow(
        &mut self,
        image: Image,
        position: Position,
        (x, y): (f32, f32),
        (scale, from): (f32, f32),
        life: f32,
    ) {
        self.flights.push(Flight { image, position, x, y, scale, age: 0, from, life, previous: false });
    }

    /// A blossom of the ending season, centred at (x, y), lets a petal go in the wind that
    /// transforms it: smaller and slower than those of the gust.
    pub(crate) fn shed(&mut self, blossom: Variety, x: f32, y: f32) {
        let shape = u8::try_from(self.next() % PETAL_SHAPES).unwrap_or(0);
        let petal = Particle {
            image: Image::Petal(shape, Tint::Blossom(blossom)),
            x: x + self.between(-0.2, 0.2),
            y: y + self.between(-0.2, 0.2),
            speed_x: self.between(0.015, 0.035),
            speed_y: self.between(0.0, 0.015),
            rotation: self.between(0.0, core::f32::consts::TAU),
            spin: self.between(-0.05, 0.05),
            scale: self.between(0.3, 0.42),
            growth: 0.0,
            age: 0,
            life: PETAL_LIFE,
            previous: true,
        };
        self.items.push(petal);
    }

    /// The season has changed: the blossoms and petals still in flight stay of the ending season.
    pub(crate) fn retire(&mut self) {
        for particle in &mut self.items {
            particle.previous = true;
        }
        for flight in &mut self.flights {
            flight.previous = true;
        }
    }

    /// Advances by one tick and forgets the finished decorations.
    pub(crate) fn tick(&mut self) {
        for particle in &mut self.items {
            particle.tick();
        }
        self.items.retain(Particle::is_alive);
        for flight in &mut self.flights {
            flight.age += 1;
        }
        self.flights.retain(Flight::is_alive);
    }

    /// The decorations to draw: first the blossoms flying away, at `time` seconds and `alpha` of
    /// the way to the next tick, then petals and sparkles.
    pub(crate) fn sprites(&self, time: f32, alpha: f32) -> impl Iterator<Item = Sprite> + '_ {
        let flights = self.flights.iter().map(move |flight| flight.sprite(time, alpha));
        flights.chain(self.items.iter().map(Particle::sprite))
    }

    /// How many decorations are in flight.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.items.len()
    }

    /// A number between `low` and `high`: the petals' randomness is purely aesthetic, separate from the
    /// game's.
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
    use crate::motion::tests::{at, close};

    fn burst(cell: Cell) -> Particles {
        let mut particles = Particles::default();
        particles.burst(cell, 2.5, 3.5);
        particles
    }

    #[test]
    fn a_blossom_bursts_into_a_sparkle_and_petals_of_its_colour() {
        let particles = burst(Cell::Blossom(Variety::Third));
        let sprites: Vec<_> = particles.sprites(0.0, 0.0).collect();
        assert_eq!(sprites.len(), 1 + usize::from(PETALS_PER_CELL));
        assert_eq!(sprites[0].image, Image::Sparkle);
        assert!(close(sprites[0].x, 2.5) && close(sprites[0].y, 3.5));
        for petal in &sprites[1..] {
            assert!(matches!(petal.image, Image::Petal(shape, Tint::Blossom(Variety::Third)) if shape < 3));
            assert!((petal.x - 2.5).abs() <= 0.3 && (petal.y - 3.5).abs() <= 0.3);
            assert!((0.35..=0.55).contains(&petal.scale_x) && close(petal.scale_y, petal.scale_x));
            assert!(close(petal.opacity, 1.0));
        }
    }

    #[test]
    fn frost_bursts_into_white_petals_and_empty_cells_into_nothing() {
        assert!(
            burst(Cell::Frost)
                .sprites(0.0, 0.0)
                .skip(1)
                .all(|petal| matches!(petal.image, Image::Petal(_, Tint::Frost)))
        );
        assert_eq!(burst(Cell::Empty).len(), 0);
    }

    #[test]
    fn petals_drift_with_the_wind_and_fade_away() {
        let mut particles = burst(Cell::Blossom(Variety::First));
        let start: Vec<_> = particles.sprites(0.0, 0.0).collect();
        particles.tick();
        let after: Vec<_> = particles.sprites(0.0, 0.0).collect();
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
        assert!(particles.sprites(0.0, 0.0).all(|petal| petal.opacity < 0.05));
        particles.tick();
        assert_eq!(particles.len(), 0);
    }

    #[test]
    fn sparkles_fade_in_their_last_third() {
        let mut particles = burst(Cell::Frost);
        let sparkle = |particles: &Particles| particles.sprites(0.0, 0.0).next().unwrap().opacity;
        for _ in 0..SPARKLE_LIFE / 3 * 2 {
            particles.tick();
        }
        assert!(close(sparkle(&particles), 1.0));
        particles.tick();
        assert!(sparkle(&particles) < 1.0);
        assert!(close(particles.items[0].speed_y, 0.0));
    }

    #[test]
    fn a_blown_blossom_keeps_flying_from_where_the_gust_left_it_until_it_is_gone() {
        let mut particles = Particles::default();
        particles.blow(Image::Blossom(Variety::Second), at(2, 3), (2.5, 3.5), (1.12, Bloom::DETACHED), 4.0);
        let start = particles.sprites(1.0, 0.0).next().unwrap();
        assert_eq!(start.image, Image::Blossom(Variety::Second));
        assert!(close(start.x, 2.5) && close(start.y, 3.5));
        assert!(close(start.bloom.peel, Bloom::DETACHED), "it resumes from where the gust left it");
        assert!(close(start.scale_x, 1.12 * breath(1.0, at(2, 3))) && close(start.scale_y, start.scale_x));
        assert!(close(start.rotation, sway(1.0, at(2, 3))));
        assert_eq!(start.bloom.flutter, Some(flutter(1.0, at(2, 3))));
        assert!(close(start.light, 0.0) && close(start.bloom.open, 1.0));

        let halfway = particles.sprites(1.0, 0.5).next().unwrap();
        assert!(close(halfway.bloom.peel, Bloom::DETACHED + (1.0 - Bloom::DETACHED) * 0.5 / 4.0));
        for _ in 0..3 {
            particles.tick();
        }
        let last = particles.sprites(1.0, 1.0).next().unwrap();
        assert!(close(last.bloom.peel, 1.0), "on the last tick all the petals have flown away");
        particles.tick();
        assert_eq!(particles.sprites(1.0, 0.0).count(), 0);
    }

    #[test]
    fn blown_frost_keeps_still_while_its_scales_fly_away() {
        let mut particles = Particles::default();
        particles.blow(Image::Frost, at(2, 3), (2.5, 3.5), (1.12, Bloom::DETACHED), 4.0);
        let start = particles.sprites(1.0, 0.0).next().unwrap();
        assert_eq!(start.image, Image::Frost);
        assert!(close(start.scale_x, 1.12) && close(start.scale_y, 1.12) && close(start.rotation, 0.0));
        assert_eq!(start.bloom.flutter, None, "ice does not flutter");
        assert!(close(start.bloom.peel, Bloom::DETACHED));
    }

    #[test]
    fn a_blossom_of_the_old_season_sheds_one_small_slow_petal_of_its_colour() {
        let mut particles = Particles::default();
        particles.shed(Variety::Second, 2.5, 3.5);
        let sprites: Vec<_> = particles.sprites(0.0, 0.0).collect();
        assert_eq!(sprites.len(), 1);
        let petal = sprites[0];
        assert!(matches!(petal.image, Image::Petal(shape, Tint::Blossom(Variety::Second)) if shape < 3));
        assert!(petal.previous, "it is a petal of the ending season");
        assert!((petal.x - 2.5).abs() <= 0.2 && (petal.y - 3.5).abs() <= 0.2);
        assert!((0.3..=0.42).contains(&petal.scale_x));
        assert!((0.015..=0.035).contains(&particles.items[0].speed_x));
    }

    #[test]
    fn what_is_still_flying_when_the_season_changes_stays_of_the_old_season() {
        let mut particles = burst(Cell::Blossom(Variety::First));
        particles.blow(Image::Blossom(Variety::Second), at(2, 3), (2.5, 3.5), (1.12, Bloom::DETACHED), 4.0);
        assert!(particles.sprites(0.0, 0.0).all(|sprite| !sprite.previous));
        particles.retire();
        assert!(particles.sprites(0.0, 0.0).all(|sprite| sprite.previous));
        particles.burst(Cell::Frost, 1.5, 1.5);
        assert_eq!(
            particles.sprites(0.0, 0.0).filter(|sprite| !sprite.previous).count(),
            4,
            "the rest is new"
        );
    }

    #[test]
    fn petals_vary_from_one_another() {
        let particles = burst(Cell::Blossom(Variety::Fifth));
        let petals: Vec<_> = particles.sprites(0.0, 0.0).skip(1).collect();
        assert!(!close(petals[0].x, petals[1].x));
        assert!(!close(petals[1].rotation, petals[2].rotation));
    }
}
