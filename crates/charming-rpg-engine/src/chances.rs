//! The chances of dice, worked out exactly by counting (see The dice pool
//! builder in MVP44.md): how many ways each result can come up, in whole
//! numbers, never floating point.
//!
//! A result is a total and how many of each symbol the kept dice show. The
//! chance of one is its ways over every way the dice can fall. Each term is
//! counted by the quickest way which is exact for it:
//!
//! * dice which show 1 to M with no symbols, added a die at a time by a
//!   running sum, as de Moivre counted the sum of uniform dice
//! * other dice with no symbols, exploding ones among them, by the
//!   recurrence for a power of a polynomial (J. C. P. Miller's), in about
//!   as many steps as the totals times the faces
//! * dice with symbols, by joining results, the same die's by doubling
//! * keeping the highest or lowest, by going through the numbers from the
//!   first kept, choosing how many dice show each, as Icepool does (Liu,
//!   AIIDE 2022)
//!
//! A die is followed to 10 explosions (fewer when the roll has more than 90
//! dice, so it never throws more than the engine's 1000), and what lies
//! beyond is counted apart, as `beyond`. Counting takes at most
//! `MOST_STEPS` steps. Beyond that, totals are counted in bins: each face
//! counted as the bin below its number and then the bin above, so a chance
//! is a range which holds the truth. Beyond even that, it says so, and gives
//! no number, rather than a guess.

use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::dice::{Addition, Dice, Face, Keep, MOST_THROWN, Sides, Term};
use charming_rpg_dsl::model::GameDefinition;
use num_bigint::{BigInt, BigUint};
use num_integer::Integer;
use num_traits::{CheckedSub, One, Zero};
use serde::Serialize;

use crate::timeline::RollRecord;

/// Dice with symbols with at most this many results are added one at a
/// time, and others by doubling.
const ONE_AT_A_TIME: usize = 64;
/// The most explosions a die is followed to.
pub const MOST_EXPLOSIONS: u32 = 10;
/// The most steps counting takes: one is a pair of results combined, or a
/// running sum moved on by one.
pub const MOST_STEPS: u64 = 10_000_000;

/// One result of the dice: their total, and how many of each symbol the
/// kept dice show, in the order of `Chances::symbols`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fall {
    pub total: i64,
    pub symbols: Vec<u32>,
}

/// Why dice could not be counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uncountable {
    /// The notation is wrong, or names a die the game has not.
    Notation(String),
    /// A term keeps the highest or lowest, and explodes.
    KeepsAndExplodes(String),
    /// Counting would take more than `MOST_STEPS` steps, even in bins.
    TooMany(String),
}

impl std::fmt::Display for Uncountable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Uncountable::Notation(e) => f.write_str(e),
            Uncountable::KeepsAndExplodes(t) => write!(
                f,
                "`{t}` keeps the highest or lowest and explodes, which is not counted yet; no chance is given rather than a guess"
            ),
            Uncountable::TooMany(d) => write!(
                f,
                "`{d}` has too many results to count, more than {MOST_STEPS} steps even in bins; no chance is given rather than a guess. Fewer dice, or fewer sides, can be counted"
            ),
        }
    }
}

/// An exact fraction, e.g. an average, which may be negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fraction {
    pub numerator: BigInt,
    pub denominator: BigUint,
}

impl Fraction {
    fn new(numerator: BigInt, denominator: BigUint) -> Fraction {
        let d = BigInt::from(denominator);
        let g = numerator.gcd(&d);
        let (n, d) = if g.is_zero() {
            (numerator, d)
        } else {
            (numerator / &g, d / g)
        };
        Fraction {
            numerator: n,
            denominator: d.magnitude().clone(),
        }
    }

    fn zero() -> Fraction {
        Fraction::new(BigInt::zero(), BigUint::one())
    }

    fn plus(&self, other: &Fraction) -> Fraction {
        let n = &self.numerator * BigInt::from(other.denominator.clone())
            + &other.numerator * BigInt::from(self.denominator.clone());
        Fraction::new(n, &self.denominator * &other.denominator)
    }

    fn negated(&self) -> Fraction {
        Fraction {
            numerator: -self.numerator.clone(),
            denominator: self.denominator.clone(),
        }
    }

    /// Shown to `places` decimal places, rounded half away from zero, e.g.
    /// 13.83 for 553/40.
    pub fn shown(&self, places: u32) -> String {
        decimal(
            &self.numerator,
            &self.denominator,
            places,
            Rounding::Nearest,
        )
    }
}

/// How a chance is rounded to be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// Half away from zero.
    Nearest,
    /// Towards zero, for the low end of a range.
    Down,
    /// Away from zero, for the high end of a range.
    Up,
}

/// `n / d` to `places` decimal places.
fn decimal(n: &BigInt, d: &BigUint, places: u32, rounding: Rounding) -> String {
    let scale = BigUint::from(10u32).pow(places);
    let negative = n.sign() == num_bigint::Sign::Minus;
    let scaled = n.magnitude() * &scale;
    let (mut q, r) = scaled.div_rem(d);
    let up = match rounding {
        Rounding::Nearest => &r * 2u32 >= *d,
        Rounding::Down => false,
        Rounding::Up => !r.is_zero(),
    };
    if up {
        q += 1u32;
    }
    let (whole, part) = q.div_rem(&scale);
    let sign = if negative && !q.is_zero() { "-" } else { "" };
    if places == 0 {
        return format!("{sign}{whole}");
    }
    let part = part.to_string();
    let zeros = "0".repeat((places as usize).saturating_sub(part.len()));
    format!("{sign}{whole}.{zeros}{part}")
}

type Falls = BTreeMap<Fall, BigUint>;

/// Ways of each fall, out of `ways`.
#[derive(Debug, Clone)]
struct Counted {
    ways: BigUint,
    falls: Falls,
}

/// No dice: one way, a total of 0.
fn nothing(symbols: usize) -> Falls {
    BTreeMap::from([(
        Fall {
            total: 0,
            symbols: vec![0; symbols],
        },
        BigUint::one(),
    )])
}

/// Counts steps, and stops at `MOST_STEPS`.
struct Steps {
    taken: u64,
}

/// Counting went past `MOST_STEPS`.
struct Over;

impl Steps {
    fn take(&mut self, n: usize) -> Result<(), Over> {
        self.taken = self.taken.saturating_add(n as u64);
        if self.taken > MOST_STEPS {
            return Err(Over);
        }
        Ok(())
    }
}

fn add(a: &Fall, b: &Fall) -> Fall {
    Fall {
        total: a.total.saturating_add(b.total),
        symbols: a
            .symbols
            .iter()
            .zip(&b.symbols)
            .map(|(x, y)| x.saturating_add(*y))
            .collect(),
    }
}

/// Every fall of `a` with every fall of `b`, their ways multiplied.
fn combine(a: &Falls, b: &Falls, steps: &mut Steps) -> Result<Falls, Over> {
    steps.take(a.len().saturating_mul(b.len()))?;
    let mut out: Falls = BTreeMap::new();
    for (fa, wa) in a {
        for (fb, wb) in b {
            *out.entry(add(fa, fb)).or_default() += wa * wb;
        }
    }
    Ok(out)
}

/// `n` of the same falls joined, by doubling: 2, 4, 8 ... and those
/// needed of them.
fn power(base: &Falls, n: u32, symbols: usize, steps: &mut Steps) -> Result<Falls, Over> {
    let mut out = nothing(symbols);
    let mut doubled = base.clone();
    let mut n = n;
    while n > 0 {
        if n & 1 == 1 {
            out = combine(&out, &doubled, steps)?;
        }
        n >>= 1;
        if n > 0 {
            doubled = combine(&doubled, &doubled, steps)?;
        }
    }
    Ok(out)
}

/// Totals with no symbols, as ways of each total from `least` up.
struct Dense {
    least: i64,
    ways: Vec<BigUint>,
}

impl Dense {
    /// Of falls which show no symbols.
    fn of(falls: &Falls) -> Option<Dense> {
        if falls.keys().any(|f| f.symbols.iter().any(|s| *s > 0)) {
            return None;
        }
        let least = falls.keys().map(|f| f.total).min()?;
        let most = falls.keys().map(|f| f.total).max()?;
        let len = usize::try_from(most.checked_sub(least)?)
            .ok()?
            .checked_add(1)?;
        let mut ways = vec![BigUint::zero(); len];
        for (f, w) in falls {
            let at = usize::try_from(f.total - least).ok()?;
            ways[at] += w;
        }
        Some(Dense { least, ways })
    }

    fn falls(self, symbols: usize) -> Falls {
        (self.least..)
            .zip(self.ways)
            .filter(|(_, w)| !w.is_zero())
            .map(|(total, w)| {
                let fall = Fall {
                    total,
                    symbols: vec![0; symbols],
                };
                (fall, w)
            })
            .collect()
    }

    /// Whether every total from the least to the most comes up one way, as
    /// a die showing 1 to M does.
    fn uniform(&self) -> bool {
        self.ways.iter().all(BigUint::is_one)
    }

    /// `n` dice, each one way for each of `self.ways.len()` totals in a
    /// row: each die moves a running sum of that many totals along.
    fn uniform_power(&self, n: u32, steps: &mut Steps) -> Result<Dense, Over> {
        let m = self.ways.len();
        let mut ways = vec![BigUint::one()];
        for _ in 0..n {
            let len = ways.len() + m - 1;
            steps.take(len)?;
            let mut next = Vec::with_capacity(len);
            let mut running = BigUint::zero();
            for t in 0..len {
                if let Some(w) = ways.get(t) {
                    running += w;
                }
                if t >= m {
                    running -= &ways[t - m];
                }
                next.push(running.clone());
            }
            ways = next;
        }
        Ok(Dense {
            least: self.least.saturating_mul(i64::from(n)),
            ways,
        })
    }

    /// `n` of these dice, by the recurrence for a power of a polynomial:
    /// with p the ways of one die and q of n, each from its least,
    /// k p0 q_k = sum over j from 1 of ((n + 1) j - k) p_j q_(k-j). The sum
    /// is a whole multiple of k p0, as every q_k is a whole number.
    fn power(&self, n: u32, steps: &mut Steps) -> Result<Dense, Over> {
        let p: Vec<BigInt> = self.ways.iter().cloned().map(BigInt::from).collect();
        let d = p.len() - 1;
        let len = d * n as usize + 1;
        let p0 = &p[0];
        let mut q: Vec<BigInt> = Vec::with_capacity(len);
        q.push(p0.pow(n));
        let n1 = i64::from(n) + 1;
        // Only the numbers a die shows count in the sum.
        let shows: Vec<usize> = (1..=d).filter(|j| !p[*j].is_zero()).collect();
        for k in 1..len {
            let mut sum = BigInt::zero();
            let mut taken = 0;
            for &j in shows.iter().take_while(|j| **j <= k) {
                taken += 1;
                let factor = n1 * j as i64 - k as i64;
                if factor == 0 {
                    continue;
                }
                sum += &p[j] * &q[k - j] * factor;
            }
            steps.take(taken.max(1))?;
            q.push(sum / (p0 * k as i64));
        }
        Ok(Dense {
            least: self.least.saturating_mul(i64::from(n)),
            ways: q
                .into_iter()
                .map(|w| w.to_biguint().unwrap_or_default())
                .collect(),
        })
    }
}

/// How each face's number is counted: as it is, or in bins of `width`, as
/// the bin below or the bin above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Count {
    Exact,
    Down(i64),
    Up(i64),
}

impl Count {
    fn number(self, n: i64) -> i64 {
        match self {
            Count::Exact => n,
            Count::Down(w) => n.div_euclid(w),
            Count::Up(w) => -(-n).div_euclid(w),
        }
    }
}

/// A pool of parts as it is written: "2d6 + 1d4", or "-1d4".
fn written_notation(parts: &[Part]) -> String {
    let written = parts
        .iter()
        .enumerate()
        .map(|(i, p)| match (i, p.negative) {
            (_, true) => format!("- {}", p.dice),
            (0, false) => p.dice.to_string(),
            (_, false) => format!("+ {}", p.dice),
        })
        .collect::<Vec<_>>()
        .join(" ")
        .trim_start_matches("- ")
        .to_string();
    match parts.first() {
        Some(p) if p.negative => format!("-{written}"),
        _ => written,
    }
}

/// Each fall's total taken to the bin's width.
fn scale_falls(falls: Falls, width: i64) -> Falls {
    if width == 1 {
        return falls;
    }
    falls
        .into_iter()
        .map(|(f, w)| {
            (
                Fall {
                    total: f.total.saturating_mul(width),
                    symbols: f.symbols,
                },
                w,
            )
        })
        .collect()
}

/// What the terms of a pool give, whatever is counted: the least and most it
/// can total, its average if it can be worked out exactly, and the lowest
/// number which makes a die explode.
struct Bounds {
    least: i64,
    most: i64,
    exact_average: Option<Fraction>,
    lowest_exploding: Option<i64>,
}

impl Bounds {
    fn of(plans: &[Plan]) -> Bounds {
        // For each term which explodes, its lowest exploding number, less
        // for one which subtracts, as a die going beyond has shown it each
        // time it was followed.
        let mut lowest_exploding: Option<i64> = None;
        let mut exact_average = Some(Fraction::zero());
        let (mut least, mut most) = (0i64, 0i64);
        for p in plans {
            let numbers = p.falls.iter().map(|f| f.total);
            let (lo, hi) = (
                numbers.clone().min().unwrap_or(0),
                numbers.max().unwrap_or(0),
            );
            let shown = match p.term.keep {
                Keep::All => p.term.count,
                Keep::Highest(k) | Keep::Lowest(k) => k,
            };
            let (lo, hi) = (
                lo.saturating_mul(i64::from(shown)),
                hi.saturating_mul(i64::from(shown)),
            );
            let (lo, hi) = if p.negative { (-hi, -lo) } else { (lo, hi) };
            least = least.saturating_add(lo);
            most = most.saturating_add(hi);
            let Some(threshold) = p.term.threshold(p.declared) else {
                if p.term.keep != Keep::All {
                    // Worked out from what is counted.
                    exact_average = None;
                    continue;
                }
                let sum: i64 = p.falls.iter().map(|f| f.total).sum();
                let one = Fraction::new(
                    BigInt::from(sum) * i64::from(p.term.count),
                    BigUint::from(p.falls.len()),
                );
                let one = if p.negative { one.negated() } else { one };
                exact_average = exact_average.map(|a| a.plus(&one));
                continue;
            };
            // Each die's average is its faces' sum over the faces which
            // stop it, sum / (sides - exploding), as an exploding face
            // throws again.
            let explodes = exploding(p.term, p.declared, &p.falls, threshold);
            let sum: i64 = p.falls.iter().map(|f| f.total).sum();
            let stopping = explodes.iter().filter(|e| !**e).count();
            let one = Fraction::new(
                BigInt::from(sum) * i64::from(p.term.count),
                BigUint::from(stopping),
            );
            let one = if p.negative { one.negated() } else { one };
            exact_average = exact_average.map(|a| a.plus(&one));
            let lowest = p
                .falls
                .iter()
                .zip(&explodes)
                .filter(|(_, e)| **e)
                .map(|(f, _)| f.total)
                .min()
                .unwrap_or(threshold);
            // A die which subtracts goes down as it explodes.
            let lowest = if p.negative { -lowest } else { lowest };
            lowest_exploding = Some(lowest_exploding.map_or(lowest, |b| b.min(lowest)));
        }
        Bounds {
            least,
            most,
            exact_average,
            lowest_exploding,
        }
    }
}

/// The falls of one die: a face's number, 0 if it has none, and its
/// symbols, one way each.
fn faces(term: &Term, declared: &[Face], symbols: &[String]) -> Vec<Fall> {
    match term.sides {
        Sides::Numbered(m) => (1..=m)
            .map(|v| Fall {
                total: i64::from(v),
                symbols: vec![0; symbols.len()],
            })
            .collect(),
        Sides::Named(_) => declared
            .iter()
            .map(|f| {
                let mut counts = vec![0u32; symbols.len()];
                for s in &f.symbols {
                    if let Some(i) = symbols.iter().position(|x| x == s) {
                        counts[i] = counts[i].saturating_add(1);
                    }
                }
                Fall {
                    total: f.value.unwrap_or(0),
                    symbols: counts,
                }
            })
            .collect(),
    }
}

/// Which faces explode: those with a number at or above `threshold`.
fn exploding(term: &Term, declared: &[Face], falls: &[Fall], threshold: i64) -> Vec<bool> {
    match term.sides {
        Sides::Numbered(_) => falls.iter().map(|f| f.total >= threshold).collect(),
        Sides::Named(_) => declared
            .iter()
            .map(|f| f.value.is_some_and(|v| v >= threshold))
            .collect(),
    }
}

/// One die of `term`, with its explosions to `explosions`. A face which
/// explodes adds another throw, to the same die or a new one alike, as no
/// die of an exploding term is kept or dropped (see `KeepsAndExplodes`).
/// A way which ends after `k` throws of `explosions + 1` counts
/// `sides^(explosions + 1 - k)` ways, so every way has the same weight.
/// Whether a face explodes is by its own number; what it adds is counted
/// by `count`.
fn one_die(
    term: &Term,
    declared: &[Face],
    falls: &[Fall],
    explosions: u32,
    count: Count,
    steps: &mut Steps,
) -> Result<Counted, Over> {
    let symbols = falls.first().map_or(0, |f| f.symbols.len());
    let sides = BigUint::from(falls.len());
    let counted: Vec<Fall> = falls
        .iter()
        .map(|f| Fall {
            total: count.number(f.total),
            symbols: f.symbols.clone(),
        })
        .collect();
    let Some(threshold) = term.threshold(declared) else {
        let mut out: Falls = BTreeMap::new();
        for f in counted {
            *out.entry(f).or_default() += 1u32;
        }
        return Ok(Counted {
            ways: sides,
            falls: out,
        });
    };
    let explodes = exploding(term, declared, falls, threshold);
    let throws = explosions + 1;
    let mut out: Falls = BTreeMap::new();
    let mut going = nothing(symbols);
    for k in 1..=throws {
        steps.take(going.len().saturating_mul(falls.len()))?;
        let weight = sides.pow(throws - k);
        let mut next: Falls = BTreeMap::new();
        for (fall, ways) in &going {
            for (face, explodes) in counted.iter().zip(&explodes) {
                let sum = add(fall, face);
                if *explodes {
                    *next.entry(sum).or_default() += ways;
                } else {
                    *out.entry(sum).or_default() += ways * &weight;
                }
            }
        }
        going = next;
    }
    // What still explodes after the last throw is beyond the limit, and
    // left out: its ways are those `ways` holds and no fall does.
    Ok(Counted {
        ways: sides.pow(throws),
        falls: out,
    })
}

/// `count` dice, each with `die`'s falls, by the quickest way exact for
/// them.
fn many(die: &Counted, count: u32, symbols: usize, steps: &mut Steps) -> Result<Falls, Over> {
    let falls = match Dense::of(&die.falls) {
        Some(dense) if dense.uniform() => dense.uniform_power(count, steps)?.falls(symbols),
        Some(dense) => dense.power(count, steps)?.falls(symbols),
        // A die of few faces, added one at a time, which takes the final
        // results times its faces for each die; doubling joins the half
        // results with themselves, which is more when they are many.
        None if die.falls.len() <= ONE_AT_A_TIME => {
            let mut out = nothing(symbols);
            for _ in 0..count {
                out = combine(&out, &die.falls, steps)?;
            }
            out
        }
        None => power(&die.falls, count, symbols, steps)?,
    };
    Ok(falls)
}

/// `n` choose `k`.
fn choose(n: u32, k: u32) -> BigUint {
    let mut c = BigUint::one();
    for i in 0..k {
        c = c * (n - i) / (i + 1);
    }
    c
}

/// The highest or lowest `keep` of `count` dice, each with `falls`. Dice are
/// alike, so which of two dice showing the same number is kept changes no
/// chance: counting goes through the numbers from the first kept, choosing
/// how many dice show each, and keeping as many of them as there is room
/// for.
fn kept(
    falls: &[Fall],
    count: u32,
    keep: u32,
    highest: bool,
    steps: &mut Steps,
) -> Result<Falls, Over> {
    let symbols = falls.first().map_or(0, |f| f.symbols.len());
    // Each number, with the ways of each fall showing it.
    let mut numbers: BTreeMap<i64, Falls> = BTreeMap::new();
    for f in falls {
        *numbers
            .entry(f.total)
            .or_default()
            .entry(f.clone())
            .or_default() += 1u32;
    }
    let mut order: Vec<&Falls> = numbers.values().collect();
    if highest {
        order.reverse();
    }
    // By how many dice are counted and how many kept.
    let mut states: BTreeMap<(u32, u32), Falls> = BTreeMap::from([((0, 0), nothing(symbols))]);
    for group in order {
        let ways: BigUint = group.values().sum();
        // The falls of 0, 1, 2 ... kept dice all showing this number.
        let mut powers = vec![nothing(symbols)];
        for _ in 0..keep {
            let last = powers.last().cloned().unwrap_or_default();
            powers.push(combine(&last, group, steps)?);
        }
        let mut next: BTreeMap<(u32, u32), Falls> = BTreeMap::new();
        for ((used, held), so_far) in &states {
            let left = count - used;
            // What so far joined with c kept dice gives, once for each c.
            let mut joined: BTreeMap<u32, Falls> = BTreeMap::new();
            for j in 0..=left {
                let c = j.min(keep - held);
                if let std::collections::btree_map::Entry::Vacant(e) = joined.entry(c) {
                    e.insert(combine(so_far, &powers[c as usize], steps)?);
                }
                let times = choose(left, j) * ways.pow(j - c);
                let into = next.entry((used + j, held + c)).or_default();
                steps.take(joined[&c].len())?;
                for (fall, w) in &joined[&c] {
                    *into.entry(fall.clone()).or_default() += w * &times;
                }
            }
        }
        states = next;
    }
    Ok(states
        .into_iter()
        .filter(|((used, _), _)| *used == count)
        .flat_map(|(_, falls)| falls)
        .fold(BTreeMap::new(), |mut out, (fall, w)| {
            *out.entry(fall).or_default() += w;
            out
        }))
}

/// The dice and symbols a game declares, all counting needs of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiceTable {
    /// Each declared die's faces, by name.
    pub dice: BTreeMap<String, Vec<Face>>,
    /// The game's symbols, in the order it declares them.
    pub symbols: Vec<String>,
}

impl DiceTable {
    /// What `game` declares; with none, only `NdM`.
    pub fn of(game: Option<&GameDefinition>) -> DiceTable {
        let Some(g) = game else {
            return DiceTable::default();
        };
        DiceTable {
            dice: g
                .dice
                .iter()
                .map(|d| (d.name.clone(), d.faces.clone()))
                .collect(),
            symbols: g.symbols.iter().map(|s| s.name.clone()).collect(),
        }
    }
}

/// Dice of a pool: notation, and whether its numbers are subtracted, as a
/// roll modifier's `-1d[setback]` is (see Dice in docs/dsl/dice.md). Dice which
/// subtract still show their symbols.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub dice: Dice,
    pub negative: bool,
}

/// What every term of a pool is, worked out before counting.
struct Plan<'a> {
    term: &'a Term,
    negative: bool,
    declared: &'a [Face],
    falls: Vec<Fall>,
}

/// Every result dice can give, and how many ways each comes up.
#[derive(Debug, Clone)]
pub struct Chances {
    /// The notation, as written by the engine.
    pub notation: String,
    /// Every way the dice can fall: what each result's ways are out of.
    pub ways: BigUint,
    /// Each result counted, by total and then symbols, with its ways. In
    /// bins, each total is a bin's least, counted with every face as the
    /// bin below it, so the true total is at least this.
    pub falls: Falls,
    /// In bins, the same counted with every face as the bin above it, so
    /// the true total is at most this' bin's most. Empty when exact.
    pub above: Falls,
    /// The width of each bin of totals, 1 when each total is counted.
    pub width: i64,
    /// Ways in which a die explodes beyond what is followed, which are in
    /// `ways` and no result of `falls`.
    pub beyond: BigUint,
    /// The symbols the dice can show, in the order the game declares them.
    pub symbols: Vec<String>,
    /// Whether any die has a number, so the total means something.
    pub numbered: bool,
    /// Whether any die explodes, so there is no most.
    pub explodes: bool,
    /// The average total, exactly, with explosions followed without end,
    /// as the rules say; in bins, the least and most it can be.
    pub average: (Fraction, Fraction),
    /// How many explosions each die is followed to.
    pub explosions: u32,
    /// The least total of a way beyond what is counted, if there are any:
    /// a die followed to its last explosion has shown its lowest exploding
    /// number `explosions + 1` times, and then at least its lowest face.
    pub beyond_least: Option<i64>,
    /// The least total the dice can give, from their faces.
    least: i64,
    /// The most, or none if they explode.
    most: Option<i64>,
}

/// A total, or a bin's least, with its chance and the chance of at least
/// and at most it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub total: i64,
    pub chance: Chance,
    pub at_least: Chance,
    pub at_most: Chance,
}

/// A chance, exact, or a range when some ways go beyond what is counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chance {
    /// The ways counted.
    pub ways: BigUint,
    /// The ways which may also be so, beyond what is counted.
    pub maybe: BigUint,
    /// What both are out of.
    pub of: BigUint,
}

impl Chance {
    /// As a percentage to `places` decimal places, e.g. "64.00%", or
    /// "between 31.40% and 31.41%" when some ways are beyond what is
    /// counted, the low end rounded down and the high up, so it holds the
    /// truth. A chance which is not none, and rounds to none, is "under
    /// 0.01%".
    pub fn shown(&self, places: u32) -> String {
        match self.ends(places) {
            (exact, None) => exact,
            (low, Some(high)) => format!("between {low} and {high}"),
        }
    }

    /// As a percentage, short enough for a table: "64.00%", or
    /// "31.40-31.41%" for a range, rounded as `shown` rounds it.
    pub fn short(&self, places: u32) -> String {
        match self.ends(places) {
            (exact, None) => exact,
            (low, Some(high)) => format!("{}-{high}", low.trim_end_matches('%')),
        }
    }

    /// The percentage, or the low and high ends of its range.
    fn ends(&self, places: u32) -> (String, Option<String>) {
        let of = |ways: &BigUint, rounding| {
            let shown = decimal(&BigInt::from(ways * 100u32), &self.of, places, rounding);
            let none = shown.trim_start_matches(['0', '.']).is_empty();
            if none && !ways.is_zero() && rounding == Rounding::Nearest {
                let least = decimal(
                    &BigInt::one(),
                    &BigUint::from(10u32).pow(places),
                    places,
                    Rounding::Nearest,
                );
                format!("under {least}%")
            } else {
                format!("{shown}%")
            }
        };
        if self.maybe.is_zero() {
            return (of(&self.ways, Rounding::Nearest), None);
        }
        (
            of(&self.ways, Rounding::Down),
            Some(of(&(&self.ways + &self.maybe), Rounding::Up)),
        )
    }

    /// Whether it is exact, not a range.
    pub fn exact(&self) -> bool {
        self.maybe.is_zero()
    }

    /// The chance in hundredths of a percent, rounded half away from zero,
    /// for drawing: the low end, and the high, which are the same when it
    /// is exact.
    pub fn basis_points(&self) -> (u32, u32) {
        let at = |ways: &BigUint, rounding| {
            decimal(&BigInt::from(ways * 10_000u32), &self.of, 0, rounding)
                .parse()
                .unwrap_or(0)
        };
        if self.maybe.is_zero() {
            let n = at(&self.ways, Rounding::Nearest);
            return (n, n);
        }
        (
            at(&self.ways, Rounding::Down),
            at(&(&self.ways + &self.maybe), Rounding::Up),
        )
    }
}

impl Chances {
    /// Counts `notation`, with the dice `game` declares, if any.
    pub fn of(notation: &str, game: Option<&GameDefinition>) -> Result<Chances, Uncountable> {
        let dice = Dice::parse(notation).map_err(Uncountable::Notation)?;
        Chances::of_parts(
            &[Part {
                dice,
                negative: false,
            }],
            game,
        )
    }

    /// Counts a pool of parts, e.g. a roll's own dice and those added to it.
    pub fn of_parts(parts: &[Part], game: Option<&GameDefinition>) -> Result<Chances, Uncountable> {
        Chances::of_table(parts, &DiceTable::of(game))
    }

    /// Counts a pool of parts with the dice and symbols of `table`, which
    /// can be taken from a game and counted away from it.
    pub fn of_table(parts: &[Part], table: &DiceTable) -> Result<Chances, Uncountable> {
        let faces_of = |name: &str| table.dice.get(name).map(Vec::as_slice);
        for p in parts {
            p.dice.check(faces_of).map_err(Uncountable::Notation)?;
        }
        let written = written_notation(parts);
        let declared = |t: &Term| -> &[Face] {
            match &t.sides {
                Sides::Numbered(_) => &[],
                Sides::Named(n) => faces_of(n).unwrap_or(&[]),
            }
        };
        // The symbols the dice can show, in the game's order.
        let terms: Vec<(&Term, bool)> = parts
            .iter()
            .flat_map(|p| p.dice.terms.iter().map(move |t| (t, p.negative)))
            .collect();
        let shown: Vec<&str> = terms
            .iter()
            .flat_map(|(t, _)| declared(t).iter().flat_map(|f| f.symbols.iter()))
            .map(String::as_str)
            .collect();
        let symbols: Vec<String> = table
            .symbols
            .iter()
            .filter(|s| shown.contains(&s.as_str()))
            .cloned()
            .collect();
        let count: u32 = terms.iter().map(|(t, _)| t.count).sum();
        // Never more than the engine throws: every die followed to its
        // last explosion stays within MOST_THROWN.
        let most = u32::try_from(MOST_THROWN).unwrap_or(u32::MAX) / count.max(1);
        let explosions = MOST_EXPLOSIONS.min(most.saturating_sub(1));
        let mut plans = Vec::new();
        for (term, negative) in terms {
            if term.count == 0 {
                continue;
            }
            if term.keep != Keep::All && term.explode.is_some() {
                return Err(Uncountable::KeepsAndExplodes(term.to_string()));
            }
            let declared = declared(term);
            plans.push(Plan {
                term,
                negative,
                declared,
                falls: faces(term, declared, &symbols),
            });
        }
        let numbered = plans.iter().any(|p| match p.term.sides {
            Sides::Numbered(_) => true,
            Sides::Named(_) => p.declared.iter().any(|f| f.value.is_some()),
        });
        let Bounds {
            least,
            most,
            exact_average,
            lowest_exploding,
        } = Bounds::of(&plans);
        let explodes = lowest_exploding.is_some();
        let base = Chances {
            notation: written.clone(),
            ways: BigUint::one(),
            falls: BTreeMap::new(),
            above: BTreeMap::new(),
            width: 1,
            beyond: BigUint::zero(),
            symbols: symbols.clone(),
            numbered,
            explodes,
            average: (Fraction::zero(), Fraction::zero()),
            explosions,
            beyond_least: None,
            least,
            most: (!explodes).then_some(most),
        };
        let finish = |low: Counted, above: Falls, width: i64, explosions: u32| {
            let (falls, above) = (scale_falls(low.falls, width), scale_falls(above, width));
            let beyond = &low.ways - falls.values().sum::<BigUint>();
            let average = match &exact_average {
                Some(a) => (a.clone(), a.clone()),
                None if width == 1 => {
                    let a = average_of(&low.ways, &falls);
                    (a.clone(), a)
                }
                None => (average_of(&low.ways, &falls), average_of(&low.ways, &above)),
            };
            // A way beyond has a die followed to its last explosion: at
            // least its lowest exploding number that many times, beside
            // the least of the rest.
            let beyond_least = lowest_exploding
                .filter(|_| !beyond.is_zero())
                .map(|l| least.saturating_add(l.saturating_mul(i64::from(explosions) + 1)));
            Chances {
                ways: low.ways,
                falls,
                above,
                width,
                beyond,
                beyond_least,
                average,
                explosions,
                ..base.clone()
            }
        };
        // Exactly, then following fewer explosions, which leaves more ways
        // beyond, a range which holds the truth.
        let mut followed = explosions;
        loop {
            if let Ok(counted) = count_all(&plans, followed, symbols.len(), Count::Exact) {
                return Ok(finish(counted, BTreeMap::new(), 1, followed));
            }
            if !explodes || followed == 0 {
                break;
            }
            followed = if followed > 2 { 2 } else { followed - 1 };
        }
        // In bins: each face counted as the bin below and the bin above,
        // as narrow as can be counted.
        let span = most.saturating_sub(least).max(1);
        let mut width = 2;
        while width <= span {
            let low = count_all(&plans, followed, symbols.len(), Count::Down(width));
            let high = count_all(&plans, followed, symbols.len(), Count::Up(width));
            if let (Ok(low), Ok(high)) = (low, high) {
                return Ok(finish(low, high.falls, width, followed));
            }
            width = width.saturating_mul(2);
        }
        Err(Uncountable::TooMany(written))
    }

    /// The average to `places` decimal places, or the range it is in when
    /// counted in bins with dice kept: "13.83", "between 12.10 and 12.90".
    pub fn average_shown(&self, places: u32) -> String {
        shown_average(&self.average.0, &self.average.1, places)
    }

    /// Whether some ways go beyond the explosions followed.
    pub fn goes_beyond(&self) -> bool {
        !self.beyond.is_zero()
    }

    /// The chance of a way beyond the explosions followed.
    pub fn beyond_chance(&self) -> Chance {
        Chance {
            ways: self.beyond.clone(),
            maybe: BigUint::zero(),
            of: self.ways.clone(),
        }
    }

    /// Whether the totals are counted in bins, each chance of them a range.
    pub fn binned(&self) -> bool {
        self.width > 1
    }

    /// The least total the dice can give.
    pub fn least(&self) -> i64 {
        self.least
    }

    /// The most total, or none if the dice explode without end.
    pub fn most(&self) -> Option<i64> {
        self.most
    }

    /// Every way, or none, exactly.
    fn surely(&self, every: bool) -> Chance {
        Chance {
            ways: if every {
                self.ways.clone()
            } else {
                BigUint::zero()
            },
            maybe: BigUint::zero(),
            of: self.ways.clone(),
        }
    }

    /// Which of the ways beyond have a total at least `low` and at most
    /// `high`.
    fn beyond_totals(&self, low: Option<i64>, high: Option<i64>) -> Beyond {
        let Some(least) = self.beyond_least else {
            return Beyond::None;
        };
        if high.is_some_and(|h| h < least) {
            Beyond::None
        } else if high.is_none() && low.is_none_or(|l| l <= least) {
            Beyond::All
        } else {
            Beyond::Some
        }
    }

    /// A chance of `ways` surely so, and `maybe` more, with those of the
    /// ways beyond which `beyond` says.
    fn chance(&self, ways: BigUint, maybe: BigUint, beyond: Beyond) -> Chance {
        let (ways, maybe) = match beyond {
            Beyond::None => (ways, maybe),
            Beyond::All => (ways + &self.beyond, maybe),
            Beyond::Some => (ways, maybe + &self.beyond),
        };
        Chance {
            ways,
            maybe,
            of: self.ways.clone(),
        }
    }

    /// The ways in `falls` for which `test` holds.
    fn sum_where(falls: &Falls, test: impl Fn(&Fall) -> bool) -> BigUint {
        falls.iter().filter(|(f, _)| test(f)).map(|(_, w)| w).sum()
    }

    /// The ways of the results for which `test` holds, of those counted.
    pub fn ways_where(&self, test: impl Fn(&Fall) -> bool) -> BigUint {
        Chances::sum_where(&self.falls, test)
    }

    /// The chance of a total of at least `n`. In bins, the ways surely so
    /// are those counted from the bin below, and those which may be, from
    /// the bin above.
    pub fn at_least(&self, n: i64) -> Chance {
        self.at_least_by(n, &|n| self.ways_where(|f| f.total >= n), &|n| {
            Chances::sum_where(&self.above, |f| f.total >= n)
        })
    }

    /// `at_least`, with the ways counted, from the bin below, and counted
    /// from the bin above, of totals at least a number given by `low` and
    /// `high`.
    fn at_least_by(
        &self,
        n: i64,
        low: &dyn Fn(i64) -> BigUint,
        high: &dyn Fn(i64) -> BigUint,
    ) -> Chance {
        if n <= self.least {
            return self.surely(true);
        }
        if self.most.is_some_and(|m| n > m) {
            return self.surely(false);
        }
        let beyond = self.beyond_totals(Some(n), None);
        let surely = low(n);
        if !self.binned() {
            return self.chance(surely, BigUint::zero(), beyond);
        }
        let maybe = high(n).checked_sub(&surely).unwrap_or_default();
        self.chance(surely, maybe, beyond)
    }

    /// The chance of a total of at most `n`.
    pub fn at_most(&self, n: i64) -> Chance {
        if n < self.least {
            return self.surely(false);
        }
        if self.most.is_some_and(|m| n >= m) {
            return self.surely(true);
        }
        let beyond = self.beyond_totals(None, Some(n));
        if !self.binned() {
            return self.chance(self.ways_where(|f| f.total <= n), BigUint::zero(), beyond);
        }
        let surely = Chances::sum_where(&self.above, |f| f.total <= n);
        let may = self.ways_where(|f| f.total <= n);
        let maybe = may.checked_sub(&surely).unwrap_or_default();
        self.chance(surely, maybe, beyond)
    }

    /// Each total, from the least, with its chance, and the chance of at
    /// least and at most it, worked out in one pass, as a table or chart
    /// shows them all; in bins, each bin, by its least.
    pub fn rows(&self) -> Vec<Row> {
        if self.binned() {
            let (low, high) = (from_top(&self.falls), from_top(&self.above));
            let low = |n| lookup(&low, n);
            let high = |n| lookup(&high, n);
            let all = self.surely(true);
            return self
                .totals()
                .into_iter()
                .map(|(t, chance)| {
                    // At most the bin's most is not at least the next bin.
                    let next = self.at_least_by(t.saturating_add(self.width), &low, &high);
                    let at_most = Chance {
                        ways: all
                            .ways
                            .checked_sub(&(&next.ways + &next.maybe))
                            .unwrap_or_default(),
                        maybe: next.maybe,
                        of: self.ways.clone(),
                    };
                    Row {
                        total: t,
                        chance,
                        at_least: self.at_least_by(t, &low, &high),
                        at_most,
                    }
                })
                .collect();
        }
        let totals = self.totals();
        let mut below = BigUint::zero();
        let all: BigUint = self.falls.values().sum();
        totals
            .into_iter()
            .map(|(t, chance)| {
                let at_least = &all - &below;
                below += &chance.ways;
                Row {
                    total: t,
                    at_least: self.chance(
                        at_least,
                        BigUint::zero(),
                        self.beyond_totals(Some(t), None),
                    ),
                    at_most: self.chance(
                        below.clone(),
                        BigUint::zero(),
                        self.beyond_totals(None, Some(t)),
                    ),
                    chance,
                }
            })
            .collect()
    }

    /// The chance of each total counted, from the least; in bins, of each
    /// bin, by its least.
    pub fn totals(&self) -> BTreeMap<i64, Chance> {
        if self.binned() {
            return self.bins(self.width);
        }
        let mut out: BTreeMap<i64, BigUint> = BTreeMap::new();
        for (fall, w) in &self.falls {
            *out.entry(fall.total).or_default() += w;
        }
        out.into_iter()
            .map(|(t, w)| {
                let beyond = self.beyond_totals(Some(t), Some(t));
                (t, self.chance(w, BigUint::zero(), beyond))
            })
            .collect()
    }

    /// The chance of a total in each bin of `width` totals, by the bin's
    /// least, from the least total, as a chart draws a pool with more
    /// totals than it has room for. A width of 1 is `totals`.
    pub fn bins(&self, width: i64) -> BTreeMap<i64, Chance> {
        let width = width.max(self.width);
        if width == 1 {
            return self.totals();
        }
        let least = self.least();
        let most = self
            .falls
            .keys()
            .chain(self.above.keys())
            .map(|f| f.total)
            .max()
            .unwrap_or(least);
        let (low, high) = (from_top(&self.falls), from_top(&self.above));
        let low = |n| lookup(&low, n);
        let high = |n| lookup(&high, n);
        let mut out = BTreeMap::new();
        let mut from = least;
        while from <= most {
            let to = from.saturating_add(width - 1);
            // At least `from` and not at least `to + 1`.
            let a = self.at_least_by(from, &low, &high);
            let b = self.at_least_by(to.saturating_add(1), &low, &high);
            let surely = a
                .ways
                .checked_sub(&(&b.ways + &b.maybe))
                .unwrap_or_default();
            let may = (&a.ways + &a.maybe)
                .checked_sub(&b.ways)
                .unwrap_or_default();
            let maybe = may.checked_sub(&surely).unwrap_or_default();
            out.insert(
                from,
                Chance {
                    ways: surely,
                    maybe,
                    of: self.ways.clone(),
                },
            );
            from = to.saturating_add(1);
        }
        out
    }

    /// The chance of each count of `symbol`, or none if no die shows it.
    pub fn symbol(&self, symbol: &str) -> Option<BTreeMap<u32, Chance>> {
        let i = self.symbols.iter().position(|s| s == symbol)?;
        let mut out: BTreeMap<u32, BigUint> = BTreeMap::new();
        for (fall, w) in &self.falls {
            *out.entry(fall.symbols[i]).or_default() += w;
        }
        Some(
            out.into_iter()
                .map(|(n, w)| (n, self.chance(w, BigUint::zero(), self.beyond_symbols())))
                .collect(),
        )
    }

    /// The chance of `symbol` shown at least `n` times.
    pub fn symbol_at_least(&self, symbol: &str, n: u32) -> Chance {
        let i = self.symbols.iter().position(|s| s == symbol);
        self.chance(
            self.ways_where(|f| i.is_some_and(|i| f.symbols[i] >= n)),
            BigUint::zero(),
            self.beyond_symbols(),
        )
    }

    /// Whether every way is counted one total at a time, so every chance
    /// is exact, not a range.
    pub fn exact(&self) -> bool {
        self.beyond.is_zero() && !self.binned()
    }

    /// The chance of each count of `one` less `other`, e.g. successes less
    /// failures. A symbol no die shows counts 0.
    pub fn less(&self, one: &str, other: &str) -> BTreeMap<i64, Chance> {
        let at = |s: &str| self.symbols.iter().position(|x| x == s);
        let (a, b) = (at(one), at(other));
        let mut out: BTreeMap<i64, BigUint> = BTreeMap::new();
        for (fall, w) in &self.falls {
            let count = |i: Option<usize>| i64::from(i.map_or(0, |i| fall.symbols[i]));
            *out.entry(count(a) - count(b)).or_default() += w;
        }
        out.into_iter()
            .map(|(n, w)| (n, self.chance(w, BigUint::zero(), self.beyond_symbols())))
            .collect()
    }

    /// Symbols are not followed beyond: any of those ways may show any.
    /// In bins they are counted exactly.
    fn beyond_symbols(&self) -> Beyond {
        if self.beyond.is_zero() {
            Beyond::None
        } else {
            Beyond::Some
        }
    }
}

/// Which of the ways beyond what is counted a chance takes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beyond {
    None,
    All,
    Some,
}

/// An average, or the range it is in.
fn shown_average(low: &Fraction, high: &Fraction, places: u32) -> String {
    if low == high {
        return low.shown(places);
    }
    format!(
        "between {} and {}",
        decimal(&low.numerator, &low.denominator, places, Rounding::Down),
        decimal(&high.numerator, &high.denominator, places, Rounding::Up)
    )
}

/// The ways of totals at least each total, from the least: what `lookup`
/// reads.
fn from_top(falls: &Falls) -> Vec<(i64, BigUint)> {
    let mut by: BTreeMap<i64, BigUint> = BTreeMap::new();
    for (f, w) in falls {
        *by.entry(f.total).or_default() += w;
    }
    let mut sum = BigUint::zero();
    let mut out: Vec<(i64, BigUint)> = by
        .into_iter()
        .rev()
        .map(|(t, w)| {
            sum += w;
            (t, sum.clone())
        })
        .collect();
    out.reverse();
    out
}

/// The ways of totals at least `n`, from `from_top`'s table.
fn lookup(table: &[(i64, BigUint)], n: i64) -> BigUint {
    let at = table.partition_point(|(t, _)| *t < n);
    table.get(at).map(|(_, w)| w.clone()).unwrap_or_default()
}

/// The average of what is counted.
fn average_of(ways: &BigUint, falls: &Falls) -> Fraction {
    let total: BigInt = falls
        .iter()
        .map(|(f, w)| BigInt::from(f.total) * BigInt::from(w.clone()))
        .sum();
    Fraction::new(total, ways.clone())
}

/// Every term counted, each face's number by `count`, and joined.
fn count_all(
    plans: &[Plan],
    explosions: u32,
    symbols: usize,
    count: Count,
) -> Result<Counted, Over> {
    let mut steps = Steps { taken: 0 };
    let mut all = Counted {
        ways: BigUint::one(),
        falls: nothing(symbols),
    };
    for p in plans {
        let counted = match p.term.keep {
            Keep::All => {
                let die = one_die(p.term, p.declared, &p.falls, explosions, count, &mut steps)?;
                Counted {
                    falls: many(&die, p.term.count, symbols, &mut steps)?,
                    ways: die.ways.pow(p.term.count),
                }
            }
            Keep::Highest(k) | Keep::Lowest(k) => {
                let falls: Vec<Fall> = p
                    .falls
                    .iter()
                    .map(|f| Fall {
                        total: count.number(f.total),
                        symbols: f.symbols.clone(),
                    })
                    .collect();
                let highest = matches!(p.term.keep, Keep::Highest(_));
                Counted {
                    falls: kept(&falls, p.term.count, k, highest, &mut steps)?,
                    ways: BigUint::from(p.falls.len()).pow(p.term.count),
                }
            }
        };
        let falls = if p.negative {
            counted
                .falls
                .into_iter()
                .map(|(f, w)| {
                    (
                        Fall {
                            total: -f.total,
                            symbols: f.symbols,
                        },
                        w,
                    )
                })
                .collect()
        } else {
            counted.falls
        };
        all.falls = combine(&all.falls, &falls, &mut steps)?;
        all.ways *= counted.ways;
    }
    Ok(all)
}

/// The most bars a chart of a pool's totals has: more totals are drawn in
/// bins (see The dice pool builder in MVP44.md).
pub const MOST_BARS: i64 = 120;

/// A roll's pool, as it was thrown: its own dice and those added to it,
/// and the numbers beside them (see A roll's parts in docs/dsl/rolls.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pool {
    pub parts: Vec<Part>,
    /// What terms and additions which are numbers add.
    pub fixed: Decimal,
}

/// The pool a roll threw, from its record: each part with dice, as its
/// notation, a `-` before those which subtract, and the numbers. What
/// changed the roll after it was thrown is not in it. `None` if it threw
/// no dice.
pub fn pool_of(record: &RollRecord) -> Option<Pool> {
    let mut parts = Vec::new();
    let mut fixed = Decimal::ZERO;
    for (i, part) in record.parts.iter().enumerate() {
        fixed = fixed.checked_add(part.fixed)?;
        if !record.dice.iter().any(|d| d.part == i) {
            continue;
        }
        let Ok(added) = Addition::parse(&part.dice) else {
            continue;
        };
        parts.push(Part {
            dice: added.dice,
            negative: added.negative,
        });
    }
    (!parts.is_empty()).then_some(Pool { parts, fixed })
}

/// A chance as a report gives it: its ways, and how it is shown.
#[derive(Debug, Clone, Serialize)]
pub struct Shown {
    /// The ways counted, as text, as they can be very large.
    pub ways: String,
    /// The ways which may also be so, when it is a range.
    pub maybe: String,
    pub exact: bool,
    /// As a percentage, e.g. "64.00%" or "between 0.00% and 0.01%".
    pub shown: String,
    /// Its low and high ends in hundredths of a percent, for drawing.
    pub low: u32,
    pub high: u32,
}

impl From<&Chance> for Shown {
    fn from(c: &Chance) -> Shown {
        let (low, high) = c.basis_points();
        Shown {
            ways: c.ways.to_string(),
            maybe: c.maybe.to_string(),
            exact: c.exact(),
            shown: c.shown(2),
            low,
            high,
        }
    }
}

/// A bar of a chart: a total, or a bin of totals.
#[derive(Debug, Clone, Serialize)]
pub struct Bar {
    /// Its least and most total of the dice, before what numbers add.
    pub from: i64,
    pub to: i64,
    /// Its totals as shown, with what numbers add, e.g. "7" or "21-25".
    pub label: String,
    pub chance: Shown,
    /// At least its least, and at most its most.
    pub at_least: Shown,
    pub at_most: Shown,
}

/// A count of a symbol, or of one symbol less another.
#[derive(Debug, Clone, Serialize)]
pub struct CountShown {
    pub count: i64,
    pub chance: Shown,
    pub at_least: Shown,
}

/// The counts of one symbol, or of one less another.
#[derive(Debug, Clone, Serialize)]
pub struct SymbolChart {
    pub symbol: String,
    /// The symbol taken from it, for one less another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub less: Option<String>,
    pub counts: Vec<CountShown>,
}

/// The average, exact, and shown.
#[derive(Debug, Clone, Serialize)]
pub struct Average {
    pub numerator: String,
    pub denominator: String,
    pub shown: String,
}

/// A total and its chances, as asked for.
#[derive(Debug, Clone, Serialize)]
pub struct AtTotal {
    pub total: String,
    pub at_least: Shown,
    pub at_most: Shown,
}

/// What a page, or `charming-rpg dice --format json`, is given of a pool.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub notation: String,
    /// Every way the dice can fall, as text.
    pub ways: String,
    /// Whether every chance is exact.
    pub exact: bool,
    /// The width of the bins totals are counted in, 1 if each is counted.
    pub counted_in: i64,
    pub explosions: u32,
    /// The chance of a die exploding further than is followed, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beyond: Option<Shown>,
    /// Whether the dice have numbers, so totals mean something.
    pub numbered: bool,
    /// What numbers beside the dice add, as text.
    pub fixed: String,
    /// The least and most totals, with what numbers add, as text.
    pub least: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most: Option<String>,
    pub average: Average,
    /// The width of each bar, 1 when each total has one.
    pub bar_width: i64,
    pub bars: Vec<Bar>,
    pub symbols: Vec<SymbolChart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub less: Option<SymbolChart>,
}

/// `fixed` added to a whole number, as text.
fn plus(n: i64, fixed: Decimal) -> String {
    Decimal::from_int(n)
        .and_then(|d| d.checked_add(fixed))
        .map_or_else(|| n.to_string(), |d| d.to_string())
}

impl Report {
    /// The report of `chances`, with `fixed` added to each total shown, in
    /// bars of at most `MOST_BARS`, and each symbol's counts, and one
    /// symbol less another if `less` names two.
    pub fn of(chances: &Chances, fixed: Decimal, less: Option<(&str, &str)>) -> Report {
        let rows = if chances.numbered {
            chances.rows()
        } else {
            Vec::new()
        };
        let span = rows
            .last()
            .map_or(0, |r| r.total.saturating_add(chances.width))
            .saturating_sub(rows.first().map_or(0, |r| r.total));
        // Bars of whole rows: as few rows each as keep within MOST_BARS.
        let per = usize::try_from(span / chances.width / MOST_BARS + 1)
            .unwrap_or(1)
            .max(1);
        let per = if rows.len() <= MOST_BARS as usize {
            1
        } else {
            per
        };
        let bars = rows
            .chunks(per)
            .map(|group| {
                let first = &group[0];
                let last = &group[group.len() - 1];
                let ways: BigUint = group.iter().map(|r| r.chance.ways.clone()).sum();
                let maybe: BigUint = group.iter().map(|r| r.chance.maybe.clone()).sum();
                let maybe = maybe.min(&chances.ways - &ways);
                let chance = Chance {
                    ways,
                    maybe,
                    of: chances.ways.clone(),
                };
                let from = first.total;
                let to = last.total.saturating_add(chances.width - 1);
                let label = if from == to {
                    plus(from, fixed)
                } else {
                    format!("{}-{}", plus(from, fixed), plus(to, fixed))
                };
                Bar {
                    from,
                    to,
                    label,
                    chance: Shown::from(&chance),
                    at_least: Shown::from(&first.at_least),
                    at_most: Shown::from(&last.at_most),
                }
            })
            .collect();
        let counts = |by: BTreeMap<i64, Chance>| -> Vec<CountShown> {
            let mut above = BigUint::zero();
            let all: BigUint = by.values().map(|c| c.ways.clone()).sum();
            by.into_iter()
                .map(|(count, chance)| {
                    let at_least = Chance {
                        ways: &all - &above,
                        maybe: chance.maybe.clone(),
                        of: chance.of.clone(),
                    };
                    above += &chance.ways;
                    CountShown {
                        count,
                        at_least: Shown::from(&at_least),
                        chance: Shown::from(&chance),
                    }
                })
                .collect()
        };
        let symbols = chances
            .symbols
            .iter()
            .map(|s| SymbolChart {
                symbol: s.clone(),
                less: None,
                counts: counts(
                    chances
                        .symbol(s)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(n, c)| (i64::from(n), c))
                        .collect(),
                ),
            })
            .collect();
        let less = less.map(|(one, other)| SymbolChart {
            symbol: one.to_string(),
            less: Some(other.to_string()),
            counts: counts(chances.less(one, other)),
        });
        let (low, high) = &chances.average;
        let shift = Fraction::new(BigInt::from(fixed.thousandths()), BigUint::from(1000u32));
        let (low, high) = (low.plus(&shift), high.plus(&shift));
        Report {
            notation: chances.notation.clone(),
            ways: chances.ways.to_string(),
            exact: chances.exact(),
            counted_in: chances.width,
            explosions: chances.explosions,
            beyond: chances
                .goes_beyond()
                .then(|| Shown::from(&chances.beyond_chance())),
            numbered: chances.numbered,
            fixed: fixed.to_string(),
            least: plus(chances.least(), fixed),
            most: chances.most().map(|m| plus(m, fixed)),
            average: Average {
                numerator: low.numerator.to_string(),
                denominator: low.denominator.to_string(),
                shown: shown_average(&low, &high, 2),
            },
            bar_width: i64::try_from(per)
                .unwrap_or(1)
                .saturating_mul(chances.width),
            bars,
            symbols,
            less,
        }
    }

    /// A total thrown, with what numbers add, and the chance of at least
    /// and at most it.
    pub fn at(chances: &Chances, fixed: Decimal, total: Decimal) -> AtTotal {
        // The dice's own total: at least it is at least the whole number at
        // or above, and at most at or below.
        let dice = total.checked_sub(fixed).unwrap_or(total).thousandths();
        let up = dice.div_euclid(1000) + i64::from(dice.rem_euclid(1000) != 0);
        let down = dice.div_euclid(1000);
        AtTotal {
            total: total.to_string(),
            at_least: Shown::from(&chances.at_least(up)),
            at_most: Shown::from(&chances.at_most(down)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_round_half_away_from_zero() {
        let d = BigUint::from(40u32);
        assert_eq!(
            decimal(&BigInt::from(553), &d, 2, Rounding::Nearest),
            "13.83"
        );
        assert_eq!(
            decimal(&BigInt::from(-553), &d, 2, Rounding::Nearest),
            "-13.83"
        );
        assert_eq!(
            decimal(&BigInt::from(1), &BigUint::from(3u32), 2, Rounding::Up),
            "0.34"
        );
        assert_eq!(
            decimal(&BigInt::from(2), &BigUint::from(3u32), 2, Rounding::Down),
            "0.66"
        );
        assert_eq!(
            decimal(
                &BigInt::from(1),
                &BigUint::from(20u32),
                2,
                Rounding::Nearest
            ),
            "0.05"
        );
        assert_eq!(
            decimal(&BigInt::from(7), &BigUint::from(1u32), 0, Rounding::Nearest),
            "7"
        );
    }

    #[test]
    fn choosing() {
        assert_eq!(choose(4, 2), BigUint::from(6u32));
        assert_eq!(choose(20, 10), BigUint::from(184_756u32));
        assert_eq!(choose(5, 0), BigUint::one());
    }

    #[test]
    fn counting_in_bins_rounds_each_number_down_and_up() {
        assert_eq!(Count::Down(10).number(19), 1);
        assert_eq!(Count::Up(10).number(19), 2);
        assert_eq!(Count::Up(10).number(20), 2);
        assert_eq!(Count::Down(10).number(-1), -1);
        assert_eq!(Count::Up(10).number(-1), 0);
    }

    #[test]
    fn three_ways_of_counting_agree() {
        let die = Dense {
            least: 1,
            ways: vec![BigUint::one(); 6],
        };
        let mut steps = Steps { taken: 0 };
        let a = die.uniform_power(5, &mut steps).ok().map(|d| d.ways);
        let b = die.power(5, &mut steps).ok().map(|d| d.ways);
        let falls = Dense {
            least: 1,
            ways: vec![BigUint::one(); 6],
        }
        .falls(0);
        let c = power(&falls, 5, 0, &mut steps)
            .ok()
            .map(|f| f.into_values().collect::<Vec<_>>());
        assert_eq!(a, b);
        assert_eq!(a, c);
        // An uneven die: 1, 1, 2, 5.
        let uneven = Dense {
            least: 1,
            ways: [2u32, 1, 0, 0, 1].map(BigUint::from).to_vec(),
        };
        let b = uneven.power(7, &mut steps).ok().map(|d| d.ways);
        let falls = BTreeMap::from([
            (
                Fall {
                    total: 1,
                    symbols: vec![],
                },
                BigUint::from(2u32),
            ),
            (
                Fall {
                    total: 2,
                    symbols: vec![],
                },
                BigUint::one(),
            ),
            (
                Fall {
                    total: 5,
                    symbols: vec![],
                },
                BigUint::one(),
            ),
        ]);
        let c = power(&falls, 7, 0, &mut steps).ok().map(|f| {
            let mut dense = vec![BigUint::zero(); 29];
            for (fall, w) in f {
                dense[usize::try_from(fall.total - 7).unwrap_or(0)] = w;
            }
            dense
        });
        assert_eq!(b, c);
    }
}
