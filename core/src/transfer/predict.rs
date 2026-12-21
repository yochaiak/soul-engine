use super::{ROWS, UNKNOWN};
pub(super) struct Basis {
    allowed: u128,
    pivots: [u128; ROWS],
    outputs: u128,
    pub rank: u8,
    pub valid: bool,
}
impl Basis {
    pub fn new(orders: u8) -> Self {
        let mut allowed = 1;
        for i in 1..ROWS {
            if orders & (1 << i.count_ones()) != 0 {
                allowed |= 1u128 << i
            }
        }
        Self {
            allowed,
            pivots: [0; ROWS],
            outputs: 0,
            rank: 0,
            valid: true,
        }
    }
    fn features(&self, x: u8) -> u128 {
        // All monomials whose variables are a subset of this input.
        let mut row = 1u128;
        let mut mask = x;
        while mask != 0 {
            row |= row << (1 << mask.trailing_zeros());
            mask &= mask - 1
        }
        row & self.allowed
    }
    fn reduce(&self, x: u8, mut y: u8) -> (u128, u8) {
        let mut row = self.features(x);
        while row != 0 {
            let p = row.trailing_zeros() as usize;
            let old = self.pivots[p];
            if old == 0 {
                break;
            }
            row ^= old;
            y ^= ((self.outputs >> p) & 1) as u8;
        }
        (row, y)
    }
    pub fn insert(&mut self, x: u8, y: u8) {
        if !self.valid {
            return;
        }
        let (row, z) = self.reduce(x, y);
        if row == 0 {
            self.valid = z == 0;
            return;
        }
        let p = row.trailing_zeros() as usize;
        self.pivots[p] = row;
        self.outputs |= (z as u128) << p;
        self.rank += 1;
    }
    pub fn predict(&self, x: u8) -> u8 {
        let (row, z) = self.reduce(x, 0);
        if row == 0 {
            z
        } else {
            UNKNOWN
        }
    }

    /// Construct an observation-only parity certificate on demand. The
    /// normal elimination path never allocates or updates provenance rows.
    pub(super) fn witness(&self, seen: u128, ones: u128, query: u8) -> Option<u128> {
        let mut pivots = [0u128; ROWS];
        let mut supports = [0u128; ROWS];
        let mut pending = seen;
        while pending != 0 {
            let input = pending.trailing_zeros() as u8;
            let bit = 1u128 << input;
            let mut row = self.features(input);
            let mut support = bit;
            pending &= pending - 1;
            while row != 0 {
                let pivot = row.trailing_zeros() as usize;
                if pivots[pivot] == 0 {
                    pivots[pivot] = row;
                    supports[pivot] = support;
                    break;
                }
                row ^= pivots[pivot];
                support ^= supports[pivot];
            }
            if row == 0 && (support & ones).count_ones() % 2 != 0 {
                return Some(support);
            }
        }

        let mut row = self.features(query);
        let mut support = 0u128;
        while row != 0 {
            let pivot = row.trailing_zeros() as usize;
            if pivots[pivot] == 0 {
                return None;
            }
            row ^= pivots[pivot];
            support ^= supports[pivot];
        }
        Some(support)
    }
}
