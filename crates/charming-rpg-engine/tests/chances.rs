//! The chances of dice, counted exactly (see Counting dice in MVP44.md):
//! against chances worked by hand, and against every way small pools can
//! fall, listed one by one.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_dsl::dice::{Dice, Face, Sides};
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::chances::{Chances, Fall, Part, Uncountable};
use num_bigint::BigUint;

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}

symbol "success" {}
symbol "failure" {}
symbol "skull" {}

# Fate dice
die "fate" {
  faces = [-1, -1, 0, 0, 1, 1]
}

# Symbols and no numbers
die "ability" {
  faces = [[], [success], [success, success], [failure]]
}

# A d6 with a skull on the 1
die "omen" {
  faces = [{ value = 1, symbols = [skull] }, 2, 3, 4, 5, 6]
}

# Numbers which tie, with different symbols
die "mixed" {
  faces = [{ value = 1, symbols = [skull] }, 1, 2, { value = 2, symbols = [success] }, 3]
}

# Three symbols, and no numbers
die "three" {
  faces = [[], [success], [failure], [skull]]
}

# Few numbers, far apart
die "far" {
  faces = [0, 500, 1000]
}
"#;

/// A die of 400 faces, 1 to 400, with a second 1: uneven, so it is not
/// counted as dice which show 1 to M are.
fn wide() -> String {
    let faces: Vec<String> = std::iter::once(1)
        .chain(1..=400)
        .map(|n| n.to_string())
        .collect();
    format!("die \"wide\" {{\n  faces = [{}]\n}}\n", faces.join(", "))
}

fn game() -> GameDefinition {
    let wide = wide();
    match charming_rpg_dsl::load_sources(
        &[("game.charmrpg", GAME), ("wide.charmrpg", &wide)],
        false,
    ) {
        Ok(g) => g,
        Err(f) => panic!("{}", f.render()),
    }
}

fn count(notation: &str) -> Chances {
    Chances::of(notation, Some(&game())).unwrap()
}

fn n(v: u64) -> BigUint {
    BigUint::from(v)
}

/// The ways of each total, out of `ways`.
fn totals(c: &Chances) -> BTreeMap<i64, BigUint> {
    c.totals().into_iter().map(|(t, ch)| (t, ch.ways)).collect()
}

#[test]
fn one_and_two_d6() {
    let c = count("1d6");
    assert_eq!(c.ways, n(6));
    assert_eq!((c.least(), c.most()), (1, Some(6)));
    assert_eq!(c.average_shown(2), "3.50");
    assert!(totals(&c).values().all(|w| *w == n(1)));

    let c = count("2d6");
    assert_eq!(c.ways, n(36));
    assert_eq!(totals(&c)[&7], n(6));
    assert_eq!(totals(&c)[&2], n(1));
    assert_eq!(c.at_least(10).ways, n(6));
    assert_eq!(c.at_least(10).shown(2), "16.67%");
    assert_eq!(c.at_most(3).ways, n(3));
    assert_eq!(c.average_shown(2), "7.00");
}

#[test]
fn keeping_the_highest_or_lowest() {
    // Advantage: the chance of 20 is 1 - (19/20)^2 = 39/400.
    let c = count("2d20kh1");
    assert_eq!(c.ways, n(400));
    assert_eq!(totals(&c)[&20], n(39));
    assert_eq!(totals(&c)[&1], n(1));
    // The average is the sum of v(2v - 1) over 400: 5530/400.
    assert_eq!(c.average.0.numerator, 553.into());
    assert_eq!(c.average.0.denominator, n(40));
    assert_eq!(c.average_shown(2), "13.83");

    // Uugh!'s advantage, rolling under: at most 40 is 1 - 0.6^2.
    let c = count("2d100kl1");
    assert_eq!(c.at_most(40).shown(2), "64.00%");

    // Four d6, keeping three: 18 comes up 21 ways in 1296, and the average
    // is 15869/1296.
    let c = count("4d6kh3");
    assert_eq!(c.ways, n(1296));
    assert_eq!(totals(&c)[&18], n(21));
    assert_eq!(totals(&c)[&3], n(1));
    assert_eq!(c.average.0.numerator, 15869.into());
    assert_eq!(c.average_shown(2), "12.24");
}

#[test]
fn exploding_dice() {
    // A 6 throws again, to 10 explosions: 7 is a 6 then a 1, and a 6 never
    // stands alone.
    let c = count("1d6!");
    assert_eq!(c.explosions, 10);
    assert_eq!(c.ways, n(6).pow(11));
    assert_eq!(c.totals()[&7].ways, n(6).pow(9));
    assert!(!c.totals().contains_key(&6));
    // Eleven 6s are beyond: one way, which is at least 67, so a chance of
    // less is exact.
    assert_eq!(c.beyond, n(1));
    assert_eq!(c.beyond_least, Some(67));
    assert_eq!(c.totals()[&7].shown(2), "2.78%");
    assert_eq!(c.most(), None);
    assert_eq!(c.least(), 1);
    // As the rules say, without end: 21 over the 5 faces which stop it.
    assert_eq!(c.average_shown(2), "4.20");
    // Compounding gives the same totals.
    assert_eq!(totals(&count("1d6!!")), totals(&c));

    // Exploding at 5 or more: 21/4.
    assert_eq!(count("1d6!>=5").average_shown(2), "5.25");

    // At least 10 on 1d6!: a 6 and then at least 4, or more 6s: 1 in 12,
    // with the way beyond.
    let low = c.at_least(10);
    assert!(low.exact());
    assert_eq!(&low.ways * n(12), n(6).pow(11));
    assert_eq!(low.shown(2), "8.33%");
    // At least 67 is the way beyond alone, eleven 6s; 70 may be, or not.
    assert_eq!(c.at_least(67).ways, n(1));
    assert!(c.at_least(67).exact());
    let high = c.at_least(70);
    assert_eq!((high.ways.clone(), high.maybe.clone()), (n(0), n(1)));
    assert_eq!(high.shown(9), "between 0.000000000% and 0.000000276%");
    assert_eq!(c.at_most(66).ways, c.ways.clone() - n(1));
    assert!(c.at_most(66).exact());
}

#[test]
fn explosions_stop_within_the_engines_limit() {
    // 100 dice followed to 10 explosions would be 1100 dice.
    let c = count("100d2!");
    assert_eq!(c.explosions, 9);
    assert_eq!(count("90d2!").explosions, 10);
}

#[test]
fn fate_dice() {
    let c = count("4d[fate]");
    assert_eq!(c.ways, n(1296));
    let by: Vec<BigUint> = totals(&c).into_values().collect();
    let by_hand = [1u64, 4, 10, 16, 19, 16, 10, 4, 1].map(|w| n(w * 16));
    assert_eq!(by, by_hand);
    assert_eq!(c.average_shown(2), "0.00");
    assert_eq!((c.least(), c.most()), (-4, Some(4)));
}

#[test]
fn symbols() {
    let c = count("2d[ability]");
    assert_eq!(c.symbols, ["success", "failure"]);
    assert!(!c.numbered);
    let success: Vec<(u32, BigUint)> = c
        .symbol("success")
        .unwrap()
        .into_iter()
        .map(|(k, ch)| (k, ch.ways))
        .collect();
    assert_eq!(
        success,
        [(0, n(4)), (1, n(4)), (2, n(5)), (3, n(2)), (4, n(1))]
    );
    // Successes less failures: a failure is one face of four.
    let less: Vec<(i64, BigUint)> = c
        .less("success", "failure")
        .into_iter()
        .map(|(k, ch)| (k, ch.ways))
        .collect();
    assert_eq!(
        less,
        [
            (-2, n(1)),
            (-1, n(2)),
            (0, n(3)),
            (1, n(4)),
            (2, n(3)),
            (3, n(2)),
            (4, n(1))
        ]
    );
    assert!(c.symbol("skull").is_none());

    // A skull counts only on a kept die: the lower of two omens is a 1 in
    // 11 ways of 36.
    let c = count("2d[omen]kl1");
    assert_eq!(c.symbol("skull").unwrap()[&1].ways, n(11));
    let c = count("2d[omen]kh1");
    assert_eq!(c.symbol("skull").unwrap()[&1].ways, n(1));
}

#[test]
fn what_is_not_counted_says_so() {
    let g = game();
    let e = Chances::of("2d6kh1!", Some(&g)).unwrap_err();
    assert!(matches!(e, Uncountable::KeepsAndExplodes(_)), "{e}");
    let e = Chances::of("1d[luck]", Some(&g)).unwrap_err();
    assert!(e.to_string().contains("no die called `luck`"), "{e}");
    assert!(Chances::of("1d[fate]", None).is_err());
    assert!(Chances::of("1d8 + 3", None).is_err());
}

#[test]
fn large_pools_are_counted_exactly() {
    // A running sum for uniform dice: every total of 100d100.
    let c = count("100d100");
    assert!(c.exact());
    assert_eq!(c.ways, n(100).pow(100));
    assert_eq!(c.totals()[&100].ways, n(1));
    assert_eq!(c.totals()[&101].ways, n(100));
    assert_eq!(c.average_shown(2), "5050.00");
    // The power of a polynomial, for an exploding die.
    let c = count("60d6!");
    assert_eq!(c.explosions, 10);
    assert_eq!(c.totals()[&60].ways, n(6).pow(10 * 60));
    assert_eq!(c.totals()[&61].ways, n(6).pow(600) * n(60));
    // Keeping, of more than 20 dice.
    let c = count("21d6kh1");
    assert_eq!(c.totals()[&1].ways, n(1));
    assert_eq!(c.totals()[&6].ways, n(6).pow(21) - n(5).pow(21));
    let c = count("40d10kh3");
    assert_eq!(
        c.totals()[&30].ways,
        n(10).pow(40) - n(9).pow(40) - n(40) * n(9).pow(39) - n(780) * n(9).pow(38)
    );
}

#[test]
fn few_numbers_far_apart_are_counted_by_those_shown() {
    let c = count("100d[far]");
    assert!(c.exact());
    assert_eq!(c.totals()[&0].ways, n(1));
    assert_eq!(c.totals()[&500].ways, n(100));
    assert_eq!(c.average_shown(2), "50000.00");
}

#[test]
fn beyond_counting_one_total_at_a_time_totals_are_counted_in_bins() {
    let c = count("100d[wide]");
    assert!(c.binned(), "counted exactly");
    assert!(!c.exact());
    assert_eq!((c.least(), c.most()), (100, Some(40_000)));
    // Each chance a range which holds the truth: at least the least is all
    // of it, at most the most too, and the bins add up to no more.
    let all = c.at_least(100);
    assert!(all.ways == c.ways && all.exact());
    assert_eq!(c.at_most(40_000).ways, c.ways);
    let low: BigUint = c.totals().values().map(|ch| ch.ways.clone()).sum();
    let high: BigUint = c.totals().values().map(|ch| &ch.ways + &ch.maybe).sum();
    assert!(low <= c.ways && c.ways <= high);
    // The average is exact, as no die is kept: 100 x (1 + 80200) / 401.
    assert_eq!(c.average.0, c.average.1);
    assert_eq!(c.average_shown(2), "20000.25");
}

#[test]
fn too_many_results_say_so() {
    let e = match Chances::of("100d[three]", Some(&game())) {
        Ok(c) => panic!("counted {} results", c.falls.len()),
        Err(e) => e,
    };
    assert!(matches!(e, Uncountable::TooMany(_)), "{e}");
    assert!(e.to_string().contains("no chance is given"), "{e}");
}

#[test]
fn dice_which_subtract() {
    let g = game();
    let parts = [
        Part {
            dice: Dice::parse("1d20").unwrap(),
            negative: false,
        },
        Part {
            dice: Dice::parse("1d[omen]").unwrap(),
            negative: true,
        },
    ];
    let c = Chances::of_parts(&parts, Some(&g)).unwrap();
    assert_eq!(c.notation, "1d20 - 1d[omen]");
    assert_eq!((c.least(), c.most()), (-5, Some(19)));
    assert_eq!(c.ways, n(120));
    assert_eq!(c.totals()[&19].ways, n(1));
    assert_eq!(c.average_shown(2), "7.00");
    // A die which subtracts still shows its skull.
    assert_eq!(c.symbol("skull").unwrap()[&1].ways, n(20));
    assert_eq!(c.symbols, ["skull"]);
}
/// Every way `notation` can fall, one by one, kept as the engine keeps.
fn listed(notation: &str, game: &GameDefinition, symbols: &[String]) -> BTreeMap<Fall, BigUint> {
    let dice = Dice::parse(notation).unwrap();
    let mut out: BTreeMap<Fall, BigUint> = BTreeMap::new();
    let faces: Vec<Vec<Face>> = dice
        .terms
        .iter()
        .flat_map(|t| {
            let f: Vec<Face> = match &t.sides {
                Sides::Numbered(m) => (1..=*m)
                    .map(|v| Face {
                        value: Some(i64::from(v)),
                        symbols: vec![],
                    })
                    .collect(),
                Sides::Named(name) => game.die_faces(name).unwrap().to_vec(),
            };
            std::iter::repeat_n(f, t.count as usize)
        })
        .collect();
    let mut at = vec![0usize; faces.len()];
    loop {
        let mut fall = Fall {
            total: 0,
            symbols: vec![0; symbols.len()],
        };
        let mut i = 0;
        for t in &dice.terms {
            let shown: Vec<&Face> = (i..i + t.count as usize)
                .map(|d| &faces[d][at[d]])
                .collect();
            let numbers: Vec<i64> = shown.iter().map(|f| f.value.unwrap_or(0)).collect();
            for (f, kept) in shown.iter().zip(t.kept(&numbers)) {
                if !kept {
                    continue;
                }
                fall.total += f.value.unwrap_or(0);
                for s in &f.symbols {
                    let k = symbols.iter().position(|x| x == s).unwrap();
                    fall.symbols[k] += 1;
                }
            }
            i += t.count as usize;
        }
        *out.entry(fall).or_default() += 1u32;
        // The next way, as an odometer.
        let mut d = 0;
        loop {
            if d == at.len() {
                return out;
            }
            at[d] += 1;
            if at[d] < faces[d].len() {
                break;
            }
            at[d] = 0;
            d += 1;
        }
    }
}

#[test]
fn counting_agrees_with_every_way_listed() {
    let g = game();
    for notation in [
        "3d6",
        "2d6 + 1d4",
        "3d6kh2",
        "4d4kl2",
        "3d[mixed]kh2",
        "3d[mixed]kl1 + 1d4",
        "2d[ability] + 2d[omen]",
        "3d[omen]kh2 + 1d[ability]",
        "0d6 + 2d[mixed]",
        "4d[fate] + 1d[mixed]kh1",
    ] {
        let c = Chances::of(notation, Some(&g)).unwrap();
        let by_one = listed(notation, &g, &c.symbols);
        let all: BigUint = by_one.values().sum();
        assert_eq!(c.ways, all, "{notation}");
        assert_eq!(c.falls, by_one, "{notation}");
        assert_eq!(c.beyond, n(0), "{notation}");
        // The average, from the ways listed.
        let sum: i64 = by_one
            .iter()
            .map(|(f, w)| f.total * i64::try_from(w.clone()).unwrap())
            .sum();
        let average = c.average.0.numerator.clone() * num_bigint::BigInt::from(all);
        assert_eq!(
            average,
            num_bigint::BigInt::from(sum) * num_bigint::BigInt::from(c.average.0.denominator),
            "{notation}"
        );
    }
}

/// The six dice of a game with symbol dice, face by face. A triumph also counts as a success,
/// and a despair as a failure, as the rules say, so those faces show both.
const NARRATIVE: &str = r#"
system "narrative" {
  name    = "Narrative"
  version = "1"
}
entity_type "being" {}

symbol "success" {}
symbol "advantage" {}
symbol "triumph" {}
symbol "failure" {}
symbol "threat" {}
symbol "despair" {}

die "boost" {
  faces = [[], [], [success], [success, advantage], [advantage, advantage], [advantage]]
}
die "ability" {
  faces = [[], [success], [success], [success, success], [advantage], [advantage], [success, advantage], [advantage, advantage]]
}
die "proficiency" {
  faces = [[], [success], [success], [success, success], [success, success], [advantage], [success, advantage], [success, advantage], [success, advantage], [advantage, advantage], [advantage, advantage], [triumph, success]]
}
die "setback" {
  faces = [[], [], [failure], [failure], [threat], [threat]]
}
die "difficulty" {
  faces = [[], [failure], [failure, failure], [threat], [threat], [threat], [threat, threat], [failure, threat]]
}
die "challenge" {
  faces = [[], [failure], [failure], [failure, failure], [failure, failure], [threat], [threat], [failure, threat], [failure, threat], [threat, threat], [threat, threat], [despair, failure]]
}
"#;

#[test]
fn symbol_dice() {
    let g = match charming_rpg_dsl::load_sources(&[("narrative.charmrpg", NARRATIVE)], false) {
        Ok(g) => g,
        Err(f) => panic!("{}", f.render()),
    };
    let ways =
        |c: &BTreeMap<i64, charming_rpg_engine::chances::Chance>, at_least: i64| -> BigUint {
            c.iter()
                .filter(|(n, _)| **n >= at_least)
                .map(|(_, ch)| ch.ways.clone())
                .sum()
        };

    // An ability die against a difficulty die, by hand: the ability die
    // shows 0, 1 or 2 successes 4, 3 and 1 ways in 8, and the difficulty
    // die 0, 1 or 2 failures 5, 2 and 1 ways. More successes than
    // failures: 3 x 5 + 1 x 5 + 1 x 2 = 22 ways in 64.
    let c = Chances::of("1d[ability] + 1d[difficulty]", Some(&g)).unwrap();
    assert!(!c.numbered);
    assert_eq!(
        c.symbols,
        ["success", "advantage", "failure", "threat"],
        "in the game's order, those the dice show"
    );
    let net = c.less("success", "failure");
    assert_eq!((ways(&net, 1), c.ways.clone()), (n(22), n(64)));
    // As many as each other: 4 x 5 + 3 x 2 + 1 x 1 = 27 ways in 64.
    assert_eq!(c.less("success", "failure")[&0].shown(2), "42.19%");

    // A triumph is one face in 12, so at least one in two proficiency
    // dice is 1 - (11/12)^2 = 23 in 144.
    let c = Chances::of("2d[proficiency]", Some(&g)).unwrap();
    assert_eq!(c.symbol_at_least("triumph", 1).ways, n(23));

    // A mixed pool, against every way it can fall.
    let pool =
        "2d[ability] + 1d[proficiency] + 1d[boost] + 1d[difficulty] + 1d[challenge] + 1d[setback]";
    let c = Chances::of(pool, Some(&g)).unwrap();
    let by_one = listed(pool, &g, &c.symbols);
    assert_eq!(c.ways, n(8 * 8 * 12 * 6 * 8 * 12 * 6));
    assert_eq!(c.falls, by_one);

    // A large pool is counted exactly, quickly.
    let c = Chances::of(
        "5d[proficiency] + 5d[challenge] + 3d[boost] + 3d[setback]",
        Some(&g),
    )
    .unwrap();
    assert!(c.exact());
    assert_eq!(c.ways, n(12).pow(10) * n(6).pow(6));
}

#[test]
fn a_report_draws_at_most_120_bars() {
    use charming_rpg_dsl::decimal::Decimal;
    use charming_rpg_engine::chances::{MOST_BARS, Report};
    // 1d20 + 5: the numbers move every total.
    let c = count("1d20");
    let five = Decimal::from_int(5).unwrap();
    let r = Report::of(&c, five, None);
    assert_eq!((r.least.as_str(), r.most.as_deref()), ("6", Some("25")));
    assert_eq!(r.average.shown, "15.50");
    assert_eq!(r.bars.len(), 20);
    assert_eq!(
        (r.bars[0].label.as_str(), r.bars[0].chance.shown.as_str()),
        ("6", "5.00%")
    );
    // 17 thrown is 12 on the die: at least it 9 in 20.
    let at = Report::at(&c, five, Decimal::from_int(17).unwrap());
    assert_eq!(at.at_least.shown, "45.00%");
    assert_eq!(at.at_most.shown, "60.00%");

    // 100d100's 9901 totals, in bars of whole totals.
    let c = count("100d100");
    let r = Report::of(&c, Decimal::ZERO, None);
    assert!(r.bars.len() as i64 <= MOST_BARS, "{}", r.bars.len());
    assert_eq!(r.bar_width, 83);
    assert_eq!(r.bars[0].label, "100-182");
    let all: u32 = r.bars.iter().map(|b| b.chance.low).sum();
    assert!((9_990..=10_010).contains(&all), "{all}");
    assert_eq!(r.bars[0].at_least.shown, "100.00%");
}
