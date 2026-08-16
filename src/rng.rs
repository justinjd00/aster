#[derive(Clone)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    pub fn from_bytes(seed: [u8; 32]) -> Self {
        let mut s = [0u64; 4];
        for (slot, chunk) in s.iter_mut().zip(seed.chunks_exact(8)) {
            *slot = u64::from_le_bytes(chunk.try_into().unwrap());
        }
        if s.iter().all(|&v| v == 0) {
            s = [
                0x9E37_79B9_7F4A_7C15,
                0xBF58_476D_1CE4_E5B9,
                0x94D0_49BB_1331_11EB,
                0x2545_F491_4F6C_DD1D,
            ];
        }
        let mut rng = Self { s };
        for _ in 0..24 {
            rng.next_u64();
        }
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.unit() * (hi - lo)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

pub const DOMAIN: &str = "aster v1 seed";

pub fn digest(text: &str, stream: u64) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_derive_key(DOMAIN);
    hasher.update(text.as_bytes());
    hasher.update(b"\x00");
    hasher.update(&stream.to_le_bytes());
    let mut out = [0u8; 32];
    hasher.finalize_xof().fill(&mut out);
    out
}

pub fn from_text(text: &str, stream: u64) -> Rng {
    Rng::from_bytes(digest(text, stream))
}

pub fn fingerprint(text: &str) -> String {
    let bytes = digest(text, u64::MAX);
    let mut out = String::with_capacity(12);
    for byte in bytes.iter().take(6) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_text_gives_same_stream() {
        let a: Vec<u64> = (0..8).map(|_| from_text("Anna", 3).next_u64()).collect();
        let b: Vec<u64> = (0..8).map(|_| from_text("Anna", 3).next_u64()).collect();
        assert_eq!(a, b);
    }

    #[test]
    fn different_text_diverges() {
        assert_ne!(digest("Anna", 0), digest("Anno", 0));
        assert_ne!(digest("Anna", 0), digest("Anna", 1));
    }

    #[test]
    fn unit_stays_in_range() {
        let mut rng = from_text("range check", 0);
        for _ in 0..10_000 {
            let value = rng.unit();
            assert!((0.0..1.0).contains(&value));
        }
    }

    #[test]
    fn fingerprint_is_stable_and_short() {
        assert_eq!(fingerprint("Justin"), fingerprint("Justin"));
        assert_eq!(fingerprint("Justin").len(), 12);
    }
}
