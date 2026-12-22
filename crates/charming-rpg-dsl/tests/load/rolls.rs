//! Rolls, dice and modifiers.

use super::*;

const ROLL: &str = "  roll \"r\" {\n    dice = \"1d20\"\n  }\n";

/// BASE with a roll added to the punch action.
fn with_roll(roll: &str) -> String {
    BASE.replace("  actor = being\n", &format!("  actor = being\n{roll}"))
}

fn roll_errors(text: &str) -> String {
    match load_sources(&[("test.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn rolls_load() {
    assert_eq!(roll_errors(&with_roll(ROLL)), "");
}

#[test]
fn bad_dice_notation_is_reported() {
    let out = roll_errors(&with_roll(&ROLL.replace("1d20", "1d20x")));
    assert!(out.contains("is not dice notation"), "{out}");
    let out = roll_errors(&with_roll(&ROLL.replace("1d20", "1d20+2")));
    assert!(out.contains("add numbers in an expression"), "{out}");
    let out = roll_errors(&with_roll(&ROLL.replace("1d20", "200d6")));
    assert!(out.contains("from 1 to 100 dice can be rolled"), "{out}");
}

/// Dice and symbols a game declares (see Dice in docs/dsl/dice.md).
const DICE: &str = r#"
symbol "success" {}
symbol "threat" {}
die "fate" {
  faces = [-1, -1, 0, 0, 1, 1]
}
die "ability" {
  faces = [[], [success], [success, threat], [threat, threat]]
}
die "omen" {
  faces = [{ value = 1, symbols = [threat] }, 2, 3]
}
"#;

fn dice_errors(roll: &str) -> String {
    roll_errors(&format!("{DICE}{}", with_roll(roll)))
}

#[test]
fn declared_dice_load() {
    for roll in [
        "  roll \"r\" {\n    dice = \"4d[fate] + 2d[ability] + 1d[omen]!\"\n    succeeds = this.symbols.success > this.symbols.threat\n  }\n",
        "  roll \"r\" {\n    term \"a\" {\n      dice = \"1d8!!\"\n    }\n    term \"b\" {\n      dice = \"1d6!!\"\n    }\n    succeeds = max(this.terms.a.total, this.terms.b.total) >= 4 && this.terms.b.symbols.threat == 0\n  }\n",
    ] {
        assert_eq!(dice_errors(roll), "", "{roll}");
    }
}

/// A die only the rules throw is kept out of the dice tray, and is thrown
/// as any other; one which says nothing is offered.
#[test]
fn a_die_says_whether_the_tray_offers_it() {
    let text = format!(
        "{DICE}die \"steady\" {{\n  faces = [3, 3, 3, 4]\n  tray  = false\n}}\n{}",
        with_roll("  roll \"r\" {\n    dice = \"1d[steady]\"\n  }\n")
    );
    let defs = load_sources(&[("test.charmrpg", &text)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let tray = |name: &str| defs.dice.iter().find(|d| d.name == name).unwrap().tray;
    assert!(!tray("steady"));
    assert!(tray("fate"));
    let bad = format!(
        "{DICE}die \"steady\" {{\n  faces = [3, 4]\n  tray  = \"no\"\n}}\n{}",
        with_roll(ROLL)
    );
    assert!(
        roll_errors(&bad).contains("expected `true` or `false`"),
        "{}",
        roll_errors(&bad)
    );
}

#[test]
fn declared_dice_are_checked() {
    let cases = [
        ("dice = \"1d[luck]\"", "no die called `luck`"),
        ("dice = \"2d[ability]kh1\"", "no numbers"),
        ("dice = \"1d[ability]!\"", "no numbers"),
        ("dice = \"1d6!>=1\"", "never stop"),
        ("dice = \"1d[fate]!>=-1\"", "never stop"),
        (
            "dice = \"1d6\"\n    succeeds = this.symbols.luck > 0",
            "luck",
        ),
    ];
    for (dice, expected) in cases {
        let out = dice_errors(&ROLL.replace("dice = \"1d20\"", dice));
        assert!(out.contains(expected), "{dice}: {out}");
    }
    let both = ROLL.replace(
        "dice = \"1d20\"",
        "dice = \"1d20\"\n    term \"a\" {\n      dice = \"1d6\"\n    }",
    );
    let out = dice_errors(&both);
    assert!(out.contains("has both `dice` and `term` blocks"), "{out}");
    let neither = ROLL.replace("dice = \"1d20\"", "tags = []");
    let out = dice_errors(&neither);
    assert!(
        out.contains("needs `dice`, `term` blocks, or a `table` to roll on"),
        "{out}"
    );
    let term = ROLL.replace(
        "dice = \"1d20\"",
        "term \"a\" {\n      dice = \"1d6\"\n    }\n    succeeds = this.terms.b.total > 3",
    );
    let out = dice_errors(&term);
    assert!(out.contains("`b`"), "{out}");
    // The old form says what to write instead (see A roll's parts in docs/dsl/rolls.md).
    let old = ROLL.replace("dice = \"1d20\"", "terms {\n      a = \"1d6\"\n    }");
    let out = dice_errors(&old);
    assert!(out.contains("writes its terms as `term` blocks"), "{out}");
    // A term needs dice, and a name only once.
    let twice = ROLL.replace(
        "dice = \"1d20\"",
        "term \"a\" {\n      dice = \"1d6\"\n    }\n    term \"a\" {\n      dice = 2\n    }",
    );
    let out = dice_errors(&twice);
    assert!(out.contains("already has a term called `a`"), "{out}");
    let bare = ROLL.replace("dice = \"1d20\"", "term \"a\" {\n      tags = []\n    }");
    let out = dice_errors(&bare);
    assert!(out.contains("term `a` of roll `r` needs `dice`"), "{out}");
}

/// A roll's parts: terms with tags, a term which is a number, and the tags
/// a modifier's or `add_to_roll`'s part has (see A roll's parts in docs/dsl/rolls.md).
const PARTS: &str = r#"
roll_tag "fire" {}
roll_tag "cold" {}
roll_modifier "hot" {
  applies_to = being
  rolls      = [fire]
  add        = "1d4"
  tags       = [fire]
}
rule "chill" {
  on    = engine.roll_made
  rolls = [cold]
  effect "add_to_roll" {
    roll = trigger.roll
    add  = 2
    tags = [roll_tag.cold]
  }
}
"#;

fn parts_errors(roll: &str) -> String {
    roll_errors(&format!("{PARTS}{}", with_roll(roll)))
}

#[test]
fn parts_load() {
    let roll = "  roll \"r\" {\n    term \"a\" {\n      dice = \"1d6\"\n      tags = [fire]\n    }\n    term \"b\" {\n      dice = -2\n      tags = [roll_tag_named(\"cold\")]\n    }\n    succeeds = length(this.parts) > 0 && length(this.terms.a.tags) == 1\n  }\n";
    assert_eq!(parts_errors(roll), "");
}

#[test]
fn parts_are_checked() {
    let cases = [
        // A term is notation or a number
        ("term \"a\" {\n      dice = true\n    }", "or a number"),
        // Tags must be declared
        (
            "term \"a\" {\n      dice = 1\n      tags = [ice]\n    }",
            "ice",
        ),
        (
            "term \"a\" {\n      dice = 1\n      tags = [\"fire\"]\n    }",
            "roll tag",
        ),
        // A name written in the call must be a declared tag
        (
            "term \"a\" {\n      dice = 1\n      tags = [roll_tag_named(\"ice\")]\n    }",
            "there is no roll tag called `ice`",
        ),
    ];
    for (roll, expected) in cases {
        let out = parts_errors(&ROLL.replace("dice = \"1d20\"", roll));
        assert!(out.contains(expected), "{roll}: {out}");
    }
    // A flag adds no part, so takes no tags
    let flagged =
        PARTS.replace("add        = \"1d4\"", "flag       = lucky") + "roll_flag \"lucky\" {}\n";
    let out = roll_errors(&format!("{flagged}{}", with_roll(ROLL)));
    assert!(out.contains("has `tags` but no `add`"), "{out}");
}

#[test]
fn faces_are_checked() {
    for (faces, expected) in [
        ("[1]", "needs two faces or more"),
        ("[1, luck]", "written as a list, even one: `[luck]`"),
        ("[1, [luck]]", "luck"),
        ("[1, 1.5]", "whole number from -1000 to 1000"),
        ("[1, 2000]", "whole number from -1000 to 1000"),
        ("[1, [\"success\"]]", "named, not written as text"),
        ("[1, { value = 2, colour = 3 }]", "a face has no `colour`"),
        ("1", "must be a list"),
    ] {
        let text = DICE.replace("[-1, -1, 0, 0, 1, 1]", faces);
        let out = roll_errors(&format!("{text}{}", with_roll(ROLL)));
        assert!(out.contains(expected), "{faces}: {out}");
    }
}

#[test]
fn rolls_are_not_available_before_the_action_is_chosen() {
    for (place, text) in [
        ("label", with_roll(ROLL).replace("  label = \"Punch\"", "  label = \"Punch ${roll.r.total}\"")),
        ("when", with_roll(ROLL).replace("  actor = being\n", "  actor = being\n  when  = roll.r.total > 1\n")),
        (
            "require",
            with_roll(ROLL).replace(
                "  actor = being\n",
                "  actor = being\n  require {\n    condition = roll.r.total > 1\n    reason    = \"No\"\n  }\n",
            ),
        ),
    ] {
        let out = roll_errors(&text);
        // `when` decides whether the action is listed at all, so it knows
        // nothing of rolls; `label` and `require` know only their flags.
        if place == "when" {
            assert!(out.contains("unknown name `roll`") && out.contains("but not in `when`"), "{place}: {out}");
        } else {
            assert!(out.contains("`total` is not known before the roll") && out.contains("only a roll's `flags` are known"), "{place}: {out}");
        }
    }
    // A roll's flags are known when actions are listed (see Let values before and after rolls in docs/dsl/actions.md).
    let text = with_roll(ROLL).replace(
        "  label = \"Punch\"",
        "  label = \"Punch${roll.r.flags.advantage > 0 ? \" (advantage)\" : \"\"}\"",
    );
    assert_eq!(
        roll_errors(&format!("{text}roll_flag \"advantage\" {{}}\n")),
        ""
    );
    // Only a declared flag can be read.
    let out = roll_errors(&format!("{text}roll_flag \"advantages\" {{}}\n"));
    assert!(out.contains("unknown name `advantage`"), "{out}");
    assert!(out.contains("did you mean `advantages`?"), "{out}");
    // In effects, rolls can be used.
    let text = with_roll(ROLL).replace("by        = -1", "by        = -roll.r.total");
    assert_eq!(roll_errors(&text), "");
}

#[test]
fn roll_tags_are_declared_names() {
    let tagged = |tags: &str| {
        roll_errors(&format!(
            "{}roll_tag \"skill\" {{}}\n",
            with_roll(&ROLL.replace(
                "    dice = \"1d20\"\n",
                &format!("    dice = \"1d20\"\n    tags = {tags}\n"),
            ))
        ))
    };
    assert_eq!(tagged("[skill]"), "");
    assert_eq!(tagged("concat([skill], [roll_tag.skill])"), "");
    let out = tagged("[\"skill\"]");
    assert!(
        out.contains("a roll tag is named, not written as text"),
        "{out}"
    );
    assert!(
        out.contains("declare it with `roll_tag \"skill\" {}`"),
        "{out}"
    );
    let out = tagged("[skil]");
    assert!(out.contains("unknown roll tag `skil`"), "{out}");
    assert!(out.contains("did you mean `skill`?"), "{out}");
    let out = tagged("[1]");
    assert!(out.contains("expected a roll tag"), "{out}");
    let out = tagged("[roll_tag.skil]");
    assert!(out.contains("unknown roll tag `skil`"), "{out}");
}

#[test]
fn keep_notation_is_checked() {
    let out = roll_errors(&with_roll(&ROLL.replace("1d20", "2d20kh3")));
    assert!(out.contains("keeps 3 of 2 dice"), "{out}");
    assert_eq!(
        roll_errors(&with_roll(&ROLL.replace("1d20", "2d20kh1"))),
        ""
    );
}

#[test]
fn values_needing_a_roll_cannot_be_used_before_it() {
    let lets = "  let {\n    hit = roll.r.total > 10\n  }\n";
    let text = with_roll(&format!("{ROLL}{lets}"))
        .replace("  label = \"Punch\"", "  label = \"Punch ${let.hit}\"");
    let out = roll_errors(&text);
    assert!(
        out.contains("`hit` uses roll `r`, so it is only worked out after the roll"),
        "{out}"
    );
    // A value which does not need a roll can be used in the label.
    let lets = "  let {\n    chance = self.STR + 1\n  }\n";
    let text = with_roll(&format!("{ROLL}{lets}")).replace(
        "  label = \"Punch\"",
        "  label = \"Punch (${let.chance}%)\"",
    );
    assert_eq!(roll_errors(&text), "");
}

fn modifier(body: &str) -> String {
    format!(
        "{BASE}\nroll_tag \"attack\" {{}}\nroll_flag \"advantage\" {{}}\nroll_modifier \"m\" {{\n{body}}}\n"
    )
}

#[test]
fn roll_modifiers_load_and_are_checked() {
    let good = "  applies_to = being\n  rolls      = [attack]\n  flag       = advantage\n";
    assert_eq!(roll_errors(&modifier(good)), "");
    let out = roll_errors(&modifier("  applies_to = being\n  rolls      = [attack]\n"));
    assert!(
        out.contains("needs `flag`, `add`, `scale` or `at_least`"),
        "{out}"
    );
    let out = roll_errors(&modifier(&good.replace(
        "  flag       = advantage\n",
        "  flag = advantage\n  add  = 1\n",
    )));
    assert!(out.contains("and not both `flag` and `add`"), "{out}");
    let out = roll_errors(&modifier(&format!("{good}  holder = \"nearby\"\n")));
    assert!(
        out.contains("`holder` must be \"rolling\" or \"rolled_against\""),
        "{out}"
    );
    let out = roll_errors(&modifier(&good.replace("being", "bein")));
    assert!(out.contains("unknown entity type `bein`"), "{out}");
    let out = roll_errors(&modifier(
        &good.replace("  flag       = advantage\n", "  add = \"1d20x\"\n"),
    ));
    assert!(out.contains("is not dice notation"), "{out}");
    let out = roll_errors(&modifier(&format!("{good}  when = self.STR\n")));
    assert!(out.contains("`when` must be true or false"), "{out}");
    let out = roll_errors(&modifier(&good.replace("[attack]", "[\"attack\"]")));
    assert!(
        out.contains("a roll tag is named, not written as text"),
        "{out}"
    );
    let out = roll_errors(&modifier(&good.replace("= advantage", "= advantag")));
    assert!(out.contains("unknown roll flag `advantag`"), "{out}");
}
