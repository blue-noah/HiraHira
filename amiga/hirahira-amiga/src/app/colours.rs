//! All the screen's colours, on their way to the copper lists and the system palette, and the fades
//! of the season change.

use hirahira_garden::Rgb;

use crate::copper::{self, Group, Program, Words};
use crate::display::{Display, Palette, Recolour};
use crate::formats::Painting;
use crate::fubuki::{self, Fubuki, Veil};
use crate::paula;
use crate::sys::debug;
use crate::trace;

use super::World;
use super::measures::memory_report;
use super::season::{CHANGE_FIELDS, LOADER_FIELDS, paint_fields};

/// The frames of the season change: the painting fades out, changes, fades back in.
const FADE_FRAMES: u32 = 8;

/// The season change in progress: the painting fades out, changes, fades back in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fade {
    /// Nothing to do.
    Still,
    /// Fading out: the frames passed.
    Out(u32),
    /// Dark and changed: the buffers to redraw in full before fading back in.
    Dark(u32),
    /// Fading back in.
    In(u32),
}

/// All the screen's colours, as the game wants them, before the fade.
pub(super) struct Colours {
    /// The 24 fixed ones, and the bloom.
    pub(super) screen: [Rgb; 32],
    /// The sprite banks, 224–255.
    pub(super) sprites: [Rgb; copper::SPRITE_COUNT],
    /// The flower banks, 64–175, one per flower of the season.
    pub(super) flowers: [Rgb; copper::FLOWER_COUNT],
    /// How bright everything is, in sixteenths: the rest of the way the colours are the washi of
    /// `veil`, which the game fades out to and in from ([`fubuki::toward`]).
    pub(super) level: u32,
    pub(super) veil: Rgb,
    /// The copper program, with the colour values.
    pub(super) program: Program,
    pub(super) palette: Palette,
    /// To be rewritten in the `UCopList` and in the palette before the next buffer swap.
    pub(super) dirty: bool,
    /// Only the colours the copper loads, the bloom and the sprites, changed: rewriting those in
    /// the program and the list is enough, without recomputing the rest or reloading the palette.
    pub(super) copper: bool,
    /// How many more times to load the system palette: two, because with the AROS ROM
    /// `LoadRGB32` changes only the copper list of the buffer on screen.
    loads: u8,
}

impl Colours {
    /// All black, at full light, to be loaded, written into `colours`, which is cleared: the
    /// colours, the program ([`Program::EMPTY`] is all zeros) and the palette stay at zero, and
    /// only the rest is written. A constant of 10 KB in the executable before.
    ///
    /// # Safety
    ///
    /// `colours` is valid for writing and cleared.
    pub(super) unsafe fn place(colours: *mut Self) {
        use core::ptr::addr_of_mut;
        // SAFETY: as the caller guarantees; zero is a valid value of every field not written.
        unsafe {
            addr_of_mut!((*colours).level).write(16);
            addr_of_mut!((*colours).veil).write(fubuki::WASHI[0]);
            addr_of_mut!((*colours).dirty).write(true);
            addr_of_mut!((*colours).copper).write(false);
            addr_of_mut!((*colours).loads).write(2);
        }
    }

    /// In the program, the colours that only the copper loads: the bloom, the sprite banks and, if
    /// `flowers`, those of the flowers; with `words`, in that list too.
    fn copper_colours(&mut self, flowers: bool, words: Option<Words>) {
        let light = Veil::new(self.veil, self.level);
        // The flower banks change only with the painting and the light, which rewrite all the colours.
        self.program.light_screen(
            &self.screen,
            &self.sprites,
            flowers.then_some(&self.flowers),
            light,
            words,
        );
    }
}

impl World {
    /// Puts the colours, at the fade's light, into the copper program and into the palette; with
    /// `list`, into that list too.
    #[optimize(size)]
    pub(super) fn load_colours(&mut self, list: Option<Words>) {
        let Some(painting) = Painting::parse(self.loader.head()) else {
            return;
        };
        let colours = &mut self.colours;
        let level = colours.level;
        // The fixed colours, the bloom and the two groups of the painting: the rest is black.
        let mut all = [[0_u8; 3]; copper::PAINTING_FIRST + 2 * copper::GROUP];
        for (slot, rgb) in all.iter_mut().zip(&colours.screen) {
            *slot = *rgb;
        }
        // The painting's colours as the living colours show them, at the levels they have now,
        // so that the fade multiplies the animated value (ADR 0037); without them as painted.
        let painted =
            |set| -> [Rgb; copper::GROUP] { core::array::from_fn(|index| painting.colour(set, index)) };
        // The first band, in the system palette: the copper reloads it the same at the top.
        for (slot, set) in copper::sets_in_band(0).into_iter().enumerate() {
            let rgbs = crate::living::words(set)
                .map_or_else(|| painted(set), |words| words.map(crate::living::unpack));
            for (index, rgb) in rgbs.into_iter().enumerate() {
                all[copper::colour_of(slot, index)] = rgb;
            }
        }
        colours.palette.fill(&all, level, colours.veil);
        let light = Veil::new(colours.veil, level);
        for set in 0..copper::SETS {
            match crate::living::words(set) {
                Some(words) => colours.program.light_set(set, Group::Packed(&words), light, list),
                None => colours.program.light_set(set, Group::Rgb(&painted(set)), light, list),
            }
        }
        colours.copper_colours(true, list);
    }

    /// Shows the back buffer; the living colours run again, or go on running, if the list it brings
    /// is at full light.
    pub(super) fn swap(&self, display: &mut Display) {
        display.swap();
        crate::living::run(self.colours.level == 16);
    }

    /// If the colours changed, brings them into the `UCopList` and into the system palette: they
    /// reach the screen with the next buffer swap.
    pub(super) fn flush_colours(&mut self, display: &mut Display) {
        if self.colours.dirty {
            // In a fade the living colours stand still, before its first list is written; they
            // start again once the list at full light is on screen, after the swap.
            if self.colours.level != 16 {
                crate::living::run(false);
            }
            // In a list with the program's instructions the colours go straight into their words:
            // on the stock A1200 writing the whole list cost half a field in each step of a fade.
            let words = display.colour_words(&self.colours.program);
            self.load_colours(words);
            let change = if words.is_some() { Recolour::Written } else { Recolour::All };
            display.recolour(&self.colours.program, change);
            self.colours.dirty = false;
            self.colours.copper = false;
            self.colours.loads = 2;
        } else if self.colours.copper {
            self.colours.copper_colours(false, None);
            display.recolour(&self.colours.program, Recolour::Copper);
            self.colours.copper = false;
        }
        // Where `LoadRGB32` remakes the system lists, as with AROS, for a field the screen shows
        // one colour alone, grey in a fade to the washi: in a fade only the copper changes
        // the colours, and the system palette follows at its ends.
        let fading = display.remakes() && !matches!(self.colours.level, 0 | 16);
        if self.colours.loads > 0 && !fading {
            display.load(&self.colours.palette);
            self.colours.loads -= 1;
        }
    }

    /// A step of the season change: all the colours fade out, the painting is changed with the
    /// screen black, and they fade back in.
    pub(super) fn fade_step(&mut self, display: &mut Display) {
        self.fade = match self.fade {
            Fade::Still => Fade::Still,
            Fade::Out(frame) if frame < FADE_FRAMES => {
                self.colours.level = 16 - ((frame + 1) * 16 / FADE_FRAMES).min(16);
                self.colours.dirty = true;
                Fade::Out(frame + 1)
            }
            Fade::Out(_) => {
                self.shown = self.target;
                self.stamp(b"change: faded out at %ld ms\n\0");
                // The system palette all washi, before a screen opens over it.
                self.colours.level = 0;
                self.load_colours(None);
                display.load(&self.colours.palette);
                // The season is read and painted with the system; the table of the breathing light
                // gives its memory to the loader.
                crate::living::release();
                self.release_bare(display);
                // The loader of the new season, in front while it is read and painted, if the game
                // has to wait for the disk, or if the whole change takes more than 3 s: always on the
                // stock A1200, not on the 68030 (ADR 0036). Without it, or without Chip RAM for it,
                // the washi alone.
                let (rows, after) = paint_fields();
                let long = !matches!(self.loader.arrived(self.shown), Ok(true))
                    || rows + after + CHANGE_FIELDS > LOADER_FIELDS;
                let mut fubuki = (!self.plain && long)
                    .then(|| {
                        Fubuki::open(
                            self.gfx,
                            display.intuition(),
                            self.timer,
                            self.shown,
                            1 + self.shown % 4,
                            &mut |pieces: &mut [(u32, &mut [u8])]| self.loader.read_pictures(pieces),
                        )
                    })
                    .flatten();
                if let Some(fubuki) = &mut fubuki {
                    (fubuki.estimate.paint_fields, fubuki.estimate.after_rows) = (rows, after);
                }
                self.stamp(b"change: loader open at %ld ms\n\0");
                memory_report(b"chip free at the change %ld, largest %ld\n\0");
                if !self.bring_season(fubuki.as_mut()) {
                    self.unreadable = true;
                    return;
                }
                self.paint(display, fubuki.as_mut());
                self.stamp(b"change: work done at %ld ms\n\0");
                if let Some(mut fubuki) = fubuki {
                    fubuki.finish();
                    // Closed before the screen comes back to the front: closing it remakes the
                    // system's lists, and the places for the buffers with them.
                    drop(fubuki);
                    if display.show().is_err() {
                        debug::print(b"change: the screen came back without its copper\n\0", &[]);
                    }
                }
                self.breathe();
                // The petals of the season before end here, with the screen dark, and with them the
                // colours of their kind.
                self.petals.clear();
                // The rare blossom takes the gold of the new season before the fade in.
                self.rare_light = u8::MAX;
                self.stamp(b"change: painted at %ld ms\n\0");
                memory_report(b"chip free in play %ld, largest %ld\n\0");
                // The new painting is in both buffers, with nothing on top.
                let canvas = &mut *self.canvas;
                canvas.drawn.repaint();
                canvas.synced = [false; 2];
                canvas.ema.repaint();
                canvas.ema_synced = [false; 2];
                self.redraw = [true; 2];
                Fade::Dark(0)
            }
            Fade::Dark(frame) if frame < 2 => Fade::Dark(frame + 1),
            Fade::Dark(_) => {
                self.stamp(b"change: fade in from %ld ms\n\0");
                Fade::In(0)
            }
            Fade::In(frame) if frame < FADE_FRAMES => {
                self.colours.level = ((frame + 1) * 16 / FADE_FRAMES).min(16);
                self.colours.dirty = true;
                Fade::In(frame + 1)
            }
            Fade::In(_) => {
                self.stamp(b"change: faded in at %ld ms\n\0");
                trace::mark(b"season-shown", None);
                if self.target == self.shown {
                    paula::calm(true);
                    Fade::Still
                } else {
                    Fade::Out(0)
                }
            }
        };
    }
}
