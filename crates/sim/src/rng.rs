//! Chance, as the world that owns the game rolls it. Guests learn the outcome.

/// SplitMix64: small, and good enough for loot.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rng(u64);

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);

        let mut mixed = self.0;

        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        mixed ^ (mixed >> 31)
    }

    /// `true` in `percent` of a hundred calls.
    pub fn percent(&mut self, percent: u32) -> bool {
        self.next() % 100 < u64::from(percent)
    }

    /// `true` in `per_mille` of a thousand calls.
    pub fn per_mille(&mut self, per_mille: u32) -> bool {
        self.next() % 1000 < u64::from(per_mille)
    }

    /// A whole number from `low` to `high`, both included.
    pub fn range(&mut self, low: u32, high: u32) -> u32 {
        low + (self.next() % (u64::from(high - low) + 1)) as u32
    }

    /// A number from `low` up to `high`.
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        const STEPS: u32 = 1 << 24;

        low + (high - low) * self.range(0, STEPS) as f32 / STEPS as f32
    }

    /// Back, not at all or on, each as likely.
    pub fn step(&mut self) -> f32 {
        self.range(0, 2) as f32 - 1.0
    }

    /// One of `items`, each as likely as the others.
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        let index = self.next().checked_rem(items.len() as u64)?;

        items.get(index as usize).copied()
    }
}
