use crate::rng::Rng;

pub type Point = (f64, f64);

pub trait Map: Copy + Send + Sync {
    fn step(&self, p: Point) -> Point;
    fn start(&self) -> Point {
        (0.031_4, 0.027_2)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Clifford {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Map for Clifford {
    #[inline(always)]
    fn step(&self, (x, y): Point) -> Point {
        (
            (self.a * y).sin() + self.c * (self.a * x).cos(),
            (self.b * x).sin() + self.d * (self.b * y).cos(),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DeJong {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Map for DeJong {
    #[inline(always)]
    fn step(&self, (x, y): Point) -> Point {
        (
            (self.a * y).sin() - (self.b * x).cos(),
            (self.c * x).sin() - (self.d * y).cos(),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Svensson {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

impl Map for Svensson {
    #[inline(always)]
    fn step(&self, (x, y): Point) -> Point {
        (
            self.d * (self.a * x).sin() - (self.b * y).sin(),
            self.c * (self.a * x).cos() + (self.b * y).cos(),
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hopalong {
    a: f64,
    b: f64,
    c: f64,
}

impl Map for Hopalong {
    #[inline(always)]
    fn step(&self, (x, y): Point) -> Point {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        (y - sign * (self.b * x - self.c).abs().sqrt(), self.a - x)
    }

    fn start(&self) -> Point {
        (0.0, 0.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Quadratic {
    k: [f64; 12],
}

impl Map for Quadratic {
    #[inline(always)]
    fn step(&self, (x, y): Point) -> Point {
        let k = &self.k;
        (
            k[0] + k[1] * x + k[2] * x * x + k[3] * x * y + k[4] * y + k[5] * y * y,
            k[6] + k[7] * x + k[8] * x * x + k[9] * x * y + k[10] * y + k[11] * y * y,
        )
    }

    fn start(&self) -> Point {
        (0.05, 0.05)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SymmetricIcon {
    lambda: f64,
    alpha: f64,
    beta: f64,
    gamma: f64,
    omega: f64,
    degree: u32,
}

impl Map for SymmetricIcon {
    #[inline(always)]
    fn step(&self, (x, y): Point) -> Point {
        let zzbar = x * x + y * y;
        let mut factor = self.alpha * zzbar + self.lambda;

        let mut zreal = x;
        let mut zimag = y;
        for _ in 0..self.degree.saturating_sub(2) {
            let next = zreal * x - zimag * y;
            zimag = zimag * x + zreal * y;
            zreal = next;
        }

        factor += self.beta * (x * zreal - y * zimag);

        (
            factor * x + self.gamma * zreal - self.omega * y,
            factor * y - self.gamma * zimag + self.omega * x,
        )
    }

    fn start(&self) -> Point {
        (0.01, 0.003)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Attractor {
    Clifford(Clifford),
    DeJong(DeJong),
    Svensson(Svensson),
    Hopalong(Hopalong),
    Quadratic(Quadratic),
    SymmetricIcon(SymmetricIcon),
}

#[macro_export]
macro_rules! with_map {
    ($attractor:expr, |$map:ident| $body:expr) => {
        match $attractor {
            $crate::attractor::Attractor::Clifford($map) => $body,
            $crate::attractor::Attractor::DeJong($map) => $body,
            $crate::attractor::Attractor::Svensson($map) => $body,
            $crate::attractor::Attractor::Hopalong($map) => $body,
            $crate::attractor::Attractor::Quadratic($map) => $body,
            $crate::attractor::Attractor::SymmetricIcon($map) => $body,
        }
    };
}

pub const FAMILY_COUNT: usize = 6;

impl Attractor {
    pub fn sample(rng: &mut Rng, family: usize) -> Self {
        match family % FAMILY_COUNT {
            0 => Attractor::Clifford(Clifford {
                a: rng.range(-2.6, 2.6),
                b: rng.range(-2.6, 2.6),
                c: rng.range(-2.2, 2.2),
                d: rng.range(-2.2, 2.2),
            }),
            1 => Attractor::DeJong(DeJong {
                a: rng.range(-3.0, 3.0),
                b: rng.range(-3.0, 3.0),
                c: rng.range(-3.0, 3.0),
                d: rng.range(-3.0, 3.0),
            }),
            2 => Attractor::Svensson(Svensson {
                a: rng.range(-3.0, 3.0),
                b: rng.range(-3.0, 3.0),
                c: rng.range(-3.0, 3.0),
                d: rng.range(-3.0, 3.0),
            }),
            3 => Attractor::Hopalong(Hopalong {
                a: rng.range(-8.0, 8.0),
                b: rng.range(0.05, 4.0),
                c: rng.range(-8.0, 8.0),
            }),
            4 => {
                let mut k = [0.0f64; 12];
                for slot in k.iter_mut() {
                    *slot = rng.range(-1.2, 1.2);
                }
                Attractor::Quadratic(Quadratic { k })
            }
            _ => Attractor::SymmetricIcon(SymmetricIcon {
                lambda: rng.range(-2.8, 2.4),
                alpha: rng.range(-6.0, 6.0),
                beta: rng.range(-2.0, 2.0),
                gamma: rng.range(-2.0, 2.0),
                omega: rng.range(-0.8, 0.8),
                degree: 3 + rng.below(10) as u32,
            }),
        }
    }

    pub fn family_name(&self) -> &'static str {
        match self {
            Attractor::Clifford(_) => "clifford",
            Attractor::DeJong(_) => "dejong",
            Attractor::Svensson(_) => "svensson",
            Attractor::Hopalong(_) => "hopalong",
            Attractor::Quadratic(_) => "quadratic",
            Attractor::SymmetricIcon(_) => "symmetric-icon",
        }
    }
}
