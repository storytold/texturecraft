//! Compact open-addressed hash table mapping 3D integer cell coordinates to cell indices

/// Sentinel stored in unoccupied table slots
const EMPTY_SLOT: u32 = u32::MAX;

/// Smallest table capacity (always a power of two)
const MIN_CAPACITY: usize = 16;

/// Large odd primes for spatial hashing (Teschner et al.)
const HASH_PRIME_X: u64 = 73_856_093;
const HASH_PRIME_Y: u64 = 19_349_663;
const HASH_PRIME_Z: u64 = 83_492_791;

/// Open-addressed map from `[i32; 3]` grid coordinates to dense `u32` cell indices
pub(crate) struct CellTable {
    keys: Vec<[i32; 3]>,
    values: Vec<u32>,
    mask: usize,
    len: usize,
}

impl CellTable {
    pub(crate) fn with_capacity(expected_entries: usize) -> CellTable {
        // Keep load factor at or below 50% for short linear probe chains
        let capacity = expected_entries.saturating_mul(2).next_power_of_two().max(MIN_CAPACITY);
        CellTable { keys: vec![[0; 3]; capacity], values: vec![EMPTY_SLOT; capacity], mask: capacity - 1, len: 0 }
    }

    pub(crate) fn get(&self, coord: [i32; 3]) -> Option<u32> {
        let mut slot = hash_cell(coord) & self.mask;
        loop {
            let value = self.values.get(slot).copied().unwrap_or(EMPTY_SLOT);
            if value == EMPTY_SLOT {
                return None;
            }

            if self.keys.get(slot).copied() == Some(coord) {
                return Some(value);
            }

            slot = (slot + 1) & self.mask;
        }
    }

    /// Look up `coord`, inserting `next_id` if absent; returns `(cell_id, inserted)`
    pub(crate) fn get_or_insert(&mut self, coord: [i32; 3], next_id: u32) -> (u32, bool) {
        if self.len.saturating_mul(2) >= self.values.len() {
            self.grow();
        }

        let mut slot = hash_cell(coord) & self.mask;
        loop {
            let value = self.values.get(slot).copied().unwrap_or(EMPTY_SLOT);
            if value == EMPTY_SLOT {
                if let (Some(key_slot), Some(val_slot)) = (self.keys.get_mut(slot), self.values.get_mut(slot)) {
                    *key_slot = coord;
                    *val_slot = next_id;
                    self.len += 1;
                }
                return (next_id, true);
            }

            if self.keys.get(slot).copied() == Some(coord) {
                return (value, false);
            }

            slot = (slot + 1) & self.mask;
        }
    }

    fn grow(&mut self) {
        let new_capacity = self.values.len().saturating_mul(2).max(MIN_CAPACITY);
        let new_mask = new_capacity - 1;
        let mut new_keys = vec![[0; 3]; new_capacity];
        let mut new_values = vec![EMPTY_SLOT; new_capacity];
        for (&key, &value) in self.keys.iter().zip(&self.values) {
            if value == EMPTY_SLOT {
                continue;
            }

            let mut slot = hash_cell(key) & new_mask;
            while new_values.get(slot).copied().unwrap_or(EMPTY_SLOT) != EMPTY_SLOT {
                slot = (slot + 1) & new_mask;
            }
            if let (Some(key_slot), Some(val_slot)) = (new_keys.get_mut(slot), new_values.get_mut(slot)) {
                *key_slot = key;
                *val_slot = value;
            }
        }
        self.keys = new_keys;
        self.values = new_values;
        self.mask = new_mask;
    }
}

#[inline]
fn hash_cell(coord: [i32; 3]) -> usize {
    let x = u64::from(coord[0] as u32);
    let y = u64::from(coord[1] as u32);
    let z = u64::from(coord[2] as u32);
    let mixed = x.wrapping_mul(HASH_PRIME_X) ^ y.wrapping_mul(HASH_PRIME_Y) ^ z.wrapping_mul(HASH_PRIME_Z);
    (mixed ^ (mixed >> 32)) as usize
}
