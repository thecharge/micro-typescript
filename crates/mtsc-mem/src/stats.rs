//! Memory instrumentation (VM-SPEC §8, emulator §10.2.6).
//!
//! Lets a test assert "this loop allocates O(1) live memory" — the
//! machine-checkable form of the §8.3 claim.

/// A snapshot of memory occupancy for assertions and the emulator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemStats {
    /// Highest frame-arena bytes used since reset.
    pub arena_high_water: usize,
    /// Number of objects promoted to the long-lived heap (escape promotions).
    pub escape_promotions: u64,
    /// Current live entries in the handle table.
    pub handle_live: usize,
    /// Peak live entries in the handle table.
    pub handle_high_water: usize,
}

impl MemStats {
    pub fn record_promotion(&mut self) {
        self.escape_promotions += 1;
    }
}
