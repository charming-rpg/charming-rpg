//! Steps of making a character.

use super::*;

/// `repeat` on a `choose` step is only for one which places what it
/// chooses: learning a spell twice means nothing.
#[test]
fn repeat_is_refused_on_a_step_which_learns() {
    let text = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "hero" {}
entity_type "spell" {
  ability {
    holder = hero
    label  = "Spells"
  }
}
definition "zap" {
  type        = spell
  name        = "Zap"
  description = "A spark."
}
choice_process "creation" {
  label   = "Make a hero"
  creates = hero
  sheet   = hero

  step "spells" {
    kind   = "choose"
    label  = "Spells"
    short  = "Choose two."
    from   = spell
    max    = 2
    repeat = true
  }
}
view "hero" {
  subject = viewer
  panels  = []
}
"#;
    let err = load_sources(&[("game.charmrpg", text)], false)
        .unwrap_err()
        .render();
    assert!(
        err.contains("has `repeat`, which only a step choosing things to place"),
        "{err}"
    );
}

/// A `text` step of several lines takes what a player may write into an
/// attribute in a world, 20,000 characters, unless it says less; a name is
/// one line (see Choice processes in docs/dsl/choice-processes.md).
#[test]
fn a_text_step_may_take_several_lines_but_not_for_a_name() {
    let text = |name: &str, story: &str| {
        format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "hero" {{
  attribute "STORY" {{
    type    = string
    default = ""
  }}
}}
choice_process "creation" {{
  label   = "Make a hero"
  creates = hero
  sheet   = hero

  step "name" {{
    kind      = "text"
    label     = "Name"
    attribute = self.name
    {name}
  }}
  step "story" {{
    kind      = "text"
    label     = "Story"
    attribute = self.STORY
    {story}
  }}
}}
view "hero" {{
  subject = viewer
  panels  = []
}}
"#
        )
    };
    let lengths = |game: &GameDefinition| -> Vec<(u64, bool)> {
        game.choice_process
            .as_ref()
            .unwrap()
            .steps
            .iter()
            .map(|s| match &s.kind {
                charming_rpg_dsl::model::StepKind::Text {
                    max_length,
                    multiline,
                    ..
                } => (*max_length, *multiline),
                _ => panic!("{} is not a text step", s.id),
            })
            .collect()
    };
    let load = |t: String| load_sources(&[("game.charmrpg", &t)], false);
    let game = load(text("", "multiline = true")).unwrap_or_else(|f| panic!("{}", f.render()));
    assert_eq!(lengths(&game), [(100, false), (20_000, true)]);
    let game = load(text("", "multiline  = true\n    max_length = 5000"))
        .unwrap_or_else(|f| panic!("{}", f.render()));
    assert_eq!(lengths(&game)[1], (5000, true));

    let err = load(text(
        "multiline = true",
        "max_length = 30000\n    multiline  = true",
    ))
    .unwrap_err()
    .render();
    assert!(
        err.contains("step `name` writes a name in several lines, but a name is one line"),
        "{err}"
    );
    assert!(
        err.contains("step `story` takes up to 30000 characters, but a world keeps at most 20000 that a player writes"),
        "{err}"
    );
    // A one-line step may be as long as its author likes
    load(text("", "max_length = 30000")).unwrap_or_else(|f| panic!("{}", f.render()));
}

/// A `picture` step asks for the character's portrait: it takes no
/// attribute, a process has one, and a level gained has none (see Choice
/// processes in docs/dsl/choice-processes.md).
#[test]
fn a_picture_step_asks_for_a_portrait_once_and_takes_no_attribute() {
    let text = |steps: &str, advances: bool| {
        let process = if advances {
            "advances = hero"
        } else {
            "creates = hero"
        };
        format!(
            r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "hero" {{
  attribute "STORY" {{
    type    = string
    default = ""
  }}
}}
choice_process "creation" {{
  label   = "Make a hero"
  {process}
  sheet   = hero

  step "name" {{
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }}
  {steps}
}}
view "hero" {{
  subject = viewer
  panels  = []
}}
"#
        )
    };
    let load = |t: String| load_sources(&[("game.charmrpg", &t)], false);
    let picture = |id: &str, extra: &str| {
        format!(
            "step \"{id}\" {{\n    kind = \"picture\"\n    label = \"Portrait\"\n    {extra}\n  }}"
        )
    };
    let game =
        load(text(&picture("portrait", ""), false)).unwrap_or_else(|f| panic!("{}", f.render()));
    let steps = &game.choice_process.as_ref().unwrap().steps;
    assert!(matches!(
        steps[1].kind,
        charming_rpg_dsl::model::StepKind::Picture
    ));

    // The game's own pictures it offers: files of its art, and whose
    let offering = load(text(
        &picture(
            "portrait",
            "art = [\"a.webp\", \"b.png\"]\n    of  = [self]",
        ),
        false,
    ))
    .unwrap_or_else(|f| panic!("{}", f.render()));
    let offers = offering.choice_process.as_ref().unwrap().steps[1]
        .pictures
        .clone()
        .unwrap();
    assert_eq!(offers.art, ["a.webp", "b.png"]);
    assert!(offers.of.is_some());
    assert!(steps[1].pictures.is_none());
    let err = load(text(
        &picture(
            "portrait",
            "art = [\"../a.webp\", \"A b.webp\", \"c.webp\", \"c.webp\"]",
        ),
        false,
    ))
    .unwrap_err()
    .render();
    assert!(err.contains("`../a.webp` is not one"), "{err}");
    assert!(err.contains("`A b.webp` is not one"), "{err}");
    assert!(err.contains("`art` names `c.webp` twice"), "{err}");
    let err = load(text(&picture("portrait", "art = [1]"), false))
        .unwrap_err()
        .render();
    assert!(
        err.contains("`art` must be a list of text in quotes"),
        "{err}"
    );
    // Only a picture step has them
    let stray = text(
        "step \"s\" {\n    kind = \"text\"\n    label = \"S\"\n    attribute = self.STORY\n    art = [\"a.webp\"]\n    of = [self]\n  }",
        false,
    );
    let err = load(stray).unwrap_err().render();
    assert!(
        err.contains("`art` is the pictures of the game system a `picture` step offers, so only a `picture` step has it"),
        "{err}"
    );
    assert!(
        err.contains("`of` is whose pictures a `picture` step offers"),
        "{err}"
    );

    let err = load(text(
        &picture("portrait", "attribute = self.STORY\n    required = true"),
        false,
    ))
    .unwrap_err()
    .render();
    assert!(
        err.contains("`attribute` is what the step writes, so only a `text` or `roll` step has it"),
        "{err}"
    );
    assert!(
        err.contains("`required` says whether a `text` step may be left empty"),
        "{err}"
    );

    let two = format!("{}\n  {}", picture("front", ""), picture("back", ""));
    let err = load(text(&two, false)).unwrap_err().render();
    assert!(
        err.contains(
            "step `back` asks for a picture, as `front` does, and a character has one portrait"
        ),
        "{err}"
    );

    let err = load(text(&picture("portrait", ""), true))
        .unwrap_err()
        .render();
    assert!(
        err.contains("a level gained has no portrait to choose"),
        "{err}"
    );
}
