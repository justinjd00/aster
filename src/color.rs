#[derive(Clone, Copy, Debug)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub fn linear_to_oklab(r: f32, g: f32, b: f32) -> Oklab {
    let l = 0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b;

    let l = l.cbrt();
    let m = m.cbrt();
    let s = s.cbrt();

    Oklab {
        l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    }
}

pub fn oklab_to_linear(c: Oklab) -> (f32, f32, f32) {
    let l = c.l + 0.396_337_78 * c.a + 0.215_803_76 * c.b;
    let m = c.l - 0.105_561_346 * c.a - 0.063_854_17 * c.b;
    let s = c.l - 0.089_484_18 * c.a - 1.291_485_5 * c.b;

    let l = l * l * l;
    let m = m * m * m;
    let s = s * s * s;

    (
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    )
}

fn hex_to_oklab(hex: &str) -> Oklab {
    let value = u32::from_str_radix(hex, 16).unwrap_or(0);
    let r = ((value >> 16) & 0xff) as f32 / 255.0;
    let g = ((value >> 8) & 0xff) as f32 / 255.0;
    let b = (value & 0xff) as f32 / 255.0;
    linear_to_oklab(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))
}

pub struct Palette {
    pub name: &'static str,
    pub stops: &'static [&'static str],
}

pub const PALETTES: &[Palette] = &[
    Palette {
        name: "nebula",
        stops: &["03040e", "1b1145", "5a1d8f", "c2379a", "ff8a5c", "ffe9b8"],
    },
    Palette {
        name: "ember",
        stops: &["05030a", "2a0a2e", "8c1f2f", "e0561a", "ffb02e", "fff3c8"],
    },
    Palette {
        name: "aurora",
        stops: &["020d14", "06304a", "0d7a6a", "4ecb6a", "c8f06e", "f2ffe0"],
    },
    Palette {
        name: "ink",
        stops: &["040406", "141922", "3a4a5e", "7f92a6", "c6d4e0", "ffffff"],
    },
    Palette {
        name: "gold",
        stops: &["0a0612", "30161f", "7d4a15", "d59a22", "f7de6e", "fffbe8"],
    },
    Palette {
        name: "sakura",
        stops: &["0c0410", "2e0b32", "7a1f63", "d1478c", "ff9d7a", "ffeede"],
    },
    Palette {
        name: "cobalt",
        stops: &["01030f", "08204f", "1160c0", "39b6e8", "9ef0d8", "f2fffb"],
    },
    Palette {
        name: "verdant",
        stops: &["04100c", "0d3626", "2c7a3c", "84b83a", "e0d05a", "fdf6d0"],
    },
    Palette {
        name: "magma",
        stops: &["060208", "2e0538", "8f0f52", "e03a3a", "ff8f2e", "ffe07a"],
    },
    Palette {
        name: "arctic",
        stops: &["01060e", "0a2547", "1f6aa0", "5cc0d0", "b8e8d8", "ffffff"],
    },
    Palette {
        name: "vintage",
        stops: &["0a0806", "2e2118", "6e4f30", "b08a34", "dcc472", "f7eed6"],
    },
    Palette {
        name: "violet",
        stops: &["04030f", "1a0a4e", "4b1fa8", "8b5cf6", "dba6f0", "f6ecff"],
    },
];

pub const LUT_SIZE: usize = 2048;

pub struct Gradient {
    lut: Vec<[u8; 3]>,
}

impl Gradient {
    pub fn build(palette: &Palette) -> Self {
        let stops: Vec<Oklab> = palette.stops.iter().map(|s| hex_to_oklab(s)).collect();
        let mut lut = Vec::with_capacity(LUT_SIZE);

        for i in 0..LUT_SIZE {
            let t = i as f32 / (LUT_SIZE - 1) as f32;
            let scaled = t * (stops.len() - 1) as f32;
            let index = (scaled.floor() as usize).min(stops.len() - 2);
            let local = scaled - index as f32;
            let smooth = local * local * (3.0 - 2.0 * local);

            let a = stops[index];
            let b = stops[index + 1];
            let mixed = Oklab {
                l: a.l + (b.l - a.l) * smooth,
                a: a.a + (b.a - a.a) * smooth,
                b: a.b + (b.b - a.b) * smooth,
            };

            let (r, g, bl) = oklab_to_linear(mixed);
            lut.push([
                (linear_to_srgb(r.max(0.0)).clamp(0.0, 1.0) * 255.0).round() as u8,
                (linear_to_srgb(g.max(0.0)).clamp(0.0, 1.0) * 255.0).round() as u8,
                (linear_to_srgb(bl.max(0.0)).clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }

        Gradient { lut }
    }

    #[inline]
    pub fn sample(&self, t: f32) -> [u8; 3] {
        let index = (t.clamp(0.0, 1.0) * (LUT_SIZE - 1) as f32) as usize;
        self.lut[index]
    }
}

pub fn by_name(name: &str) -> Option<&'static Palette> {
    PALETTES.iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

pub fn pick(text: &str) -> &'static Palette {
    let bytes = crate::rng::digest(text, 0xC01A);
    let index = (bytes[0] as usize) % PALETTES.len();
    &PALETTES[index]
}

pub fn names() -> Vec<&'static str> {
    PALETTES.iter().map(|p| p.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklab_round_trips() {
        for &(r, g, b) in &[
            (0.1f32, 0.4, 0.9),
            (1.0, 1.0, 1.0),
            (0.0, 0.0, 0.0),
            (0.7, 0.2, 0.05),
        ] {
            let lab = linear_to_oklab(r, g, b);
            let (br, bg, bb) = oklab_to_linear(lab);
            assert!((br - r).abs() < 1e-4, "{br} vs {r}");
            assert!((bg - g).abs() < 1e-4);
            assert!((bb - b).abs() < 1e-4);
        }
    }

    #[test]
    fn every_palette_runs_dark_to_light() {
        for palette in PALETTES {
            let gradient = Gradient::build(palette);
            let dark = gradient.sample(0.0);
            let light = gradient.sample(1.0);
            let sum = |c: [u8; 3]| c[0] as u32 + c[1] as u32 + c[2] as u32;
            assert!(sum(dark) < 120, "{} starts too bright", palette.name);
            assert!(sum(light) > 600, "{} ends too dark", palette.name);
        }
    }

    #[test]
    fn palette_lookup_is_case_insensitive() {
        assert!(by_name("NEBULA").is_some());
        assert!(by_name("nope").is_none());
    }

    #[test]
    fn picking_is_stable() {
        assert_eq!(pick("Marie").name, pick("Marie").name);
    }
}
