use rayon::prelude::*;

use crate::attractor::{Attractor, FAMILY_COUNT, Map, Point};
use crate::rng;
use crate::with_map;

const WARMUP: usize = 2_000;
const LYAPUNOV_STEPS: usize = 12_000;
const SAMPLE_STEPS: usize = 40_000;
const GRID: usize = 160;
const SEPARATION: f64 = 1e-9;
const ESCAPE: f64 = 1.0e4;

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl Bounds {
    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }

    pub fn padded(&self, factor: f64) -> Bounds {
        let dx = self.width() * factor;
        let dy = self.height() * factor;
        Bounds {
            min_x: self.min_x - dx,
            max_x: self.max_x + dx,
            min_y: self.min_y - dy,
            max_y: self.max_y + dy,
        }
    }

    pub fn fit_aspect(&self, aspect: f64) -> Bounds {
        let cx = (self.min_x + self.max_x) * 0.5;
        let cy = (self.min_y + self.max_y) * 0.5;
        let mut w = self.width().max(1e-9);
        let mut h = self.height().max(1e-9);
        if w / h < aspect {
            w = h * aspect;
        } else {
            h = w / aspect;
        }
        Bounds {
            min_x: cx - w * 0.5,
            max_x: cx + w * 0.5,
            min_y: cy - h * 0.5,
            max_y: cy + h * 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub attractor: Attractor,
    pub bounds: Bounds,
    pub lyapunov: f64,
    pub fill: f64,
    pub detail: f64,
    pub score: f64,
    pub index: u64,
}

fn finite(p: Point) -> bool {
    p.0.is_finite() && p.1.is_finite() && p.0.abs() < ESCAPE && p.1.abs() < ESCAPE
}

fn lyapunov<M: Map>(map: &M, start: Point) -> Option<f64> {
    let mut p = start;
    for _ in 0..WARMUP {
        p = map.step(p);
        if !finite(p) {
            return None;
        }
    }

    let mut q = (p.0 + SEPARATION, p.1);
    let mut sum = 0.0;
    let mut counted = 0usize;

    for _ in 0..LYAPUNOV_STEPS {
        p = map.step(p);
        q = map.step(q);
        if !finite(p) || !finite(q) {
            return None;
        }
        let dx = q.0 - p.0;
        let dy = q.1 - p.1;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= 0.0 || !dist.is_finite() {
            return None;
        }
        sum += (dist / SEPARATION).ln();
        counted += 1;
        let scale = SEPARATION / dist;
        q = (p.0 + dx * scale, p.1 + dy * scale);
    }

    if counted == 0 {
        return None;
    }
    let value = sum / counted as f64;
    value.is_finite().then_some(value)
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn survey<M: Map>(map: &M, start: Point) -> Option<(Bounds, f64, f64)> {
    let mut p = start;
    for _ in 0..WARMUP {
        p = map.step(p);
        if !finite(p) {
            return None;
        }
    }

    let mut xs = Vec::with_capacity(SAMPLE_STEPS);
    let mut ys = Vec::with_capacity(SAMPLE_STEPS);
    let mut trail = Vec::with_capacity(SAMPLE_STEPS);

    for _ in 0..SAMPLE_STEPS {
        p = map.step(p);
        if !finite(p) {
            return None;
        }
        xs.push(p.0);
        ys.push(p.1);
        trail.push(p);
    }

    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let bounds = Bounds {
        min_x: percentile(&xs, 0.011),
        max_x: percentile(&xs, 0.989),
        min_y: percentile(&ys, 0.011),
        max_y: percentile(&ys, 0.989),
    };

    if bounds.width() < 1e-4 || bounds.height() < 1e-4 {
        return None;
    }

    let mut cells = vec![0u32; GRID * GRID];
    let sx = (GRID as f64 - 1.0) / bounds.width();
    let sy = (GRID as f64 - 1.0) / bounds.height();
    let mut inside = 0u64;
    for (x, y) in trail {
        let gx = ((x - bounds.min_x) * sx) as isize;
        let gy = ((y - bounds.min_y) * sy) as isize;
        if gx >= 0 && gy >= 0 && (gx as usize) < GRID && (gy as usize) < GRID {
            cells[gy as usize * GRID + gx as usize] += 1;
            inside += 1;
        }
    }

    if inside < (SAMPLE_STEPS as u64) / 4 {
        return None;
    }

    let visited = cells.iter().filter(|&&c| c > 0).count();
    let fill = visited as f64 / (GRID * GRID) as f64;

    let total = inside as f64;
    let mut entropy = 0.0;
    for &count in cells.iter().filter(|&&c| c > 0) {
        let p = count as f64 / total;
        entropy -= p * p.ln();
    }
    let detail = entropy / ((GRID * GRID) as f64).ln();

    Some((bounds, fill, detail))
}

fn bell(value: f64, center: f64, spread: f64) -> f64 {
    let t = (value - center) / spread;
    (-0.5 * t * t).exp()
}

fn evaluate(attractor: Attractor, index: u64) -> Option<Candidate> {
    let start = with_map!(attractor, |m| m.start());
    let lyap = with_map!(attractor, |m| lyapunov(&m, start))?;

    if !(0.035..1.6).contains(&lyap) {
        return None;
    }

    let (bounds, fill, detail) = with_map!(attractor, |m| survey(&m, start))?;

    if !(0.03..0.86).contains(&fill) {
        return None;
    }

    let aspect = bounds.width() / bounds.height();
    if !(0.28..3.6).contains(&aspect) {
        return None;
    }

    let chaos = bell(lyap.ln(), (0.30f64).ln(), 0.85);
    let density = bell(fill, 0.30, 0.19);
    let shape = bell(aspect.ln(), 0.0, 0.72);
    let richness = 0.35 + 0.65 * detail.clamp(0.0, 1.0);

    let score = chaos * density * shape * richness;

    Some(Candidate {
        attractor,
        bounds,
        lyapunov: lyap,
        fill,
        detail,
        score,
        index,
    })
}

fn collect(text: &str, tries: usize) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = (0..tries as u64)
        .into_par_iter()
        .filter_map(|index| {
            let mut rng = rng::from_text(text, index);
            let family = (index as usize) % FAMILY_COUNT;
            let attractor = Attractor::sample(&mut rng, family);
            evaluate(attractor, index)
        })
        .collect();

    found.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap()
            .then(a.index.cmp(&b.index))
    });

    found
}

pub fn best_of(text: &str, tries: usize, skip: usize) -> Option<Candidate> {
    collect(text, tries).into_iter().nth(skip)
}

pub fn ranked(text: &str, tries: usize, take: usize) -> Vec<Candidate> {
    let mut found = collect(text, tries);
    found.truncate(take);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_is_deterministic() {
        let a = best_of("Katharina", 120, 0).expect("candidate");
        let b = best_of("Katharina", 120, 0).expect("candidate");
        assert_eq!(a.index, b.index);
        assert!((a.score - b.score).abs() < 1e-12);
    }

    #[test]
    fn survivors_are_chaotic_and_bounded() {
        for candidate in ranked("assorted seeds", 240, 8) {
            assert!(candidate.lyapunov > 0.0);
            assert!(candidate.bounds.width().is_finite());
            assert!(candidate.bounds.width() > 0.0);
            assert!(candidate.fill > 0.0 && candidate.fill < 1.0);
        }
    }

    #[test]
    fn variants_differ() {
        let first = best_of("variety", 300, 0).expect("candidate");
        let second = best_of("variety", 300, 1).expect("candidate");
        assert_ne!(first.index, second.index);
    }

    #[test]
    fn aspect_fitting_matches_target() {
        let bounds = Bounds {
            min_x: -1.0,
            max_x: 1.0,
            min_y: -0.25,
            max_y: 0.25,
        };
        let fitted = bounds.fit_aspect(2.0);
        assert!((fitted.width() / fitted.height() - 2.0).abs() < 1e-9);
    }
}
