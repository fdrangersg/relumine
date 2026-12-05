//! FNV-1a 64-bit hasher for state hashes.
//!
//! `std`'s default hasher is not guaranteed stable across Rust releases, and
//! replay baselines must survive toolchain upgrades.

pub(crate) struct StateHasher(u64);

impl StateHasher {
    pub(crate) const fn new() -> StateHasher {
        StateHasher(0xCBF2_9CE4_8422_2325)
    }

    pub(crate) fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    pub(crate) fn u8(&mut self, value: u8) {
        self.bytes(&[value]);
    }

    pub(crate) fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    pub(crate) fn i32(&mut self, value: i32) {
        self.bytes(&value.to_le_bytes());
    }

    pub(crate) fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    pub(crate) const fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_fnv1a_reference_values() {
        assert_eq!(StateHasher::new().finish(), 0xCBF2_9CE4_8422_2325);

        let mut hasher = StateHasher::new();
        hasher.bytes(b"a");
        assert_eq!(hasher.finish(), 0xAF63_DC4C_8601_EC8C);

        let mut hasher = StateHasher::new();
        hasher.bytes(b"foobar");
        assert_eq!(hasher.finish(), 0x8594_4171_F739_67E8);
    }
}
