use crate::color::Gradient;
use crate::render::Canvas;

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub gamma: f32,
    pub bloom: f32,
    pub bloom_radius: f32,
    pub speed_mix: f32,
    pub highlight: f64,
    pub spread: f32,
    pub floor: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            gamma: 1.12,
            bloom: 0.5,
            bloom_radius: 0.006,
            speed_mix: 0.3,
            highlight: 0.9986,
            spread: 0.62,
            floor: 0.07,
        }
    }
}

const QUANTILES: usize = 1024;

struct Ranker {
    table: Vec<u64>,
}

impl Ranker {
    fn build(values: &[u64]) -> Self {
        let stride = (values.len() / 800_000).max(1);
        let mut sample: Vec<u64> = values
            .iter()
            .step_by(stride)
            .copied()
            .filter(|&v| v > 0)
            .collect();

        if sample.is_empty() {
            return Ranker { table: vec![1; 2] };
        }

        sample.sort_unstable();
        let mut table = Vec::with_capacity(QUANTILES + 1);
        for i in 0..=QUANTILES {
            let index = ((sample.len() - 1) * i) / QUANTILES;
            table.push(sample[index]);
        }
        Ranker { table }
    }

    #[inline]
    fn rank(&self, value: u64) -> f32 {
        let position = self.table.partition_point(|&threshold| threshold < value);
        position as f32 / QUANTILES as f32
    }
}

fn percentile_of_nonzero(values: &[u64], q: f64) -> f64 {
    let stride = (values.len() / 600_000).max(1);
    let mut sample: Vec<u64> = values
        .iter()
        .step_by(stride)
        .copied()
        .filter(|&v| v > 0)
        .collect();

    if sample.is_empty() {
        return 1.0;
    }

    sample.sort_unstable();
    let index = ((sample.len() - 1) as f64 * q).round() as usize;
    sample[index.min(sample.len() - 1)] as f64
}

fn box_blur(src: &[f32], dst: &mut [f32], width: usize, height: usize, radius: usize) {
    let window = (radius * 2 + 1) as f32;
    let mut row = vec![0.0f32; width * height];

    for y in 0..height {
        let base = y * width;
        let mut sum = 0.0f32;
        for x in 0..=radius.min(width - 1) {
            sum += src[base + x];
        }
        sum += src[base] * radius as f32;

        for x in 0..width {
            row[base + x] = sum / window;
            let leaving = src[base + x.saturating_sub(radius)];
            let entering = src[base + (x + radius + 1).min(width - 1)];
            sum += entering - leaving;
        }
    }

    for x in 0..width {
        let mut sum = 0.0f32;
        for y in 0..=radius.min(height - 1) {
            sum += row[y * width + x];
        }
        sum += row[x] * radius as f32;

        for y in 0..height {
            dst[y * width + x] = sum / window;
            let leaving = row[y.saturating_sub(radius) * width + x];
            let entering = row[(y + radius + 1).min(height - 1) * width + x];
            sum += entering - leaving;
        }
    }
}

pub fn develop(canvas: &Canvas, gradient: &Gradient, look: &Look) -> Vec<u8> {
    let cells = canvas.width * canvas.height;
    let peak = percentile_of_nonzero(&canvas.density, look.highlight).max(2.0);
    let knee = (peak * 0.000_9).max(1.0);
    let norm = (1.0 + peak / knee).ln();

    let ranker = Ranker::build(&canvas.density);
    let span = 1.0 - look.floor;

    let mut tone = vec![0.0f32; cells];
    for (slot, &value) in tone.iter_mut().zip(canvas.density.iter()) {
        if value == 0 {
            continue;
        }
        let logarithmic = ((1.0 + value as f64 / knee).ln() / norm).clamp(0.0, 1.0) as f32;
        let equalized = ranker.rank(value);
        let blended = logarithmic * (1.0 - look.spread) + equalized * look.spread;
        *slot = (look.floor + blended.clamp(0.0, 1.0) * span).powf(1.0 / look.gamma);
    }

    let radius = ((canvas.width.max(canvas.height) as f32) * look.bloom_radius).round() as usize;
    let mut glow = vec![0.0f32; cells];
    if look.bloom > 0.0 && radius >= 1 {
        let mut scratch = vec![0.0f32; cells];
        box_blur(&tone, &mut scratch, canvas.width, canvas.height, radius);
        box_blur(&scratch, &mut glow, canvas.width, canvas.height, radius);
    }

    let speed_peak = {
        let stride = (cells / 400_000).max(1);
        let mut sample: Vec<f32> = (0..cells)
            .step_by(stride)
            .filter(|&i| canvas.density[i] > 0)
            .map(|i| canvas.speed[i] as f32 / canvas.density[i] as f32)
            .collect();
        if sample.is_empty() {
            1.0
        } else {
            sample.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let index = ((sample.len() - 1) as f32 * 0.985) as usize;
            sample[index].max(1e-6)
        }
    };

    let mut pixels = Vec::with_capacity(cells * 3);
    for index in 0..cells {
        let base = tone[index];
        let lifted = 1.0 - (1.0 - base) * (1.0 - (glow[index] * look.bloom).clamp(0.0, 1.0));

        let velocity = if canvas.density[index] > 0 {
            (canvas.speed[index] as f32 / canvas.density[index] as f32 / speed_peak).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let shifted = lifted * (1.0 - look.speed_mix * 0.5 + look.speed_mix * velocity);
        let rgb = gradient.sample(shifted);
        pixels.extend_from_slice(&rgb);
    }

    pixels
}
