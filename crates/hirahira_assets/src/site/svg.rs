//! A blossom as SVG, drawn from its rig (ADR 0010) the way the renderer draws the open flower at
//! rest: every element is its shape's Bézier outline, placed by the same pose, and filled with the
//! shader's three-colour gradient (base, body at 45%, tip) under the season's light, with the
//! darker rim on petals and painted parts. The brush texture of the shader is left out.

use std::f64::consts::TAU;
use std::fmt::Write as _;

use hirahira_garden::{Fill, Outline, Palette, Rgb, Rig, Segment, Shape};

use super::decimal;

/// Half the side of the square the flower is drawn in, in flower units: a petal of length 1
/// reaches the edge of the flower, and some parts reach a little further.
pub const REACH: f64 = 1.3;
/// Where the gradient passes from the base colour to the body colour, as in `petal.wgsl`.
const MIDDLE: f64 = 0.45;
/// How dark the rim is, as in `petal.wgsl`: the base colour at this opacity.
const RIM: f64 = 0.65;

/// An affine transformation: `[x, y]` goes to `[a x + c y + e, b x + d y + f]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix(pub [f64; 6]);

impl Matrix {
    /// The pose of an element of the open flower at rest, as `hirahira_render::rig::petals` places
    /// it: scaled to its length and width, moved out by its distance, turned clockwise by its
    /// angle, then moved to the centre of its whorl.
    #[must_use]
    pub fn pose(at: [f32; 2], angle: f64, distance: f32, length: f32, width: f32) -> Self {
        let (sin, cos) = (-angle).sin_cos();
        let (sx, sy) = (f64::from(width) * f64::from(length), f64::from(length));
        let distance = f64::from(distance);
        Self([
            sx * cos,
            sx * sin,
            -sy * sin,
            sy * cos,
            -distance * sin + f64::from(at[0]),
            distance * cos + f64::from(at[1]),
        ])
    }

    /// Where the point goes.
    #[must_use]
    pub fn apply(self, point: [f64; 2]) -> [f64; 2] {
        let [xx, xy, yx, yy, ox, oy] = self.0;
        [xx * point[0] + yx * point[1] + ox, xy * point[0] + yy * point[1] + oy]
    }
}

/// The outline as SVG path data, in the shape's own units.
#[must_use]
pub fn path(outline: &Outline) -> String {
    let point = |[x, y]: [f32; 2]| format!("{} {}", decimal(f64::from(x)), decimal(f64::from(y)));
    let mut data = format!("M{}", point(outline.start));
    for segment in outline.segments {
        match *segment {
            Segment::Line(end) => {
                let _ = write!(data, "L{}", point(end));
            }
            Segment::Cubic(first, second, end) => {
                let _ = write!(data, "C{} {} {}", point(first), point(second), point(end));
            }
        }
    }
    data.push('Z');
    data
}

/// Every element of the rig: its shape, its pose and how it is coloured, in drawing order.
pub fn elements(rig: &Rig) -> impl Iterator<Item = (Shape, Matrix, Fill)> + '_ {
    rig.whorls.iter().flat_map(|whorl| {
        (0..whorl.count).map(move |index| {
            let angle = (f64::from(index) + f64::from(whorl.offset)) / f64::from(whorl.count) * TAU;
            let pose = Matrix::pose(whorl.at, angle, whorl.distance, whorl.length, whorl.width);
            (whorl.shape, pose, whorl.fill)
        })
    })
}

/// The colour under the season's light, as `#rrggbb`.
#[must_use]
pub fn lit(colour: Rgb, light: [f32; 3]) -> String {
    let channel = |index: usize| {
        let value = (f64::from(colour[index]) * f64::from(light[index])).round().clamp(0.0, 255.0);
        // The value is rounded and clamped to 0..=255.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let value = value as u8;
        value
    };
    format!("#{:02x}{:02x}{:02x}", channel(0), channel(1), channel(2))
}

/// The blossom drawn from its rig, under the season's light, `size` pixels wide by default.
#[must_use]
pub fn blossom(rig: &Rig, light: [f32; 3], size: u16) -> String {
    let mut shapes: Vec<Shape> = Vec::new();
    let mut gradients: Vec<(Palette, (f32, f32))> = Vec::new();
    let mut body = String::new();
    for (shape, pose, fill) in elements(rig) {
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
        let palette = match fill {
            Fill::Petal => rig.palette,
            Fill::Painted(palette) | Fill::Plain(palette) => palette,
        };
        let key = (palette, shape.outline().gradient);
        let gradient = gradients.iter().position(|known| *known == key).unwrap_or_else(|| {
            gradients.push(key);
            gradients.len() - 1
        });
        let rim = if fill.is_petal() {
            format!(r#" stroke="{}" stroke-opacity="{RIM}""#, lit(palette.base, light))
        } else {
            String::new()
        };
        let matrix = pose.0.map(decimal).join(" ");
        let _ = write!(
            body,
            r##"<use href="#{}" transform="matrix({matrix})" fill="url(#g{gradient})"{rim}/>"##,
            id(shape)
        );
    }
    let mut defs = String::new();
    for shape in shapes {
        let _ = write!(
            defs,
            r#"<path id="{}" d="{}" stroke-width="0.8" vector-effect="non-scaling-stroke"/>"#,
            id(shape),
            path(shape.outline())
        );
    }
    for (index, (palette, (base, tip))) in gradients.iter().enumerate() {
        let _ = write!(
            defs,
            r#"<linearGradient id="g{index}" gradientUnits="userSpaceOnUse" x1="0" y1="{}" x2="0" y2="{}"><stop offset="0" stop-color="{}"/><stop offset="{MIDDLE}" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
            decimal(f64::from(*base)),
            decimal(f64::from(*tip)),
            lit(palette.base, light),
            lit(palette.middle, light),
            lit(palette.tip, light)
        );
    }
    let width = decimal(2.0 * REACH);
    let corner = decimal(-REACH);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{corner} {corner} {width} {width}\" width=\"{size}\" height=\"{size}\"><defs>{defs}</defs><g transform=\"scale(1 -1)\">{body}</g></svg>\n"
    )
}

/// The identifier of the shape inside an SVG: its name in lower case.
fn id(shape: Shape) -> String {
    format!("{shape:?}").to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use hirahira_garden::{Season, Whorl};

    use super::*;

    #[test]
    fn the_pose_scales_moves_out_turns_clockwise_and_moves_to_the_whorl() {
        // A petal 0.5 long and as wide as long, 0.1 from the centre, turned a quarter clockwise,
        // on a whorl centred at (0.2, 0): its tip, (0, 1) in its own units, points to three o'clock.
        let pose = Matrix::pose([0.2, 0.0], TAU / 4.0, 0.1, 0.5, 1.0);
        let [x, y] = pose.apply([0.0, 1.0]);
        assert!((x - 0.8).abs() < 1e-6 && y.abs() < 1e-6, "{x} {y}");
        let [x, y] = pose.apply([1.0, 0.0]);
        assert!((x - 0.3).abs() < 1e-6 && (y + 0.5).abs() < 1e-6, "{x} {y}");
    }

    #[test]
    fn outlines_become_closed_paths_of_lines_and_curves() {
        assert_eq!(path(Shape::Filament.outline()), "M-0.5 0L0.5 0L0.5 1L-0.5 1L-0.5 0Z");
        assert!(path(Shape::Round.outline()).starts_with("M0 0C-0.72 0.2 -0.64 1.05 0 1C"));
    }

    #[test]
    fn whorls_spread_their_petals_round_the_circle() {
        const WHORLS: [Whorl; 1] = [Whorl::petals(Shape::Round, 4, 0.0, 1.0, 1.0)];
        let rig = Rig { palette: Palette::plain([0, 0, 0], [0, 0, 0]), whorls: &WHORLS };
        let tips: Vec<[f64; 2]> = elements(&rig).map(|(_, pose, _)| pose.apply([0.0, 1.0])).collect();
        let expected = [[0.0, 1.0], [1.0, 0.0], [0.0, -1.0], [-1.0, 0.0]];
        for (tip, expected) in tips.iter().zip(expected) {
            assert!((tip[0] - expected[0]).abs() < 1e-9 && (tip[1] - expected[1]).abs() < 1e-9, "{tip:?}");
        }
    }

    #[test]
    fn colours_take_the_season_light() {
        assert_eq!(lit([255, 100, 0], [1.0, 0.5, 1.0]), "#ff3200");
        assert_eq!(lit([255, 255, 255], [2.0, 1.0, 1.0]), "#ffffff");
    }

    #[test]
    fn each_shape_and_gradient_is_defined_once_and_petals_have_a_rim() {
        let spring = Season::new(0, 0).unwrap().set();
        let sakura = spring.flowers[4].rig;
        let svg = blossom(&sakura, spring.light, 120);
        assert!(svg.starts_with(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-1.3 -1.3 2.6 2.6\" width=\"120\""
        ));
        assert_eq!(svg.matches("<path id=\"notched\"").count(), 1);
        assert_eq!(svg.matches("href=\"#notched\"").count(), 5, "five petals");
        assert_eq!(svg.matches("<use").count(), sakura.elements());
        assert!(svg.contains("stroke-opacity"), "petals have a rim");
        let gradients = svg.matches("<linearGradient").count();
        assert!((2..sakura.elements()).contains(&gradients), "shared gradients: {gradients}");
    }

    #[test]
    fn every_blossom_fits_its_square() {
        for season in Season::all() {
            for flower in season.set().flowers {
                for (shape, pose, _) in elements(&flower.rig) {
                    let outline = shape.outline();
                    let ends = outline.segments.iter().map(|segment| segment.end()).chain([outline.start]);
                    for point in ends {
                        let [x, y] = pose.apply([f64::from(point[0]), f64::from(point[1])]);
                        assert!(
                            x.abs() <= REACH && y.abs() <= REACH,
                            "{}: {shape:?} at {x} {y}",
                            flower.name
                        );
                    }
                }
            }
        }
    }
}
