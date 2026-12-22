//! Which options a `choose` step offers at all, with `where`, a step which
//! takes all it offers, with `all`, and what a step has chosen until the
//! player chooses, with `default` (see Choice processes in docs/dsl/choice-processes.md), in a
//! small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, DraftError, Request};

const SYSTEM: &str = r#"
system "stall" {
  name    = "Stall"
  version = "1"
}
entity_type "hero" {
  attribute "WITS" {
    type    = number
    default = 2
  }
  slot "path" {
    holds = path
  }
  container "pack" {
    holds = ware
  }
}
entity_type "path" {
  attribute "KEY" {
    type    = string
    default = ""
  }
}
definition "witch" {
  type        = path
  name        = "Witch"
  description = "Charms."
  KEY         = "witch"
}
definition "tinker" {
  type        = path
  name        = "Tinker"
  description = "Gadgets."
  KEY         = "tinker"
}
entity_type "ware" {
  attribute "FOR_SALE" {
    type    = bool
    default = true
  }
  attribute "PATH" {
    type    = string
    default = ""
  }
  attribute "KIND" {
    type    = string
    default = "tool"
  }
  attribute "COST" {
    type    = number
    default = 0.5
  }
}
definition "rope" {
  type        = ware
  name        = "Rope"
  description = "Long."
}
definition "crown" {
  type        = ware
  name        = "Crown"
  description = "The king's."
  FOR_SALE    = false
  KIND        = "treasure"
}
definition "broom" {
  type        = ware
  name        = "Broom"
  description = "For a witch."
  PATH        = "witch"
  KIND        = "kit"
}
definition "spanner" {
  type        = ware
  name        = "Spanner"
  description = "For a tinker."
  PATH        = "tinker"
  KIND        = "kit"
}
definition "badge" {
  type        = ware
  name        = "Badge"
  description = "Given, not sold."
  FOR_SALE    = false
  KIND        = "kit"
}
entity_type "charm" {
  ability {
    holder = hero
    label  = "Charms"
    ready {
      label = "Ready"
      limit = holder.WITS
    }
  }
  attribute "PATH" {
    type    = string
    default = "witch"
  }
}
definition "warding" {
  type        = charm
  name        = "Warding"
  description = "Keep harm off."
}
definition "finding" {
  type        = charm
  name        = "Finding"
  description = "Find what is lost."
}
definition "mending" {
  type        = charm
  name        = "Mending"
  description = "Mend a break."
}
definition "spark" {
  type        = charm
  name        = "Spark"
  description = "Light a fire."
  PATH        = "tinker"
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "charms" {
      label = "Charms"
      abilities "charms" {
        kind = charm
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_sheet
  budget "coin" {
    label = "Coin"
    short = "To buy wares."
    unit  = "pound"
    total = 2
    show  = this.amount < 1 ? "${this.amount * 10} pence" : "${this.amount} pounds"
  }
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "path" {
    kind  = "choose"
    label = "Path"
    short = "Choose one."
    from  = path
    to    = self.path
    min   = 1
  }
  step "wares" {
    kind      = "choose"
    label     = "Wares"
    short     = "Choose up to two."
    from      = ware
    to        = self.pack
    max       = 2
    filter_by = this.option.KIND
    cost      = { coin = this.option.COST }
    where     = this.option.FOR_SALE && (this.option.PATH == "" || this.option.PATH == self.path.KEY)
  }
  step "kit" {
    kind  = "choose"
    label = "Kit"
    short = "What everyone has."
    from  = ware
    to    = self.pack
    all   = true
    where = !this.option.FOR_SALE && this.option.KIND == "kit"
  }
  step "charms" {
    kind   = "choose"
    label  = "Charms"
    short  = "Every charm of your path."
    from   = charm
    source = self.path
    all    = true
    where  = this.option.PATH == self.path.KEY
    require {
      condition = !is_a(this.option, definition.mending)
      reason    = "Mending is learnt later."
    }
  }
  step "ready" {
    kind  = "choose"
    label = "Ready charms"
    short = "Choose one to have ready."
    from  = charm
    ready = true
    min   = 1
  }
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn pick(
    game: &GameDefinition,
    d: &mut Draft,
    step: &str,
    chosen: &[&str],
) -> Result<(), DraftError> {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen }).map(|_| ())
}

fn listed(game: &GameDefinition, d: &Draft, step: &str) -> Vec<(String, Option<String>)> {
    draft::options(game, d, step, None, None, 1)
        .unwrap()
        .options
        .into_iter()
        .map(|o| (o.id, o.unavailable))
        .collect()
}

fn witch(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    pick(game, &mut d, "path", &["witch"]).unwrap();
    d
}

#[test]
fn what_is_not_offered_is_not_listed() {
    let game = game();
    let mut d = witch(&game);
    // Not the crown, which is not for sale, nor the tinker's spanner
    assert_eq!(
        listed(&game, &d, "wares"),
        [("rope".to_string(), None), ("broom".to_string(), None)]
    );
    // Its group is not offered either
    let view = draft::view(&game, &d).unwrap();
    let wares = view.steps.iter().find(|s| s.id == "wares").unwrap();
    assert_eq!(wares.groups, ["tool", "kit"]);
    // And it cannot be chosen
    let refused = pick(&game, &mut d.clone(), "wares", &["crown"]);
    assert!(
        matches!(&refused, Err(DraftError::Refused(r)) if r.contains("not an option")),
        "{refused:?}"
    );
    pick(&game, &mut d, "wares", &["rope", "broom"]).unwrap();

    // What an earlier change stops offering is taken off, and the change
    // says so (see Changing your mind in docs/engine/characters.md)
    let taken = draft::choose(
        &game,
        &mut d,
        "path",
        &Request::Picked {
            chosen: vec!["tinker".to_string()],
        },
    )
    .unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].chosen, ["Broom"]);
    assert_eq!(
        listed(&game, &d, "wares"),
        [("rope".to_string(), None), ("spanner".to_string(), None)]
    );
    let problems = |d: &Draft| -> Vec<String> {
        draft::view(&game, d)
            .unwrap()
            .problems
            .into_iter()
            .filter(|p| p.step == "wares")
            .map(|p| p.text)
            .collect()
    };
    assert!(problems(&d).is_empty());
    pick(&game, &mut d, "wares", &["rope", "spanner"]).unwrap();
    assert!(problems(&d).is_empty());
}

#[test]
fn a_step_taking_all_learns_what_it_offers_without_asking() {
    let game = game();
    let mut d = witch(&game);
    // Not a step the player goes through
    let view = draft::view(&game, &d).unwrap();
    let steps: Vec<&str> = view.steps.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(steps, ["name", "path", "wares", "ready", "review"]);
    // Every witch's charm but Mending, which its requirement keeps out, to
    // choose which is ready
    assert_eq!(
        listed(&game, &d, "ready"),
        [("warding".to_string(), None), ("finding".to_string(), None)]
    );
    pick(&game, &mut d, "ready", &["finding"]).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    let charms: Vec<(&str, Option<&str>)> = done
        .items
        .iter()
        .filter(|i| i.holder == "charm")
        .map(|i| (i.definition.as_str(), i.from.as_deref()))
        .collect();
    assert_eq!(
        charms,
        [("finding", Some("path")), ("warding", Some("path"))]
    );

    // Another path learns its charms instead
    pick(&game, &mut d, "path", &["tinker"]).unwrap();
    assert_eq!(listed(&game, &d, "ready"), [("spark".to_string(), None)]);
}

/// A step's `default` is chosen until the player chooses: a kit's shield
/// on the arm, so pressing Next does not leave it in the pack (a play-test of a fifth edition game). It is worked out again as
/// the draft changes, and choosing none replaces it.
#[test]
fn a_steps_default_is_chosen_until_the_player_chooses() {
    let text = SYSTEM.replace(
        "    where     = this.option.FOR_SALE && (this.option.PATH == \"\" || this.option.PATH == self.path.KEY)\n",
        "    where     = this.option.FOR_SALE && (this.option.PATH == \"\" || this.option.PATH == self.path.KEY)\n    default   = this.option.PATH == self.path.KEY\n",
    );
    assert_ne!(text, SYSTEM, "test setup");
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let chosen = |d: &Draft| -> Vec<String> {
        let view = draft::view(&game, d).unwrap();
        view.steps
            .into_iter()
            .find(|s| s.id == "wares")
            .and_then(|s| s.chosen)
            .unwrap()
    };
    // What finishing puts in the pack, once a charm is readied
    let packed = |d: &Draft| -> Vec<String> {
        let mut d = d.clone();
        let charm = listed(&game, &d, "ready")[0].0.clone();
        pick(&game, &mut d, "ready", &[charm.as_str()]).unwrap();
        let mut held: Vec<String> = draft::finish(&game, &d)
            .unwrap()
            .items
            .into_iter()
            .filter(|i| i.holder == "pack")
            .map(|i| i.definition)
            .collect();
        held.sort();
        held
    };
    let mut d = witch(&game);
    // The witch's broom, though nothing was chosen, and it is had
    assert_eq!(chosen(&d), ["broom"]);
    assert!(!d.choices.contains_key("wares"));
    assert_eq!(packed(&d), ["badge", "broom"]);
    // Another path, another default, and nothing to take off
    let taken = draft::choose(
        &game,
        &mut d,
        "path",
        &Request::Picked {
            chosen: vec!["tinker".to_string()],
        },
    )
    .unwrap();
    assert!(taken.is_empty(), "{taken:?}");
    assert_eq!(chosen(&d), ["spanner"]);
    // Choosing none is a choice, which the default does not undo
    pick(&game, &mut d, "wares", &[]).unwrap();
    assert!(chosen(&d).is_empty());
    assert_eq!(packed(&d), ["badge"]);
    pick(&game, &mut d, "path", &["witch"]).unwrap();
    assert!(chosen(&d).is_empty());
}

fn errors(replace: &str, with: &str) -> String {
    let text = SYSTEM.replace(replace, with);
    assert_ne!(text, SYSTEM, "{replace} is not in the system");
    match charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn where_and_all_are_checked() {
    // Only a `choose` step has them
    let e = errors(
        "    attribute = self.name\n",
        "    attribute = self.name\n    where     = true\n",
    );
    assert!(
        e.contains("only a `choose` or `advance` or `forget` step has it"),
        "{e}"
    );
    // Readying all
    let e = errors("    ready = true\n", "    ready = true\n    all   = true\n");
    assert!(e.contains("has `all` and `ready`"), "{e}");
    // Only a step choosing what to place, not taking all, has `default`
    let e = errors(
        "    all   = true\n    where = !this.option.FOR_SALE",
        "    all   = true\n    default = true\n    where = !this.option.FOR_SALE",
    );
    assert!(
        e.contains("has `default`, which only a step choosing things to place"),
        "{e}"
    );
    let e = errors(
        "    ready = true\n",
        "    ready = true\n    default = true\n",
    );
    assert!(e.contains("has `default`"), "{e}");
    // What `default` reads is checked as `where` is
    let e = errors(
        "    where     = this.option.FOR_SALE && (",
        "    default   = this.option.FOR_SAEL\n    where     = this.option.FOR_SALE && (",
    );
    assert!(e.contains("FOR_SAEL"), "{e}");
    // What `where` reads is checked as a requirement is
    let e = errors(
        "    where     = this.option.FOR_SALE",
        "    where     = this.option.FOR_SAEL",
    );
    assert!(e.contains("FOR_SAEL"), "{e}");
    // Only a step taking all, into a slot or container, has `count`
    let e = errors(
        "    max       = 2\n",
        "    max       = 2\n    count     = 2\n",
    );
    assert!(
        e.contains("has `count`, which only a step with `all`"),
        "{e}"
    );
    let e = errors(
        "    source = self.path\n    all    = true\n",
        "    source = self.path\n    all    = true\n    count  = 2\n",
    );
    assert!(
        e.contains("has `count`, which only a step with `all`"),
        "{e}"
    );
    // And what it reads is checked
    let e = errors(
        "    all   = true\n",
        "    all   = true\n    count = this.option.CUONT\n",
    );
    assert!(e.contains("CUONT"), "{e}");
}

#[test]
fn a_step_taking_all_takes_as_many_of_each_as_its_count_says() {
    // A kit of a witch's wits in badges: each a thing of its own
    let text = SYSTEM.replace(
        "    all   = true\n",
        "    all   = true\n    count = is_a(this.option, definition.badge) ? self.WITS : 1\n",
    );
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut d = witch(&game);
    pick(&game, &mut d, "wares", &["rope"]).unwrap();
    pick(&game, &mut d, "ready", &["warding"]).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    let pack: Vec<&str> = done
        .items
        .iter()
        .filter(|i| i.holder == "pack")
        .map(|i| i.definition.as_str())
        .collect();
    assert_eq!(pack, ["rope", "badge", "badge"]);

    // None of it, with a count of 0
    let text = SYSTEM.replace("    all   = true\n", "    all   = true\n    count = 0\n");
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut d = witch(&game);
    pick(&game, &mut d, "ready", &["warding"]).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    assert!(done.items.iter().all(|i| i.holder != "pack"));
}

#[test]
fn a_budget_writes_its_amounts_as_it_says() {
    let game = game();
    let mut d = witch(&game);
    let costs: Vec<Option<String>> = draft::options(&game, &d, "wares", None, None, 1)
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.cost)
        .collect();
    assert_eq!(
        costs,
        [Some("5 pence".to_string()), Some("5 pence".to_string())]
    );
    pick(&game, &mut d, "wares", &["rope"]).unwrap();
    let view = draft::view(&game, &d).unwrap();
    let coin = &view.budgets[0];
    assert_eq!(coin.left, "1.5");
    assert_eq!(coin.left_shown.as_deref(), Some("1.5 pounds"));
    assert_eq!(coin.total_shown.as_deref(), Some("2 pounds"));
    // What a choice would leave is written the same way
    let request = Request::Picked {
        chosen: vec!["rope".into(), "broom".into()],
    };
    let preview = draft::preview(&game, &d, "wares", &request).unwrap();
    assert_eq!(
        preview.budgets,
        [("coin".to_string(), "1 pounds".to_string())]
    );
}

#[test]
fn two_steps_fill_one_container_and_count_only_their_own() {
    let game = game();
    let mut d = witch(&game);
    // The kit's badge is not one of the two wares, nor paid for
    pick(&game, &mut d, "wares", &["rope", "broom"]).unwrap();
    let view = draft::view(&game, &d).unwrap();
    assert!(
        view.problems.iter().all(|p| p.step != "wares"),
        "{:?}",
        view.problems
    );
    assert_eq!(view.budgets[0].left, "1");
    pick(&game, &mut d, "ready", &["warding"]).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    let pack: Vec<&str> = done
        .items
        .iter()
        .filter(|i| i.holder == "pack")
        .map(|i| i.definition.as_str())
        .collect();
    assert_eq!(pack, ["rope", "broom", "badge"]);
}
