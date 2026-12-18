//! The palette of an image: median cut in Oklab, then a few rounds of k-means.
//!
//! The median cut always splits the colour box with the largest error, along the axis on which
//! the colours vary most, at the middle of the colours: it gives a good and deterministic palette.
//! The k-means refines it, moving each colour to the centroid of the pixels nearest to it.

use super::colour::{Lab, distance, nearest};

/// A median cut box: the colours it contains, their mean and the squared error.
struct Bucket {
    members: Vec<Lab>,
    mean: Lab,
    error: f32,
}

impl Bucket {
    fn new(members: Vec<Lab>) -> Self {
        let mean = mean(&members);
        let error = members.iter().map(|colour| distance(*colour, mean)).sum();
        Self { members, mean, error }
    }

    /// The axis on which the colours vary most.
    fn widest_axis(&self) -> usize {
        let spread = |axis: usize| -> f32 {
            self.members.iter().map(|colour| (colour[axis] - self.mean[axis]).powi(2)).sum()
        };
        let (lightness, a, b) = (spread(0), spread(1), spread(2));
        if lightness >= a && lightness >= b {
            0
        } else if a >= b {
            1
        } else {
            2
        }
    }
}

#[allow(clippy::cast_precision_loss, reason = "far fewer than 2^24 colours")]
fn mean(colours: &[Lab]) -> Lab {
    let mut sum = [0.0_f64; 3];
    for colour in colours {
        for axis in 0..3 {
            sum[axis] += f64::from(colour[axis]);
        }
    }
    let count = colours.len().max(1) as f64;
    #[allow(clippy::cast_possible_truncation, reason = "back to f32")]
    sum.map(|value| (value / count) as f32)
}

/// At most `count` colours that represent `colours`, with the median cut: fewer if there are
/// fewer different colours.
#[must_use]
pub fn median_cut(colours: &[Lab], count: usize) -> Vec<Lab> {
    if colours.is_empty() || count == 0 {
        return Vec::new();
    }
    let mut buckets = vec![Bucket::new(colours.to_vec())];
    while buckets.len() < count {
        let Some((worst, _)) = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.error > 0.0)
            .max_by(|(_, first), (_, second)| first.error.total_cmp(&second.error))
        else {
            break;
        };
        let bucket = buckets.swap_remove(worst);
        let axis = bucket.widest_axis();
        let mut members = bucket.members;
        members.sort_by(|first, second| first[axis].total_cmp(&second[axis]));
        let upper = members.split_off(members.len() / 2);
        buckets.push(Bucket::new(members));
        buckets.push(Bucket::new(upper));
    }
    buckets.iter().map(|bucket| bucket.mean).collect()
}

/// The colours `centres` after `rounds` rounds of k-means on the colours `colours`. A centre left
/// without colours does not move.
#[must_use]
pub fn refine(colours: &[Lab], mut centres: Vec<Lab>, rounds: usize) -> Vec<Lab> {
    for _ in 0..rounds {
        let mut sums = vec![[0.0_f64; 3]; centres.len()];
        let mut counts = vec![0_u32; centres.len()];
        for colour in colours {
            let index = nearest(&centres, *colour);
            for axis in 0..3 {
                sums[index][axis] += f64::from(colour[axis]);
            }
            counts[index] += 1;
        }
        for ((centre, sum), count) in centres.iter_mut().zip(sums).zip(counts) {
            if count > 0 {
                #[allow(clippy::cast_possible_truncation, reason = "back to f32")]
                let moved = sum.map(|value| (value / f64::from(count)) as f32);
                *centre = moved;
            }
        }
    }
    centres
}

/// A group of colours for [`refine_groups`]: the colours, how much each weighs and which centres
/// it can take.
#[derive(Clone, Copy, Debug)]
pub struct Group<'a> {
    /// The colours.
    pub colours: &'a [Lab],
    /// The weight of each colour.
    pub weight: f32,
    /// True for the centres the colours of the group can take.
    pub allowed: &'a [bool],
}

/// The index of the centre nearest to `colour` among those `allowed`; the first, on a tie. Zero
/// if none is allowed.
#[must_use]
pub fn nearest_allowed(centres: &[Lab], allowed: &[bool], colour: Lab) -> usize {
    let (mut best, mut closest) = (0, f32::INFINITY);
    for index in 0..centres.len().min(allowed.len()) {
        let gap = distance(centres[index], colour);
        if allowed[index] && gap < closest {
            (best, closest) = (index, gap);
        }
    }
    best
}

/// The centres `centres` after `rounds` rounds of grouped k-means: each colour goes to the nearest
/// centre among those its group can take, with the group's weight; only the `free` centres that
/// received some colour move.
#[must_use]
pub fn refine_groups(groups: &[Group<'_>], mut centres: Vec<Lab>, free: &[bool], rounds: usize) -> Vec<Lab> {
    for _ in 0..rounds {
        let mut sums = vec![[0.0_f64; 3]; centres.len()];
        let mut weights = vec![0.0_f64; centres.len()];
        for group in groups {
            let weight = f64::from(group.weight);
            for colour in group.colours {
                let index = nearest_allowed(&centres, group.allowed, *colour);
                for axis in 0..3 {
                    sums[index][axis] += f64::from(colour[axis]) * weight;
                }
                weights[index] += weight;
            }
        }
        for (((centre, sum), weight), free) in centres.iter_mut().zip(sums).zip(weights).zip(free) {
            if *free && weight > 0.0 {
                #[allow(clippy::cast_possible_truncation, reason = "back to f32")]
                let moved = sum.map(|value| (value / weight) as f32);
                *centre = moved;
            }
        }
    }
    centres
}

/// The palette of at most `count` colours for `colours`: median cut and `rounds` rounds of
/// k-means, in order of lightness, from the darkest.
#[must_use]
pub fn palette(colours: &[Lab], count: usize, rounds: usize) -> Vec<Lab> {
    let mut palette = refine(colours, median_cut(colours, count), rounds);
    by_lightness(&mut palette);
    palette
}

/// Puts the colours in order of lightness, from the darkest; on a tie, by hue.
pub fn by_lightness(palette: &mut [Lab]) {
    palette.sort_by(|first, second| {
        first[0]
            .total_cmp(&second[0])
            .then(first[1].total_cmp(&second[1]))
            .then(first[2].total_cmp(&second[2]))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amiga::colour::lab;

    #[test]
    fn two_groups_of_colours_give_their_two_centres() {
        let (red, blue) = (lab([200, 30, 30]), lab([30, 30, 200]));
        let colours = [red, red, red, blue, blue];
        let palette = palette(&colours, 2, 3);
        assert_eq!(palette.len(), 2);
        assert!(palette.contains(&red) && palette.contains(&blue));
        assert!(palette[0][0] <= palette[1][0], "from the darkest");
    }

    #[test]
    fn fewer_distinct_colours_than_asked_give_a_shorter_palette() {
        let grey = lab([128, 128, 128]);
        assert_eq!(median_cut(&[grey, grey, grey], 8), vec![grey]);
        assert!(median_cut(&[], 8).is_empty());
        assert!(median_cut(&[grey], 0).is_empty());
    }

    #[test]
    fn the_cut_follows_the_axis_where_colours_vary_most() {
        // Lightness, then green-red, then blue-yellow.
        let greys = [lab([0, 0, 0]), lab([255, 255, 255])];
        let reds = [lab([120, 120, 120]), [lab([120, 120, 120])[0], 0.2, 0.0]];
        let blues = [lab([120, 120, 120]), [lab([120, 120, 120])[0], 0.0, 0.2]];
        assert_eq!(Bucket::new(greys.to_vec()).widest_axis(), 0);
        assert_eq!(Bucket::new(reds.to_vec()).widest_axis(), 1);
        assert_eq!(Bucket::new(blues.to_vec()).widest_axis(), 2);
    }

    #[test]
    fn a_centre_left_without_colours_stays_where_it_is() {
        let (black, white, far) = (lab([0, 0, 0]), lab([255, 255, 255]), [5.0, 5.0, 5.0]);
        let centres = refine(&[black, white], vec![black, white, far], 2);
        assert_eq!(centres, vec![black, white, far]);
    }

    #[test]
    fn k_means_moves_a_centre_to_the_middle_of_its_colours() {
        let colours = [[0.2, 0.0, 0.0], [0.4, 0.0, 0.0]];
        let centres = refine(&colours, vec![[0.0, 0.0, 0.0]], 1);
        assert!((centres[0][0] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn grouped_k_means_moves_only_free_centres_and_respects_what_each_group_may_take() {
        let (dark, light) = ([0.2, 0.0, 0.0], [0.8, 0.0, 0.0]);
        let centres = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 0.0, 0.0]];
        let near = [dark, dark];
        let far = [light];
        let groups = [
            Group { colours: &near, weight: 1.0, allowed: &[true, true, false] },
            Group { colours: &far, weight: 0.5, allowed: &[false, false, true] },
        ];
        let moved = refine_groups(&groups, centres, &[false, true, true], 3);
        assert!(distance(moved[0], [0.0, 0.0, 0.0]) < 1e-12, "still");
        assert!(distance(moved[1], [1.0, 0.0, 0.0]) < 1e-12, "free but without colours");
        assert!((moved[2][0] - 0.8).abs() < 1e-6, "the light one can take only the third");
        assert_eq!(nearest_allowed(&[dark, light], &[false, false], dark), 0, "none allowed");
        assert_eq!(nearest_allowed(&[dark, light], &[false, true], dark), 1);
    }

    #[test]
    fn colours_of_equal_lightness_are_ordered_by_hue() {
        let mut palette = [[0.5, 0.1, 0.0], [0.5, 0.0, 0.2], [0.5, 0.0, 0.1], [0.2, 0.3, 0.3]];
        by_lightness(&mut palette);
        assert_eq!(palette, [[0.2, 0.3, 0.3], [0.5, 0.0, 0.1], [0.5, 0.0, 0.2], [0.5, 0.1, 0.0]]);
    }
}
