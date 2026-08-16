use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use crate::attractor::{Attractor, Map, Point};
use crate::search::Bounds;
use crate::with_map;

pub const CHUNKS: usize = 256;
const WARMUP: usize = 4_000;
const WEIGHT: f64 = 1024.0;
const SPEED_SCALE: f64 = 256.0;

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub density: Vec<u64>,
    pub speed: Vec<u64>,
}

pub struct Plan {
    pub width: usize,
    pub height: usize,
    pub samples: u64,
    pub view: Bounds,
}

impl Plan {
    pub fn new(width: usize, height: usize, samples: u64, bounds: Bounds, zoom: f64) -> Self {
        let aspect = width as f64 / height as f64;
        let view = bounds.fit_aspect(aspect).padded(0.045 / zoom.max(0.05));
        Plan {
            width,
            height,
            samples,
            view,
        }
    }
}

fn accumulate<M: Map, F: Fn(u64) + Sync>(
    map: &M,
    plan: &Plan,
    density: &[AtomicU64],
    speed: &[AtomicU64],
    tick: F,
) {
    let w = plan.width as f64;
    let h = plan.height as f64;
    let sx = (w - 1.0) / plan.view.width();
    let sy = (h - 1.0) / plan.view.height();
    let per_chunk = plan.samples / CHUNKS as u64;
    let base = map.start();

    (0..CHUNKS).into_par_iter().for_each(|chunk| {
        let drift = chunk as f64;
        let mut p: Point = (
            base.0 + drift * 0.013_717_421,
            base.1 + drift * 0.007_311_907,
        );

        for _ in 0..WARMUP {
            p = map.step(p);
            if !p.0.is_finite() || !p.1.is_finite() {
                return;
            }
        }

        let mut previous = p;
        for _ in 0..per_chunk {
            p = map.step(p);
            if !p.0.is_finite() || !p.1.is_finite() {
                break;
            }

            let fx = (p.0 - plan.view.min_x) * sx;
            let fy = (plan.view.max_y - p.1) * sy;

            if fx >= 0.0 && fy >= 0.0 && fx < w - 1.0 && fy < h - 1.0 {
                let x0 = fx as usize;
                let y0 = fy as usize;
                let tx = fx - x0 as f64;
                let ty = fy - y0 as f64;
                let base_index = y0 * plan.width + x0;

                let w00 = ((1.0 - tx) * (1.0 - ty) * WEIGHT) as u64;
                let w10 = (tx * (1.0 - ty) * WEIGHT) as u64;
                let w01 = ((1.0 - tx) * ty * WEIGHT) as u64;
                let w11 = (tx * ty * WEIGHT) as u64;

                density[base_index].fetch_add(w00, Ordering::Relaxed);
                density[base_index + 1].fetch_add(w10, Ordering::Relaxed);
                density[base_index + plan.width].fetch_add(w01, Ordering::Relaxed);
                density[base_index + plan.width + 1].fetch_add(w11, Ordering::Relaxed);

                let dx = (p.0 - previous.0) * sx;
                let dy = (p.1 - previous.1) * sy;
                let travel = (dx * dx + dy * dy).sqrt().min(512.0);
                speed[base_index].fetch_add((travel * SPEED_SCALE) as u64, Ordering::Relaxed);
            }

            previous = p;
        }

        tick(per_chunk);
    });
}

pub fn render<F: Fn(u64) + Sync>(attractor: &Attractor, plan: &Plan, tick: F) -> Canvas {
    let cells = plan.width * plan.height;
    let density: Vec<AtomicU64> = (0..cells).map(|_| AtomicU64::new(0)).collect();
    let speed: Vec<AtomicU64> = (0..cells).map(|_| AtomicU64::new(0)).collect();

    with_map!(*attractor, |m| accumulate(
        &m, plan, &density, &speed, &tick
    ));

    Canvas {
        width: plan.width,
        height: plan.height,
        density: density.into_iter().map(|v| v.into_inner()).collect(),
        speed: speed.into_iter().map(|v| v.into_inner()).collect(),
    }
}
