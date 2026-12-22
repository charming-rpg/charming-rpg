//! Words for what is said to people, which more than one part of the engine
//! says.

/// A name's possessive: "Ovin Sallow's", but "Temple guards'", as a name
/// ending in `s` takes the apostrophe alone.
pub fn possessive(name: &str) -> String {
    if name.ends_with(['s', 'S']) {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}

/// A unit of the game's own, said for `n` of them: "1 watch", "2 watches",
/// "3 days", "2 cities", by English's rule for a word ending in s, x, z, ch
/// or sh, and for a consonant then y.
pub fn counted(n: u64, unit: &str) -> String {
    if n == 1 {
        return format!("{n} {unit}");
    }
    let lower = unit.to_lowercase();
    let consonant_then_y = lower.ends_with('y')
        && lower
            .chars()
            .rev()
            .nth(1)
            .is_some_and(|c| c.is_alphabetic() && !"aeiou".contains(c));
    let said = if ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|e| lower.ends_with(e))
    {
        format!("{unit}es")
    } else if consonant_then_y {
        format!("{}ies", &unit[..unit.len() - 1])
    } else {
        format!("{unit}s")
    };
    format!("{n} {said}")
}

/// An amount of Game Time in the game system's words, as `Game::time_amount`
/// says it: its unit and any larger units it declares, `most` of them, from
/// the largest which is not nought. With `adjacent`, only the unit just below
/// the largest is said besides it.
pub(crate) fn time_said(
    game: &charming_rpg_dsl::model::GameDefinition,
    amount: u64,
    adjacent: bool,
    most: usize,
) -> String {
    let units_of = counted;
    let Some(time) = game.system.time.as_ref() else {
        return units_of(amount, "unit");
    };
    // Each unit with how many of the smallest it holds, largest first
    let mut sizes = vec![(time.unit.as_str(), 1_u64)];
    for larger in &time.larger {
        let below = sizes.last().map_or(1, |(_, n)| *n);
        sizes.push((larger.name.as_str(), below.saturating_mul(larger.of)));
    }
    let mut left = amount;
    let mut said = Vec::new();
    for (name, size) in sizes.iter().rev() {
        let n = left / size;
        left %= size;
        if adjacent && !said.is_empty() && said.len() == 1 && n == 0 {
            // Only the unit just below the largest is said
            said.push(String::new());
        }
        if n > 0 && said.len() < most {
            said.push(units_of(n, name));
        }
    }
    if said.is_empty() {
        return units_of(0, &time.unit);
    }
    said.retain(|s| !s.is_empty());
    match said.pop() {
        Some(last) if !said.is_empty() => format!("{} and {last}", said.join(", ")),
        Some(last) => last,
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{counted, possessive};

    #[test]
    fn a_unit_is_made_plural_by_englishs_rule() {
        assert_eq!(counted(1, "watch"), "1 watch");
        assert_eq!(counted(2, "watch"), "2 watches");
        assert_eq!(counted(0, "round"), "0 rounds");
        assert_eq!(counted(3, "day"), "3 days");
        assert_eq!(counted(2, "bus"), "2 buses");
        assert_eq!(counted(2, "box"), "2 boxes");
        assert_eq!(counted(2, "wish"), "2 wishes");
        assert_eq!(counted(2, "century"), "2 centuries");
        assert_eq!(counted(2, "Turn"), "2 Turns");
    }

    #[test]
    fn a_name_ending_in_s_takes_the_apostrophe_alone() {
        assert_eq!(possessive("Ovin Sallow"), "Ovin Sallow's");
        assert_eq!(possessive("Temple guards"), "Temple guards'");
        assert_eq!(possessive("Temple guards 2"), "Temple guards 2's");
        assert_eq!(possessive("Cultists"), "Cultists'");
        assert_eq!(possessive("JESS"), "JESS'");
        assert_eq!(possessive(""), "'s");
    }
}
