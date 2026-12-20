//! The "hand-drawn" transform.
//!
//! Everything we draw ends up as a polyline. Before it goes into the SVG,
//! [`Sketch::apply`] makes it look drawn by hand:
//!
//! * the line is resampled densely, then each sample is pushed sideways
//!   (along the local normal) by smooth multi-octave noise, which gives
//!   the slow wobble of a pen moved freehand;
//! * long straight segments also get a gentle random *bow*, which is
//!   what makes xkcd axes look ruled without a ruler;
//! * closed shapes have their noise blended so the end meets the start.
//!
//! chart.xkcd gets a similar effect with an SVG `feTurbulence` +
//! `feDisplacementMap` filter. Bending the geometry ourselves makes the
//! result deterministic (seeded), keeps edges crisp, and renders the same
//! in every SVG viewer and rasterizer.

use crate::geom::{Point, polyline_len, pt};
use crate::rng::{Noise1D, Rng};

/// How strongly lines are wobbled. All lengths are in output pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sketch {
    /// Peak sideways displacement of the slow wobble.
    pub amplitude: f64,
    /// Typical distance between wobble crests.
    pub wavelength: f64,
    /// Maximum bow of a straight segment, as a fraction of its length.
    pub bow: f64,
    /// Distance between resampled points. Smaller = smoother, bigger files.
    pub resolution: f64,
}

impl Default for Sketch {
    fn default() -> Self {
        Sketch {
            amplitude: 1.4,
            wavelength: 60.0,
            bow: 0.01,
            resolution: 3.0,
        }
    }
}

impl Sketch {
    /// No wobble at all: crisp, ruler-straight lines.
    pub fn none() -> Self {
        Sketch {
            amplitude: 0.0,
            wavelength: 55.0,
            bow: 0.0,
            resolution: 3.0,
        }
    }

    /// Scale how "hand-drawn" the result looks (1.0 = default).
    pub fn scaled(self, k: f64) -> Self {
        Sketch {
            amplitude: self.amplitude * k,
            bow: self.bow * k,
            ..self
        }
    }

    pub fn is_none(&self) -> bool {
        self.amplitude <= 0.0 && self.bow <= 0.0
    }

    /// Wobble a polyline. `closed` treats the last point as connected to
    /// the first, and the result is closed as well (first == last).
    pub fn apply(&self, input: &[Point], closed: bool, rng: &mut Rng) -> Vec<Point> {
        let mut pts: Vec<Point> = input.to_vec();
        pts.dedup_by(|a, b| a.dist(*b) < 1e-9);
        if closed && pts.len() > 2 && pts[0].dist(*pts.last().unwrap()) > 1e-9 {
            pts.push(pts[0]);
        }
        if pts.len() < 2 || self.is_none() {
            return pts;
        }

        let total = polyline_len(&pts);
        let wl = self.wavelength.max(1.0);
        let n1 = Noise1D::new(rng, total / wl + 1.0);
        let n2 = Noise1D::new(rng, total / (wl / 3.0) + 1.0);
        let phase1 = rng.range(0.0, 0.99);
        let phase2 = rng.range(0.0, 0.99);
        let noise = |s: f64| {
            self.amplitude * (n1.sample(s / wl + phase1) + 0.3 * n2.sample(s * 3.0 / wl + phase2))
        };

        // Resample, remembering arc length, the bow contribution and the
        // segment direction for each sample.
        struct Sample {
            p: Point,
            s: f64,
            bow: f64,
            dir: Point,
        }
        let mut samples: Vec<Sample> = Vec::new();
        let mut s_acc = 0.0;
        let nseg = pts.len() - 1;
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let len = a.dist(b);
            let dir = (b - a).normalized();
            // Short segments (pieces of curves) get no bow of their own.
            let bow_amt = if len > 25.0 {
                rng.signed() * self.bow * len
            } else {
                0.0
            };
            let steps = (len / self.resolution.max(0.5)).ceil().max(1.0) as usize;
            let last = i == nseg - 1;
            let upto = if last { steps } else { steps - 1 };
            for k in 0..=upto {
                let t = k as f64 / steps as f64;
                samples.push(Sample {
                    p: a.lerp(b, t),
                    s: s_acc + len * t,
                    bow: bow_amt * (std::f64::consts::PI * t).sin(),
                    dir,
                });
            }
            s_acc += len;
        }

        // Normals: average neighbouring directions so corners stay joined.
        let m = samples.len();
        let mut out = Vec::with_capacity(m);
        let close_blend = (total * 0.2).min(60.0);
        let start_disp = noise(0.0);
        for i in 0..m {
            let prev = if i > 0 {
                samples[i - 1].dir
            } else {
                samples[i].dir
            };
            let dir = (prev + samples[i].dir).normalized();
            let dir = if dir.len() < 0.5 { samples[i].dir } else { dir };
            let normal = dir.perp();
            let mut d = noise(samples[i].s);
            if closed && close_blend > 0.0 {
                let remaining = total - samples[i].s;
                if remaining < close_blend {
                    let t = 1.0 - remaining / close_blend;
                    let t = t * t * (3.0 - 2.0 * t);
                    d = d * (1.0 - t) + start_disp * t;
                }
            }
            out.push(samples[i].p + normal * (d + samples[i].bow));
        }
        if closed {
            let first = out[0];
            *out.last_mut().unwrap() = first;
        }
        out
    }
}

/// One pen stroke of a hatch fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HatchStroke {
    pub a: Point,
    pub b: Point,
    /// Relative pen pressure (multiplies the stroke width), around 1.0.
    pub weight: f64,
}

/// Clip a set of roughly parallel hatch lines against a polygon.
///
/// Returns pen strokes covering the polygon interior about `spacing` px
/// apart, at `angle` radians (0 = horizontal).
///
/// `jitter` controls how hand-made the shading looks: 0 gives perfectly
/// even, parallel lines; 1 is the default comic look, where each stroke gets
/// its own spacing, a slight tilt, ragged ends, varying pressure, and long
/// strokes are sometimes drawn in two goes.
pub fn hatch_segments(
    poly: &[Point],
    angle: f64,
    spacing: f64,
    jitter: f64,
    rng: &mut Rng,
) -> Vec<HatchStroke> {
    if poly.len() < 3 || spacing <= 0.0 {
        return Vec::new();
    }
    let j = jitter.clamp(0.0, 2.0);
    let c = pt(0.0, 0.0);
    // Rotate polygon so hatch lines become (roughly) horizontal.
    let rp: Vec<Point> = poly.iter().map(|p| p.rotate_around(c, -angle)).collect();
    let (min_x, max_x, min_y, max_y) = rp.iter().fold(
        (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
        |(x0, x1, y0, y1), p| (x0.min(p.x), x1.max(p.x), y0.min(p.y), y1.max(p.y)),
    );
    let mid_x = (min_x + max_x) / 2.0;
    // Tilted lines can reach a little past the vertical extent at the sides.
    let reach = (max_x - min_x) / 2.0 * (0.035 * j).tan();
    let offset = rng.range(0.2, 0.8) * spacing;
    let mut out = Vec::new();
    let mut y = ((min_y - reach) / spacing).floor() * spacing + offset;
    // Spacing drifts slowly (a hand settles into a rhythm, then loses it)
    // rather than being white noise, which just looks like a bad printer.
    let mut drift = 0.0;
    while y < max_y + reach {
        let tilt = j * rng.range(-0.035, 0.035);
        let pivot = pt(mid_x, y);
        let n = rp.len();
        let mut xs = Vec::new();
        // Work in the frame of this one line: rotate by its tilt, clip at y.
        let lp: Vec<Point> = if tilt == 0.0 {
            rp.clone()
        } else {
            rp.iter().map(|p| p.rotate_around(pivot, -tilt)).collect()
        };
        for i in 0..n {
            let (a, b) = (lp[i], lp[(i + 1) % n]);
            if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                let t = (y - a.y) / (b.y - a.y);
                xs.push(a.x + (b.x - a.x) * t);
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let back = |x: f64| pt(x, y).rotate_around(pivot, tilt).rotate_around(c, angle);
        for pair in xs.as_chunks::<2>().0 {
            let (x0, x1) = (pair[0], pair[1]);
            let len = x1 - x0;
            if len < 1.5 {
                continue;
            }
            // Hand-hatching rarely meets the outline exactly: it stops short by
            // a varying amount. (The outline wobbles on its own, so even a
            // stroke that reaches it looks like it touches or just crosses.)
            let end = |rng: &mut Rng| {
                let base = (len * 0.04).min(2.0);
                0.6 + base * rng.f64() + j * rng.range(-0.5, (len * 0.08).min(3.0)).max(0.0)
            };
            let s0 = x0 + end(rng);
            let s1 = x1 - end(rng);
            if s1 - s0 < 1.0 {
                continue;
            }
            let weight = 1.0 + j * rng.range(-0.25, 0.25);
            // Long strokes are sometimes done in two goes, leaving a gap.
            if s1 - s0 > 45.0 && rng.f64() < 0.3 * j {
                let cut = s0 + (s1 - s0) * rng.range(0.3, 0.7);
                let gap = rng.range(1.5, 4.0);
                out.push(HatchStroke {
                    a: back(s0),
                    b: back(cut - gap / 2.0),
                    weight,
                });
                let w2 = 1.0 + j * rng.range(-0.25, 0.25);
                out.push(HatchStroke {
                    a: back(cut + gap / 2.0),
                    b: back(s1),
                    weight: w2,
                });
            } else {
                out.push(HatchStroke {
                    a: back(s0),
                    b: back(s1),
                    weight,
                });
            }
        }
        drift = (drift * 0.6 + j * rng.range(-0.22, 0.22)).clamp(-0.35, 0.35);
        y += spacing * (1.0 + drift + j * rng.range(-0.12, 0.12));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_is_identity() {
        let mut r = Rng::new(1);
        let p = vec![pt(0.0, 0.0), pt(100.0, 0.0)];
        assert_eq!(Sketch::none().apply(&p, false, &mut r), p);
    }

    #[test]
    fn wobble_is_bounded() {
        let mut r = Rng::new(3);
        let sk = Sketch::default();
        let p = vec![pt(0.0, 0.0), pt(500.0, 0.0)];
        let out = sk.apply(&p, false, &mut r);
        assert!(out.len() > 100);
        let max_dev = sk.amplitude * 1.3 + sk.bow * 500.0 + 1e-9;
        for q in &out {
            assert!(q.y.abs() <= max_dev, "{} > {}", q.y, max_dev);
        }
    }

    #[test]
    fn closed_shape_closes() {
        let mut r = Rng::new(5);
        let p = vec![
            pt(0.0, 0.0),
            pt(100.0, 0.0),
            pt(100.0, 100.0),
            pt(0.0, 100.0),
        ];
        let out = Sketch::default().apply(&p, true, &mut r);
        assert_eq!(out[0], *out.last().unwrap());
    }

    #[test]
    fn hatch_square() {
        let mut r = Rng::new(9);
        let p = vec![
            pt(0.0, 0.0),
            pt(100.0, 0.0),
            pt(100.0, 100.0),
            pt(0.0, 100.0),
        ];
        let segs = hatch_segments(&p, 0.0, 10.0, 0.0, &mut r);
        assert_eq!(segs.len(), 10);
        assert!(segs.iter().all(|s| s.weight == 1.0 && s.a.y == s.b.y));
    }

    #[test]
    fn jittered_hatch_stays_inside() {
        let p = vec![pt(0.0, 0.0), pt(40.0, 0.0), pt(40.0, 300.0), pt(0.0, 300.0)];
        for seed in 0..20 {
            let mut r = Rng::new(seed);
            let segs = hatch_segments(&p, (-45f64).to_radians(), 6.0, 1.0, &mut r);
            assert!(segs.len() > 40, "seed {seed}: only {} strokes", segs.len());
            for s in &segs {
                for q in [s.a, s.b] {
                    assert!(
                        (-0.01..=40.01).contains(&q.x) && (-0.01..=300.01).contains(&q.y),
                        "seed {seed}: {q:?} outside"
                    );
                }
            }
        }
    }
}
