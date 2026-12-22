//! The world's random number generator (see Random numbers in docs/engine/randomness.md).
//!
//! SplitMix64, with unbiased mapping to each die's range by rejection. The
//! algorithm is fixed and written out here, rather than taken from a library
//! whose algorithm could change, so the same seed gives the same rolls on
//! every computer and every version of Charming (see Stable maths in
//! AGENTS.md). Its whole state is one number, stored in the world file.

/// Advances the state and gives the next random number.
pub fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Rolls one die with `sides` sides (at least 2), giving 1 to `sides`, each
/// equally likely.
pub fn roll_die(state: &mut u64, sides: u32) -> u32 {
    let n = u64::from(sides.max(2));
    // Numbers at or above `limit` would make low faces slightly more likely,
    // so they are rejected and another number is drawn.
    let limit = u64::MAX - (u64::MAX % n);
    loop {
        let v = next(state);
        if v < limit {
            return u32::try_from(v % n).unwrap_or(0) + 1;
        }
    }
}

/// Puts `items` in a random order, every order equally likely: Fisher-Yates,
/// from the last item to the first, each swapped with itself or one before it.
pub fn shuffle<T>(state: &mut u64, items: &mut [T]) {
    for last in (1..items.len()).rev() {
        let sides = u32::try_from(last + 1).unwrap_or(u32::MAX);
        let chosen = roll_die(state, sides) as usize - 1;
        items.swap(last, chosen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_algorithm_does_not_change() {
        // SplitMix64's published reference outputs for seed 0.
        let mut state = 0;
        assert_eq!(next(&mut state), 0xE220_A839_7B1D_CDAF);
        assert_eq!(next(&mut state), 0x6E78_9E6A_A1B9_65F4);
        // The faces these give, pinned so that a change to the mapping is
        // caught: it would change saved games and replays.
        let mut state = 0;
        let faces: Vec<u32> = (0..5).map(|_| roll_die(&mut state, 100)).collect();
        assert_eq!(faces, [36, 1, 80, 45, 48]);
    }

    #[test]
    fn a_shuffle_does_not_change() {
        // Pinned like the faces above: a change would change saved games and
        // replays.
        let mut state = 0;
        let mut items = [1, 2, 3, 4, 5, 6, 7, 8];
        shuffle(&mut state, &mut items);
        assert_eq!(items, [3, 6, 1, 4, 5, 7, 2, 8]);
    }

    #[test]
    fn a_shuffle_gives_every_order() {
        let mut seen = std::collections::BTreeMap::new();
        let mut state = 42;
        for _ in 0..6000 {
            let mut items = [1, 2, 3];
            shuffle(&mut state, &mut items);
            *seen.entry(items).or_insert(0u32) += 1;
        }
        assert_eq!(seen.len(), 6);
        for (order, count) in seen {
            // About 1000 each, as for the dice above.
            assert!(
                (850..1150).contains(&count),
                "{order:?} came up {count} times"
            );
        }
    }

    #[test]
    fn a_shuffle_of_nothing_or_one_draws_no_number() {
        let mut state = 7;
        shuffle(&mut state, &mut [0u8; 0]);
        shuffle(&mut state, &mut [1]);
        assert_eq!(state, 7);
    }

    #[test]
    fn rolls_cover_every_face_and_no_others() {
        let mut state = 42;
        let mut seen = [0u32; 7];
        for _ in 0..6000 {
            let face = roll_die(&mut state, 6) as usize;
            seen[face] += 1;
        }
        assert_eq!(seen[0], 0);
        for (face, count) in seen.iter().enumerate().skip(1) {
            // About 1000 each; this is far outside chance if the mapping is wrong.
            assert!(
                (850..1150).contains(count),
                "face {face} came up {count} times"
            );
        }
    }
}
