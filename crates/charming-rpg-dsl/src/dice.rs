//! Dice notation (see Rolls as records in docs/dsl/rolls.md, Dice in docs/dsl/dice.md,
//! and Dice in docs/dsl/dice.md): one or more terms joined by `+`, each a number of one kind
//! of die, optionally keeping the highest or lowest, and exploding, e.g.
//! `1d100`, `2d20kh1`, `5d10!`, `1d8!!`, `4d[fate]`, `2d[ability] +
//! 1d[difficulty]`.

use serde::{Deserialize, Serialize};

/// Which dice of a term count towards its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    All,
    Highest(u32),
    Lowest(u32),
}

/// What kind of die a term throws: `NdM`, numbered 1 to M, or a die the game
/// declares, e.g. `d[fate]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sides {
    Numbered(u32),
    Named(String),
}

/// How a term's dice explode: `!` makes a new die, `!!` adds to the same
/// die. `at` is the threshold written after `>=`, if any; without it, the
/// die's highest face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Explode {
    pub compound: bool,
    pub at: Option<i64>,
}

/// A number of dice of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub count: u32,
    pub sides: Sides,
    pub keep: Keep,
    pub explode: Option<Explode>,
}

/// Dice notation: one or more terms, added together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice {
    pub terms: Vec<Term>,
}

/// One face of a declared die: a number, symbols, or both (see Dice in docs/dsl/dice.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Face {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
}

/// The most dice a roll's notation throws, before explosions.
pub const MOST_DICE: u32 = 100;
/// The most dice a roll throws, explosions included (see Exploding in
/// docs/engine/randomness.md).
pub const MOST_THROWN: usize = 1000;
/// The highest and lowest number a declared die's face may show.
pub const MOST_FACE: i64 = 1000;

const HELP: &str = "dice are written as NdM, e.g. 1d100 or 2d6, or Nd[name] for a declared die, e.g. 4d[fate], optionally keeping the highest or lowest, e.g. 2d20kh1, and exploding, e.g. 1d6! or 1d8!!, with terms joined by +";

fn number(s: &str) -> Option<u32> {
    (!s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn signed(s: &str) -> Option<i64> {
    let (negative, digits) = match s.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, s),
    };
    let n = i64::from(number(digits)?);
    Some(if negative { -n } else { n })
}

/// The digits at the start of `s`, and the rest.
fn digits(s: &str) -> (&str, &str) {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s.split_at(end)
}

impl Term {
    fn parse(text: &str, whole: &str) -> Result<Term, String> {
        let not_dice = || format!("`{whole}` is not dice notation; {HELP}");
        let Some(at) = text.find(['d', 'D']) else {
            return Err(match number(text) {
                Some(_) => format!(
                    "`{whole}` adds a number, {text}, to its dice; dice notation holds only dice, so add numbers in an expression, e.g. `this.total + {text}`"
                ),
                None => not_dice(),
            });
        };
        let count = number(&text[..at]).ok_or_else(not_dice)?;
        let rest = &text[at + 1..];
        let (sides, rest) = match rest.strip_prefix('[') {
            Some(named) => {
                let end = named.find(']').ok_or_else(not_dice)?;
                let name = named[..end].trim();
                if name.is_empty() {
                    return Err(not_dice());
                }
                (Sides::Named(name.to_string()), &named[end + 1..])
            }
            None => {
                let (sides, rest) = digits(rest);
                let sides = number(sides).ok_or_else(not_dice)?;
                if !(2..=1000).contains(&sides) {
                    return Err(format!(
                        "`{whole}`: a die has from 2 to 1000 sides, not {sides}"
                    ));
                }
                (Sides::Numbered(sides), rest)
            }
        };
        let rest = rest.to_lowercase();
        let mut rest = rest.as_str();
        let mut keep = Keep::All;
        if let Some(k) = rest.strip_prefix('k') {
            let (highest, k) = match (k.strip_prefix('h'), k.strip_prefix('l')) {
                (Some(k), _) => (true, k),
                (_, Some(k)) => (false, k),
                _ => return Err(not_dice()),
            };
            let (n, after) = digits(k);
            let n = number(n).ok_or_else(not_dice)?;
            if !(1..=count).contains(&n) {
                return Err(format!(
                    "`{whole}` keeps {n} of {count} dice; it can keep from 1 to {count}"
                ));
            }
            keep = if highest {
                Keep::Highest(n)
            } else {
                Keep::Lowest(n)
            };
            rest = after;
        }
        let mut explode = None;
        if let Some(e) = rest.strip_prefix('!') {
            let (compound, e) = match e.strip_prefix('!') {
                Some(e) => (true, e),
                None => (false, e),
            };
            let at = match e.strip_prefix(">=") {
                Some(n) => Some(signed(n).ok_or_else(not_dice)?),
                None if e.is_empty() => None,
                None => return Err(not_dice()),
            };
            explode = Some(Explode { compound, at });
            rest = "";
        }
        if !rest.is_empty() {
            return Err(not_dice());
        }
        Ok(Term {
            count,
            sides,
            keep,
            explode,
        })
    }

    /// Which of `faces` are kept, by number. When dice tie, the earlier die
    /// is kept.
    pub fn kept(&self, faces: &[i64]) -> Vec<bool> {
        let (k, highest) = match self.keep {
            Keep::All => return vec![true; faces.len()],
            Keep::Highest(k) => (k, true),
            Keep::Lowest(k) => (k, false),
        };
        let mut order: Vec<usize> = (0..faces.len()).collect();
        // A stable sort, so earlier dice come first among equal faces.
        if highest {
            order.sort_by(|a, b| faces[*b].cmp(&faces[*a]));
        } else {
            order.sort_by(|a, b| faces[*a].cmp(&faces[*b]));
        }
        let mut kept = vec![false; faces.len()];
        for i in order.into_iter().take(k as usize) {
            kept[i] = true;
        }
        kept
    }

    /// The face a die of this term shows when the generator gives `n`, from
    /// 1 to the number of faces.
    pub fn face(&self, n: u32, declared: &[Face]) -> Face {
        match &self.sides {
            Sides::Numbered(_) => Face {
                value: Some(i64::from(n)),
                symbols: Vec::new(),
            },
            Sides::Named(_) => declared
                .get(n.saturating_sub(1) as usize)
                .cloned()
                .unwrap_or(Face {
                    value: None,
                    symbols: Vec::new(),
                }),
        }
    }

    /// How many faces a die of this term has, given a declared die's faces.
    pub fn faces(&self, declared: &[Face]) -> u32 {
        match self.sides {
            Sides::Numbered(m) => m,
            Sides::Named(_) => u32::try_from(declared.len()).unwrap_or(u32::MAX),
        }
    }

    /// The number at or above which a die of this term explodes, if it
    /// does: the threshold written, or its highest face.
    pub fn threshold(&self, declared: &[Face]) -> Option<i64> {
        let e = self.explode?;
        e.at.or(match self.sides {
            Sides::Numbered(m) => Some(i64::from(m)),
            Sides::Named(_) => declared.iter().filter_map(|f| f.value).max(),
        })
    }
}

impl Dice {
    /// Parses dice notation. A roll throws from 1 to 100 dice before
    /// explosions; a term may throw none. Dice have from 2 to 1000 sides. A
    /// number to keep is from 1 to the number of dice. Which declared dice
    /// it names are checked by `check`.
    pub fn parse(text: &str) -> Result<Dice, String> {
        let trimmed = text.trim();
        let mut terms = Vec::new();
        for part in trimmed.split('+') {
            let part = part.trim();
            if part.is_empty() || part.starts_with('-') {
                return Err(format!("`{trimmed}` is not dice notation; {HELP}"));
            }
            terms.push(Term::parse(part, trimmed)?);
        }
        // Summed wide, so terms of up to u32::MAX dice each cannot wrap.
        let count: u64 = terms.iter().map(|t| u64::from(t.count)).sum();
        if !(1..=u64::from(MOST_DICE)).contains(&count) {
            return Err(format!(
                "`{trimmed}` rolls {count} dice; from 1 to {MOST_DICE} dice can be rolled"
            ));
        }
        Ok(Dice { terms })
    }

    /// Checks the dice it names against the game's: `faces_of` gives a
    /// declared die's faces. Keeping and exploding need numbers, and a die
    /// which explodes must be able to stop.
    pub fn check<'a>(&self, faces_of: impl Fn(&str) -> Option<&'a [Face]>) -> Result<(), String> {
        for t in &self.terms {
            let declared: &[Face] = match &t.sides {
                Sides::Numbered(_) => &[],
                Sides::Named(name) => faces_of(name).ok_or_else(|| {
                    format!("there is no die called `{name}`; declare it with `die \"{name}\" {{ faces = [...] }}`")
                })?,
            };
            let numbered =
                matches!(t.sides, Sides::Numbered(_)) || declared.iter().any(|f| f.value.is_some());
            if !numbered && (t.keep != Keep::All || t.explode.is_some()) {
                return Err(format!(
                    "`{t}` keeps or explodes dice whose faces have no numbers; only dice with numbers can be kept by number, or explode"
                ));
            }
            if let Some(at) = t.threshold(declared) {
                let never_stops = match t.sides {
                    Sides::Numbered(_) => at <= 1,
                    Sides::Named(_) => declared.iter().all(|f| f.value.is_some_and(|v| v >= at)),
                };
                if never_stops {
                    return Err(format!(
                        "`{t}` explodes on every face, so it would never stop; explode at a higher number"
                    ));
                }
            }
        }
        Ok(())
    }

    /// What it rolls on average, in thousandths, rounded half away from
    /// zero, if each term is summed whole, with no dice kept or exploding:
    /// `faces_of` gives a declared die's numbers. A face with no number
    /// counts 0. None if a term keeps or explodes, or names no die.
    pub fn mean_thousandths(&self, faces_of: impl Fn(&str) -> Option<Vec<i64>>) -> Option<i64> {
        let mut sum: i128 = 0;
        for t in &self.terms {
            if t.keep != Keep::All || t.explode.is_some() {
                return None;
            }
            let (total, sides): (i128, i128) = match &t.sides {
                Sides::Numbered(m) => {
                    let m = i128::from(*m);
                    (m * (m + 1) / 2, m)
                }
                Sides::Named(name) => {
                    let faces = faces_of(name)?;
                    let n = i128::try_from(faces.len()).ok()?;
                    (faces.iter().map(|f| i128::from(*f)).sum(), n)
                }
            };
            if sides == 0 {
                return None;
            }
            // count × total / sides, in thousandths, half away from zero
            let scaled = i128::from(t.count) * total * 1000;
            let half = sides / 2;
            let term = if scaled >= 0 {
                (scaled + half) / sides
            } else {
                (scaled - half) / sides
            };
            sum = sum.checked_add(term)?;
        }
        i64::try_from(sum).ok()
    }

    /// How many dice it throws, before explosions.
    pub fn count(&self) -> u32 {
        self.terms
            .iter()
            .fold(0, |sum: u32, t| sum.saturating_add(t.count))
    }
}

impl std::fmt::Display for Term {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.sides {
            Sides::Numbered(m) => write!(f, "{}d{m}", self.count)?,
            Sides::Named(name) => write!(f, "{}d[{name}]", self.count)?,
        }
        match self.keep {
            Keep::All => {}
            Keep::Highest(k) => write!(f, "kh{k}")?,
            Keep::Lowest(k) => write!(f, "kl{k}")?,
        }
        if let Some(e) = self.explode {
            f.write_str(if e.compound { "!!" } else { "!" })?;
            if let Some(at) = e.at {
                write!(f, ">={at}")?;
            }
        }
        Ok(())
    }
}

impl std::fmt::Display for Dice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, t) in self.terms.iter().enumerate() {
            if i > 0 {
                f.write_str(" + ")?;
            }
            write!(f, "{t}")?;
        }
        Ok(())
    }
}

/// Dice added to a roll by a roll modifier, which may be subtracted, e.g.
/// `1d4` or `-1d10`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addition {
    pub dice: Dice,
    pub negative: bool,
}

impl Addition {
    pub fn parse(text: &str) -> Result<Addition, String> {
        let trimmed = text.trim();
        let (negative, rest) = match trimmed.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
        };
        Ok(Addition {
            dice: Dice::parse(rest)?,
            negative,
        })
    }
}

impl std::fmt::Display for Addition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", if self.negative { "-" } else { "" }, self.dice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Term {
        let mut d = Dice::parse(text).unwrap();
        assert_eq!(d.terms.len(), 1, "{text}");
        d.terms.remove(0)
    }

    #[test]
    fn a_mean_is_exact_and_only_of_dice_summed_whole() {
        let none = |_: &str| None;
        let mean = |text: &str| Dice::parse(text).unwrap().mean_thousandths(none);
        assert_eq!(mean("1d4"), Some(2500));
        assert_eq!(mean("2d6"), Some(7000));
        assert_eq!(mean("1d6 + 1d4"), Some(6000));
        assert_eq!(mean("1d3"), Some(2000));
        assert_eq!(mean("2d20kh1"), None);
        assert_eq!(mean("1d6!"), None);
        let thirds = |_: &str| Some(vec![0, 1, 1]);
        let named = Dice::parse("1d[few]").unwrap();
        // 2/3, half away from zero
        assert_eq!(named.mean_thousandths(thirds), Some(667));
    }

    /// A die's sides said as the GM reads them, with no plural of one.
    #[test]
    fn a_die_with_too_few_sides_is_said_in_plain_words() {
        assert_eq!(
            Dice::parse("1d1").unwrap_err(),
            "`1d1`: a die has from 2 to 1000 sides, not 1"
        );
    }

    #[test]
    fn parses_dice_notation() {
        assert_eq!(
            one("1d100"),
            Term {
                count: 1,
                sides: Sides::Numbered(100),
                keep: Keep::All,
                explode: None,
            }
        );
        assert_eq!(one(" 2D6 ").sides, Sides::Numbered(6));
        assert_eq!(Dice::parse("3d6").unwrap().to_string(), "3d6");
        assert_eq!(one("2d20kh1").keep, Keep::Highest(1));
        assert_eq!(Dice::parse("2d100KL1").unwrap().to_string(), "2d100kl1");
        assert_eq!(one("4d6kh3").keep, Keep::Highest(3));
    }

    #[test]
    fn rejects_bad_dice() {
        for bad in [
            "d6",
            "2d",
            "2x6",
            "1d100+2",
            "0d6",
            "101d6",
            "1d1",
            "1d1001",
            "-1d6",
            "1.5d6",
            "2d20kh0",
            "2d20kh3",
            "2d20k1",
            "2d20kx1",
            "2d20kh",
            "1d6 +",
            "+1d6",
            "1d6 - 1d4",
            "1d[]",
            "1d[fate",
            "1d6!x",
            "1d6!>=",
            "1d6!kh1",
            "60d6 + 41d6",
            "0d6 + 0d[fate]",
            // A sum which would wrap round to 1 in a u32.
            "4294967295d6 + 2d6",
        ] {
            assert!(Dice::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_number_is_explained() {
        let e = Dice::parse("1d8 + 3").unwrap_err();
        assert!(e.contains("this.total + 3"), "{e}");
    }

    #[test]
    fn parses_terms_declared_dice_and_explosions() {
        let d = Dice::parse("2d[ability] + 0d[proficiency] + 1d[Difficulty]").unwrap();
        assert_eq!(d.terms.len(), 3);
        assert_eq!(d.terms[0].sides, Sides::Named("ability".into()));
        // A die's name is kept as written.
        assert_eq!(d.terms[2].sides, Sides::Named("Difficulty".into()));
        assert_eq!(d.count(), 3);
        assert_eq!(
            d.to_string(),
            "2d[ability] + 0d[proficiency] + 1d[Difficulty]"
        );
        assert_eq!(
            one("5d10!").explode,
            Some(Explode {
                compound: false,
                at: None
            })
        );
        assert_eq!(
            one("1d8!!").explode,
            Some(Explode {
                compound: true,
                at: None
            })
        );
        let t = one("6d10kh3!>=8");
        assert_eq!(t.keep, Keep::Highest(3));
        assert_eq!(t.explode.map(|e| e.at), Some(Some(8)));
        assert_eq!(t.to_string(), "6d10kh3!>=8");
        assert_eq!(one("4d[fate]").to_string(), "4d[fate]");
    }

    #[test]
    fn keeps_highest_or_lowest_with_ties_to_the_earlier_die() {
        let highest = one("3d6kh2");
        assert_eq!(highest.kept(&[2, 5, 5]), [false, true, true]);
        let lowest = one("2d100kl1");
        assert_eq!(lowest.kept(&[61, 23]), [false, true]);
        assert_eq!(lowest.kept(&[40, 40]), [true, false]);
        assert_eq!(one("2d6").kept(&[1, 2]), [true, true]);
    }

    #[test]
    fn checks_declared_dice() {
        let fate = [-1, -1, 0, 0, 1, 1].map(|v| Face {
            value: Some(v),
            symbols: vec![],
        });
        let blank = [
            Face {
                value: None,
                symbols: vec![],
            },
            Face {
                value: None,
                symbols: vec!["success".into()],
            },
        ];
        let faces_of = |name: &str| match name {
            "fate" => Some(&fate[..]),
            "ability" => Some(&blank[..]),
            _ => None,
        };
        assert!(Dice::parse("4d[fate]").unwrap().check(faces_of).is_ok());
        assert!(Dice::parse("4d[fate]kh2!").unwrap().check(faces_of).is_ok());
        assert!(Dice::parse("2d[ability]").unwrap().check(faces_of).is_ok());
        let e = Dice::parse("1d[luck]")
            .unwrap()
            .check(faces_of)
            .unwrap_err();
        assert!(e.contains("no die called `luck`"), "{e}");
        let e = Dice::parse("2d[ability]kh1")
            .unwrap()
            .check(faces_of)
            .unwrap_err();
        assert!(e.contains("no numbers"), "{e}");
        assert!(
            Dice::parse("1d[ability]!")
                .unwrap()
                .check(faces_of)
                .is_err()
        );
        // Every face at the threshold: it would never stop.
        assert!(Dice::parse("1d6!>=1").unwrap().check(faces_of).is_err());
        assert!(
            Dice::parse("1d[fate]!>=-1")
                .unwrap()
                .check(faces_of)
                .is_err()
        );
        assert!(Dice::parse("1d6!>=2").unwrap().check(faces_of).is_ok());
    }

    #[test]
    fn thresholds() {
        assert_eq!(one("1d6!").threshold(&[]), Some(6));
        assert_eq!(one("1d10!>=8").threshold(&[]), Some(8));
        assert_eq!(one("1d6").threshold(&[]), None);
    }

    #[test]
    fn additions_may_be_negative() {
        let a = Addition::parse("-1d20").unwrap();
        assert!(a.negative);
        assert_eq!(a.to_string(), "-1d20");
        assert!(!Addition::parse("+1d4").unwrap().negative);
        assert!(Addition::parse("--1d4").is_err());
        assert_eq!(
            Addition::parse("-1d[setback] + 1d6").unwrap().to_string(),
            "-1d[setback] + 1d6"
        );
    }
}
