//! Basic 2-D geometry helpers.

use std::ops::{Add, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub const fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

impl Point {
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn dist(self, o: Point) -> f64 {
        (self - o).len()
    }

    pub fn normalized(self) -> Point {
        let l = self.len();
        if l < 1e-12 {
            pt(0.0, 0.0)
        } else {
            pt(self.x / l, self.y / l)
        }
    }

    /// Rotate 90° counter-clockwise (in a y-down coordinate system this
    /// points to the "left" of the direction of travel).
    pub fn perp(self) -> Point {
        pt(-self.y, self.x)
    }

    pub fn lerp(self, o: Point, t: f64) -> Point {
        pt(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }

    pub fn rotate_around(self, c: Point, angle: f64) -> Point {
        let (s, co) = angle.sin_cos();
        let d = self - c;
        pt(c.x + d.x * co - d.y * s, c.y + d.x * s + d.y * co)
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, o: Point) -> Point {
        pt(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, o: Point) -> Point {
        pt(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, k: f64) -> Point {
        pt(self.x * k, self.y * k)
    }
}

/// Axis-aligned rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Rect { x, y, w, h }
    }
    pub fn left(&self) -> f64 {
        self.x
    }
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn top(&self) -> f64 {
        self.y
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn center(&self) -> Point {
        pt(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn corners(&self) -> [Point; 4] {
        [
            pt(self.left(), self.top()),
            pt(self.right(), self.top()),
            pt(self.right(), self.bottom()),
            pt(self.left(), self.bottom()),
        ]
    }
    /// Area of the intersection with `o` (0 if disjoint).
    pub fn overlap_area(&self, o: &Rect) -> f64 {
        let w = self.right().min(o.right()) - self.left().max(o.left());
        let h = self.bottom().min(o.bottom()) - self.top().max(o.top());
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }
    pub fn inflate(&self, d: f64) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

/// Total length of a polyline.
pub fn polyline_len(pts: &[Point]) -> f64 {
    pts.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// Points along a circular arc, angles in radians, measured clockwise from
/// "12 o'clock" (the usual pie-chart convention, y pointing down).
pub fn arc_points(c: Point, r: f64, a0: f64, a1: f64, step_px: f64) -> Vec<Point> {
    let n = ((r * (a1 - a0).abs()) / step_px).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f64 / n as f64;
            pt(c.x + r * a.sin(), c.y - r * a.cos())
        })
        .collect()
}

/// Monotone cubic interpolation (Fritsch–Carlson) through points sorted by x,
/// sampled densely. Keeps the curve from overshooting between data points,
/// like d3's `curveMonotoneX`.
pub fn monotone_curve(points: &[Point], samples_per_segment: usize) -> Vec<Point> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let dx: Vec<f64> = points.windows(2).map(|w| w[1].x - w[0].x).collect();
    let slope: Vec<f64> = points
        .windows(2)
        .zip(&dx)
        .map(|(w, &d)| {
            if d.abs() < 1e-12 {
                0.0
            } else {
                (w[1].y - w[0].y) / d
            }
        })
        .collect();
    let mut m = vec![0.0; n];
    m[0] = slope[0];
    m[n - 1] = slope[n - 2];
    for i in 1..n - 1 {
        if slope[i - 1] * slope[i] <= 0.0 {
            m[i] = 0.0;
        } else {
            let w1 = 2.0 * dx[i] + dx[i - 1];
            let w2 = dx[i] + 2.0 * dx[i - 1];
            m[i] = (w1 + w2) / (w1 / slope[i - 1] + w2 / slope[i]);
        }
    }
    let mut out = Vec::with_capacity((n - 1) * samples_per_segment + 1);
    for i in 0..n - 1 {
        let (p0, p1, h) = (points[i], points[i + 1], dx[i]);
        for s in 0..samples_per_segment {
            let t = s as f64 / samples_per_segment as f64;
            let (t2, t3) = (t * t, t * t * t);
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            let y = h00 * p0.y + h10 * h * m[i] + h01 * p1.y + h11 * h * m[i + 1];
            out.push(pt(p0.x + h * t, y));
        }
    }
    out.push(points[n - 1]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_endpoints() {
        let a = arc_points(pt(0.0, 0.0), 10.0, 0.0, std::f64::consts::FRAC_PI_2, 1.0);
        let first = a[0];
        let last = *a.last().unwrap();
        assert!(first.dist(pt(0.0, -10.0)) < 1e-9);
        assert!(last.dist(pt(10.0, 0.0)) < 1e-9);
    }

    #[test]
    fn monotone_passes_through_points() {
        let p = vec![pt(0.0, 0.0), pt(1.0, 5.0), pt(2.0, 3.0), pt(3.0, 3.0)];
        let c = monotone_curve(&p, 8);
        for q in &p {
            assert!(c.iter().any(|r| r.dist(*q) < 1e-9));
        }
        // flat segment must stay flat (no overshoot)
        for r in c.iter().filter(|r| r.x >= 2.0) {
            assert!((r.y - 3.0).abs() < 1e-9);
        }
    }
}
