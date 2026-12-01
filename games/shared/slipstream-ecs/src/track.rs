//! Procedural Slipstream circuit generator: closed technical loops with alternate fork roads,
//! biome selection, mitered road boundaries and junction-clipped barrier edges.

use std::f32::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

pub const TRACK_POINTS: usize = 128;
pub const GATE_STRIDE: usize = 8;
pub const PICKUP_STRIDE: usize = 16;
const COORD_LIMIT: f32 = 60_000.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn from_angle(a: f32) -> Self {
        Self::new(a.cos(), a.sin())
    }

    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y
    }

    pub fn cross(self, o: Self) -> f32 {
        self.x * o.y - self.y * o.x
    }

    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-6 {
            self * (1.0 / l)
        } else {
            Self::new(1.0, 0.0)
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f32) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Biome {
    Ocean,
    Desert,
    Orbit,
}

impl Biome {
    pub fn from_seed(seed: u64) -> Self {
        match hash(seed ^ 0x7e22_a9b3) % 3 {
            0 => Biome::Ocean,
            1 => Biome::Desert,
            _ => Biome::Orbit,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Biome::Ocean => "OCEAN CAUSEWAY",
            Biome::Desert => "DESERT CANYON",
            Biome::Orbit => "ORBITAL RELAY",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub seed: u64,
    /// Closed centerline, last point connects back to the first. Point 0 is the start line.
    pub points: Vec<Vec2>,
    /// Full road width in world units (450..560).
    pub width: f32,
    /// Alternate routes replace the same number of main-route samples and rejoin it.
    pub branches: Vec<Branch>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub start: usize,
    /// Open centerline, including both junctions. Samples share main-route progress.
    pub points: Vec<Vec2>,
}

pub fn hash(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

pub fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn unit(state: &mut u64) -> f32 {
    (splitmix(state) >> 40) as f32 / 16_777_216.0
}

fn range(state: &mut u64, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * unit(state)
}

pub fn wrap_angle(a: f32) -> f32 {
    let a = a.rem_euclid(TAU);
    if a > PI { a - TAU } else { a }
}

pub fn point_segment_sq(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let t = if l2 > 1e-9 {
        ((p - a).dot(ab) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = a + ab * t;
    let d = p - q;
    (q, d.dot(d))
}

pub fn point_segment(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
    let (q, d2) = point_segment_sq(p, a, b);
    (q, d2.sqrt())
}

fn segments_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let s1 = (b - a).cross(c - a);
    let s2 = (b - a).cross(d - a);
    let s3 = (d - c).cross(a - c);
    let s4 = (d - c).cross(b - c);
    s1 * s2 < 0.0 && s3 * s4 < 0.0
}

fn segment_distance(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f32 {
    if segments_intersect(a, b, c, d) {
        return 0.0;
    }
    point_segment(a, c, d)
        .1
        .min(point_segment(b, c, d).1)
        .min(point_segment(c, a, b).1)
        .min(point_segment(d, a, b).1)
}

pub fn circumradius(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    let cross = (b - a).cross(c - a).abs();
    if cross < 1e-3 {
        return f32::INFINITY;
    }
    (b - a).len() * (c - b).len() * (c - a).len() / (2.0 * cross)
}

fn resample_loop(points: &[Vec2]) -> Vec<Vec2> {
    let lengths: Vec<_> = (0..points.len())
        .map(|i| (points[(i + 1) % points.len()] - points[i]).len())
        .collect();
    let length: f32 = lengths.iter().sum();
    let (mut segment, mut passed) = (0, 0.0);
    (0..TRACK_POINTS)
        .map(|i| {
            let distance = length * i as f32 / TRACK_POINTS as f32;
            while segment + 1 < points.len() && passed + lengths[segment] < distance {
                passed += lengths[segment];
                segment += 1;
            }
            let t = (distance - passed) / lengths[segment];
            points[segment] + (points[(segment + 1) % points.len()] - points[segment]) * t
        })
        .collect()
}

impl Track {
    pub fn generate(seed: u64) -> Self {
        for attempt in 0..96u64 {
            let mut rng = seed ^ attempt.wrapping_mul(0xD1B5_4A32_D192_ED03);
            let mut track = Self::candidate(seed, &mut rng);
            if track.valid() {
                track.add_branches(&mut rng);
                return track;
            }
        }
        let mut track = Self::reserve_layout(seed);
        track.add_branches(&mut (seed ^ 0x726f_7574_6573));
        track
    }

    pub fn biome(&self) -> Biome {
        Biome::from_seed(self.seed)
    }

    pub fn reserve_layout(seed: u64) -> Self {
        let rotation = (seed % 360) as f32 * PI / 180.0;
        let points: Vec<_> = (0..TRACK_POINTS)
            .map(|i| {
                let t = TAU * i as f32 / TRACK_POINTS as f32;
                let radius = 7600.0 + 3200.0 * (t * 3.0).cos();
                Vec2::from_angle(t + rotation) * radius
            })
            .collect();
        Self {
            seed,
            points: resample_loop(&points),
            width: 500.0,
            branches: Vec::new(),
        }
    }

    fn candidate(seed: u64, rng: &mut u64) -> Self {
        let base = range(rng, 6500.0, 8500.0);
        let stretch = range(rng, 0.65, 1.5);
        let rotation = range(rng, -PI, PI);
        let knots = 12 + (splitmix(rng) % 5) as usize;
        let spacing = 3 + (splitmix(rng) % 2) as usize;
        let anchors: Vec<_> = (0..knots)
            .map(|i| {
                let angle = (i as f32 + range(rng, -0.18, 0.18)) * TAU / knots as f32;
                let radius = base
                    * if i % spacing == 1 {
                        range(rng, 0.40, 0.61)
                    } else {
                        range(rng, 0.84, 1.17)
                    };
                Vec2::new(
                    radius * angle.cos() * stretch,
                    radius * angle.sin() / stretch,
                )
            })
            .collect();
        let mut dense = Vec::with_capacity(knots * 32);
        for i in 0..knots {
            let [a, b, c, d] = [
                anchors[(i + knots - 1) % knots],
                anchors[i],
                anchors[(i + 1) % knots],
                anchors[(i + 2) % knots],
            ];
            for step in 0..32 {
                let t = step as f32 / 32.0;
                let p = (b * 2.0
                    + (c - a) * t
                    + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t)
                    + (b * 3.0 - a - c * 3.0 + d) * (t * t * t))
                    * 0.5;
                dense.push(Vec2::new(
                    p.x * rotation.cos() - p.y * rotation.sin(),
                    p.x * rotation.sin() + p.y * rotation.cos(),
                ));
            }
        }
        let mut points = resample_loop(&dense);
        if splitmix(rng) & 1 == 1 {
            points.reverse();
        }
        let n = points.len();
        let turn = |i: usize| {
            let dir = |j: usize| (points[(j + 1) % n] - points[j % n]).norm();
            (0..9)
                .map(|k| {
                    dir(i + n + k - 5)
                        .dot(dir(i + n + k - 4))
                        .clamp(-1.0, 1.0)
                        .acos()
                })
                .sum::<f32>()
        };
        let start = (0..n)
            .min_by(|&a, &b| turn(a).total_cmp(&turn(b)))
            .unwrap_or(0);
        points.rotate_left(start);
        Self {
            seed,
            points,
            width: range(rng, 450.0, 560.0),
            branches: Vec::new(),
        }
    }

    fn add_branches(&mut self, rng: &mut u64) {
        let wanted = 1 + (splitmix(rng) % 3) as usize;
        for _ in 0..96 {
            if self.branches.len() == wanted {
                break;
            }
            let span = GATE_STRIDE * (2 + (splitmix(rng) % 2) as usize);
            let start = GATE_STRIDE
                * (1 + (splitmix(rng) % ((self.points.len() - span) / GATE_STRIDE - 1) as u64)
                    as usize);
            if self.branches.iter().any(|b| {
                start <= b.start + b.points.len() + GATE_STRIDE
                    && b.start <= start + span + GATE_STRIDE
            }) {
                continue;
            }
            let offset =
                self.width * range(rng, 2.8, 5.2) * if splitmix(rng) & 1 == 0 { -1.0 } else { 1.0 };
            let skew = range(rng, -0.5, 0.5);
            let points = (0..=span)
                .map(|j| {
                    let i = start + j;
                    let t = j as f32 / span as f32;
                    let forward =
                        (self.points[(i + 1) % self.points.len()] - self.points[i - 1]).norm();
                    let lateral = Vec2::new(-forward.y, forward.x);
                    let envelope = (PI * t).sin().powi(2);
                    self.points[i] + lateral * (offset * envelope * (1.0 + skew * (TAU * t).sin()))
                })
                .collect::<Vec<_>>();
            self.branches.push(Branch { start, points });
            if !self.valid() {
                self.branches.pop();
            }
        }
    }

    pub fn paths(&self) -> impl Iterator<Item = (&[Vec2], bool)> {
        std::iter::once((self.points.as_slice(), true))
            .chain(self.branches.iter().map(|b| (b.points.as_slice(), false)))
    }

    pub fn segments(&self) -> impl Iterator<Item = (Vec2, Vec2, usize)> + '_ {
        self.paths()
            .enumerate()
            .flat_map(|(route, (points, closed))| {
                let start = if route == 0 {
                    0
                } else {
                    self.branches[route - 1].start
                };
                (0..points.len().saturating_sub(usize::from(!closed)))
                    .map(move |i| (points[i], points[(i + 1) % points.len()], start + i))
            })
    }

    pub fn tangent(&self, position: Vec2) -> Vec2 {
        self.segments()
            .min_by(|&(a, b, _), &(c, d, _)| {
                point_segment(position, a, b)
                    .1
                    .total_cmp(&point_segment(position, c, d).1)
            })
            .map_or(Vec2::new(1.0, 0.0), |(a, b, _)| (b - a).norm())
    }

    pub fn valid(&self) -> bool {
        let n = self.points.len();
        if !(32..=512).contains(&n) || !n.is_multiple_of(GATE_STRIDE) || n > TRACK_POINTS * 4 {
            return false;
        }
        if !self.width.is_finite() || !(100.0..=1000.0).contains(&self.width) {
            return false;
        }
        if self
            .points
            .iter()
            .any(|p| !p.is_finite() || p.x.abs() > COORD_LIMIT || p.y.abs() > COORD_LIMIT)
        {
            return false;
        }
        for i in 0..n {
            let (a, b, c) = (
                self.points[i],
                self.points[(i + 1) % n],
                self.points[(i + 2) % n],
            );
            if (b - a).len() < 20.0 || circumradius(a, b, c) < self.width {
                return false;
            }
        }
        let clearance = self.width * 1.5;
        for i in 0..n {
            for j in (i + 1)..n {
                let gap = (j - i).min(n - (j - i));
                if gap <= 2 {
                    continue;
                }
                let d = segment_distance(
                    self.points[i],
                    self.points[(i + 1) % n],
                    self.points[j],
                    self.points[(j + 1) % n],
                );
                if d < clearance {
                    return false;
                }
            }
        }
        if self.branches.len() > 3 {
            return false;
        }
        for (index, branch) in self.branches.iter().enumerate() {
            let start = branch.start;
            let len = branch.points.len();
            if !start.is_multiple_of(GATE_STRIDE)
                || start < GATE_STRIDE
                || !(GATE_STRIDE * 2 + 1..=GATE_STRIDE * 3 + 1).contains(&len)
                || !(len - 1).is_multiple_of(GATE_STRIDE)
                || start >= n
                || len >= n - start
                || (branch.points[0] - self.points[start]).len() > 0.01
                || (branch.points[len - 1] - self.points[start + len - 1]).len() > 0.01
                || branch
                    .points
                    .iter()
                    .any(|p| !p.is_finite() || p.x.abs() > COORD_LIMIT || p.y.abs() > COORD_LIMIT)
            {
                return false;
            }
            for (i, pair) in branch.points.windows(2).enumerate() {
                if (pair[1] - pair[0]).len() < 20.0
                    || (i > 0 && circumradius(branch.points[i - 1], pair[0], pair[1]) < self.width)
                {
                    return false;
                }
                for j in 0..n {
                    let junction = (i < 4 && j.abs_diff(start) < 5)
                        || (i + 5 >= len && j.abs_diff(start + len - 1) < 5);
                    if !junction
                        && segment_distance(
                            pair[0],
                            pair[1],
                            self.points[j],
                            self.points[(j + 1) % n],
                        ) < self.width * 1.2
                    {
                        return false;
                    }
                }
                for earlier in &self.branches[..index] {
                    if earlier
                        .points
                        .windows(2)
                        .any(|p| segment_distance(pair[0], pair[1], p[0], p[1]) < self.width * 1.5)
                    {
                        return false;
                    }
                }
                for other in branch.points.windows(2).skip(i + 3) {
                    if segment_distance(pair[0], pair[1], other[0], other[1]) < self.width * 1.5 {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Boost pad centers derived from the centerline on nearly straight sections.
    pub fn boost_pads(&self) -> Vec<Vec2> {
        let n = self.points.len();
        let dir = |j: usize| (self.points[(j + 1) % n] - self.points[j % n]).norm();
        (0..n / PICKUP_STRIDE)
            .map(|k| k * PICKUP_STRIDE + 12)
            .filter(|&i| (0..4).all(|d| dir(i + n - 2 + d).dot(dir(i + n - 1 + d)) > 0.998))
            .map(|i| self.points[i % n])
            .collect()
    }

    pub fn gate_count(&self) -> usize {
        (self.points.len() / GATE_STRIDE).max(1)
    }

    pub fn gate(&self, i: usize) -> (Vec2, Vec2) {
        let n = self.points.len();
        let idx = (i % self.gate_count()) * GATE_STRIDE;
        (
            self.points[idx],
            (self.points[(idx + 1) % n] - self.points[(idx + n - 1) % n]).norm(),
        )
    }

    pub fn nearest(&self, p: Vec2) -> (Vec2, f32, usize) {
        let mut best_q = Vec2::default();
        let mut best_d2 = f32::INFINITY;
        let mut best_i = 0;
        for (a, b, i) in self.segments() {
            let (q, d2) = point_segment_sq(p, a, b);
            if d2 < best_d2 {
                best_q = q;
                best_d2 = d2;
                best_i = i;
            }
        }
        (best_q, best_d2.sqrt(), best_i)
    }

    pub fn gates(&self, checkpoint: usize) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let index = checkpoint * GATE_STRIDE;
        std::iter::once(self.gate(checkpoint)).chain(self.branches.iter().filter_map(
            move |branch| {
                if index > branch.start && index < branch.start + branch.points.len() - 1 {
                    let i = index - branch.start;
                    Some((
                        branch.points[i],
                        (branch.points[i + 1] - branch.points[i - 1]).norm(),
                    ))
                } else {
                    None
                }
            },
        ))
    }

    pub fn pose_behind_start(&self, dist: f32) -> (Vec2, Vec2) {
        let n = self.points.len();
        let mut at = self.points[0];
        let mut remaining = dist;
        let mut dir = (self.points[0] - self.points[n - 1]).norm();
        for step in 0..n {
            let i = (n - 1 + n - step) % n;
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            dir = (b - a).norm();
            let len = (b - a).len();
            if remaining <= len {
                return (at - dir * remaining, dir);
            }
            remaining -= len;
            at = a;
        }
        (at, dir)
    }

    /// Axis-aligned bounding box of all road centerlines `(min_x, min_y, max_x, max_y)`.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let Some(first) = self.points.first() else {
            return (0.0, 0.0, 1.0, 1.0);
        };
        let (mut minx, mut miny, mut maxx, mut maxy) = (first.x, first.y, first.x, first.y);
        for p in self.paths().flat_map(|(pts, _)| pts) {
            minx = minx.min(p.x);
            maxx = maxx.max(p.x);
            miny = miny.min(p.y);
            maxy = maxy.max(p.y);
        }
        (minx, miny, maxx, maxy)
    }
}

/// Mitered lateral offsets of a road centerline. Retains the end tangents for open fork roads.
pub fn offset_path(pts: &[Vec2], half: f32, side: f32, closed: bool) -> Vec<Vec2> {
    let n = pts.len();
    let dir = |a: Vec2, b: Vec2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l = (dx * dx + dy * dy).sqrt();
        if l > 1e-6 {
            (dx / l, dy / l)
        } else {
            (1.0, 0.0)
        }
    };
    (0..n)
        .map(|i| {
            let previous = if i == 0 && !closed {
                0
            } else {
                (i + n - 1) % n
            };
            let next = if i + 1 == n && !closed {
                i
            } else {
                (i + 1) % n
            };
            let d0 = if previous == i {
                dir(pts[i], pts[next])
            } else {
                dir(pts[previous], pts[i])
            };
            let d1 = if next == i {
                d0
            } else {
                dir(pts[i], pts[next])
            };
            let (n0, n1) = ((-d0.1, d0.0), (-d1.1, d1.0));
            let (mx, my) = (n0.0 + n1.0, n0.1 + n1.1);
            let ml = (mx * mx + my * my).sqrt();
            let (mx, my) = if ml > 1e-4 { (mx / ml, my / ml) } else { n1 };
            let k = (mx * n1.0 + my * n1.1).max(0.45);
            Vec2::new(
                pts[i].x + mx * half * side / k,
                pts[i].y + my * half * side / k,
            )
        })
        .collect()
}

/// Barrier and lane-stripe edges clipped cleanly around fork junctions so no wall crosses a split.
pub fn road_edges(track: &Track, inset: f32) -> Vec<(Vec2, Vec2, bool)> {
    let roads: Vec<(&[Vec2], bool)> = track.paths().filter(|(p, _)| p.len() >= 2).collect();
    let width = track.width;
    let mut edges: Vec<(Vec2, Vec2, bool)> = Vec::new();
    for (route, &(pts, closed)) in roads.iter().enumerate() {
        let segs = pts.len().saturating_sub(usize::from(!closed));
        let visible = |p: Vec2| {
            roads.iter().enumerate().all(|(other, &(opts, oclosed))| {
                if other == route {
                    return true;
                }
                let osegs = opts.len().saturating_sub(usize::from(!oclosed));
                (0..osegs).all(|i| {
                    let (a, b) = (opts[i], opts[(i + 1) % opts.len()]);
                    point_segment(p, a, b).1 >= width * 0.505
                })
            })
        };
        for direction in [-1.0, 1.0] {
            let side = offset_path(pts, width * 0.5 * inset, direction, closed);
            for i in 0..segs {
                let (a, b) = (side[i], side[(i + 1) % side.len()]);
                let amber = (i / 2) % 4 == 0;
                // Fast path: most segments are clear of junctions and need no subdivision.
                if visible(a) && visible(b) && visible((a + b) * 0.5) {
                    let edge = (a, b, amber);
                    if let Some(last) = edges.last_mut()
                        && last.2 == edge.2
                        && (last.1 - edge.0).len() < 0.01
                        && (last.1 - last.0).norm().dot((edge.1 - edge.0).norm()) > 0.996
                    {
                        last.1 = edge.1;
                    } else {
                        edges.push(edge);
                    }
                    continue;
                }
                for part in 0..8 {
                    let (mut lo, mut hi) = (part as f32 / 8.0, (part + 1) as f32 / 8.0);
                    let (first, last) = (visible(a + (b - a) * lo), visible(a + (b - a) * hi));
                    if !first && !last {
                        continue;
                    }
                    if first != last {
                        let (mut l, mut h) = (lo, hi);
                        for _ in 0..8 {
                            let m = (l + h) * 0.5;
                            if visible(a + (b - a) * m) == first {
                                l = m;
                            } else {
                                h = m;
                            }
                        }
                        if first {
                            hi = (l + h) * 0.5;
                        } else {
                            lo = (l + h) * 0.5;
                        }
                    }
                    let edge = (a + (b - a) * lo, a + (b - a) * hi, amber);
                    if let Some(last) = edges.last_mut()
                        && last.2 == edge.2
                        && (last.1 - edge.0).len() < 0.01
                        && (last.1 - last.0).norm().dot((edge.1 - edge.0).norm()) > 0.996
                    {
                        last.1 = edge.1;
                    } else {
                        edges.push(edge);
                    }
                }
            }
        }
    }
    edges
}

/// Finds the next track seed after `seed` whose procedural biome matches `target`.
pub fn next_seed_for_biome(seed: u64, target: Biome) -> u64 {
    let mut s = seed.wrapping_add(1);
    while Biome::from_seed(s) != target {
        s = s.wrapping_add(1);
    }
    s
}
