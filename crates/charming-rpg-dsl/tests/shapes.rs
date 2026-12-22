//! The shapes of blocks (see `charming_rpg_dsl::shapes`) agree with the loader:
//! everything a shape declares, the loader takes; what it needs, the loader
//! needs; and the loader reads nothing a shape leaves out, which its
//! `debug_assert` checks as the content in `content/` is loaded.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::load_sources;
use charming_rpg_dsl::shapes::{self, Need, Place, Shape, Value};

fn errors(rest: &str) -> String {
    let text = format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "hero" {{
  attribute "HP" {{
    type    = number
    default = 3
  }}
}}
entity "ann" {{
  type = hero
}}
event "bonked" {{}}
definition "wolf" {{
  type = hero
}}
scenario "sc" {{
  name   = "Sc"
  system = s
  player = ann
}}
{rest}"#
    );
    load_sources(&[("game.charmrpg", &text)], true)
        .err()
        .map(|f| f.render())
        .unwrap_or_default()
}

/// A value of the kind a field takes, as it would be written.
fn sample(value: Value) -> &'static str {
    match value {
        Value::Event => "event.bonked",
        Value::Condition => "true",
        Value::Number => "1",
        Value::Entity => "entity.ann",
        Value::Entities => "[entity.ann]",
        Value::Attribute => "self.HP",
        Value::Status => "out",
        Value::Text => "\"Hello\"",
        Value::Prose => "\"Hello,\\nand welcome\"",
        Value::Names => "[HP]",
        Value::Sustain => "focus",
        Value::Ending => "ending.won",
        Value::Point => "[1, 1]",
        Value::Definition => "definition.wolf",
        Value::EntityType => "hero",
        Value::Dice => "\"1d6\"",
        Value::Name => "number",
        Value::List => "[1]",
        Value::Cells => "[point(1, 1)]",
        Value::Corners => "[point(0, 0), point(1, 0)]",
        Value::Any => "1",
    }
}

fn effect_shapes() -> impl Iterator<Item = &'static Shape> {
    shapes::all().filter(|s| s.ident == "effect")
}

/// An effect of `shape` with the given fields, in a rule.
fn rule_with_effect(shape: &Shape, fields: &[(&str, &str)]) -> String {
    let body: String = fields
        .iter()
        .map(|(k, v)| format!("    {k} = {v}\n"))
        .collect();
    format!(
        "rule \"r\" {{\n  applies_to = hero\n  on = engine.turn_started\n  effect \"{}\" {{\n{body}  }}\n}}\n",
        shape.kind.unwrap()
    )
}

#[test]
fn every_field_a_shape_declares_is_taken() {
    for field in shapes::RULE.fields {
        let written = format!("{} = {}", field.key, sample(field.value));
        let text = match field.place {
            Place::Only(parent) => {
                assert_eq!(parent, "status");
                format!(
                    "status \"out\" {{\n  applies_to = hero\n  rule \"r\" {{\n    on = engine.turn_started\n    {written}\n  }}\n}}\n"
                )
            }
            _ => format!("rule \"r\" {{\n  applies_to = hero\n  {written}\n}}\n"),
        };
        let found = errors(&text);
        assert!(
            !found.contains(&format!("unknown argument `{}`", field.key)),
            "rule's `{}` is in its shape, but the loader does not take it:\n{found}",
            field.key
        );
    }
    for shape in effect_shapes() {
        for field in shape.fields {
            let found = errors(&rule_with_effect(
                shape,
                &[(field.key, sample(field.value))],
            ));
            assert!(
                !found.contains(&format!("unknown argument `{}`", field.key)),
                "effect `{}`'s `{}` is in its shape, but the loader does not take it:\n{found}",
                shape.kind.unwrap(),
                field.key
            );
        }
        for child in shape.children {
            let text = rule_with_effect(shape, &[])
                .replace("  }\n}\n", &format!("    {} {{}}\n  }}\n}}\n", child.ident));
            let found = errors(&text);
            assert!(
                !found.contains(&format!("unknown block `{}`", child.ident)),
                "effect `{}`'s `{}` block is in its shape, but the loader does not take it:\n{found}",
                shape.kind.unwrap(),
                child.ident
            );
        }
    }
}

#[test]
fn every_field_a_shape_needs_is_needed() {
    for shape in effect_shapes() {
        let required: Vec<_> = shape
            .fields
            .iter()
            .filter(|f| f.need == Need::Required)
            .collect();
        for left_out in &required {
            let others: Vec<(&str, &str)> = required
                .iter()
                .filter(|f| f.key != left_out.key)
                .map(|f| (f.key, sample(f.value)))
                .collect();
            let found = errors(&rule_with_effect(shape, &others));
            assert!(
                found.contains(&format!("needs `{}`", left_out.key)),
                "effect `{}` needs `{}` by its shape, but the loader does not:\n{found}",
                shape.kind.unwrap(),
                left_out.key
            );
        }
    }
}

#[test]
fn a_rule_needs_one_of_its_choice() {
    let neither = errors("rule \"r\" {\n  applies_to = hero\n}\n");
    assert!(
        neither.contains("needs either `on` or `becomes`"),
        "{neither}"
    );
    let both = errors(
        "rule \"r\" {\n  applies_to = hero\n  on = engine.turn_started\n  becomes = true\n}\n",
    );
    assert!(both.contains("but not both"), "{both}");
}

#[test]
fn a_misspelt_key_is_offered_only_what_belongs_where_it_is() {
    // A status's rule cannot use `becomes`, so is not offered it
    let in_status = errors(
        "status \"out\" {\n  applies_to = hero\n  rule \"r\" {\n    on = engine.turn_started\n    becomez = true\n  }\n}\n",
    );
    assert!(
        in_status.contains("unknown argument `becomez`"),
        "{in_status}"
    );
    assert!(!in_status.contains("did you mean `becomes`"), "{in_status}");
    let alone = errors("rule \"r\" {\n  applies_to = hero\n  becomez = true\n}\n");
    assert!(alone.contains("did you mean `becomes`"), "{alone}");
}

#[test]
fn the_content_reads_only_what_its_shapes_declare() {
    // Each game system in content/, loaded in a debug build: the reader
    // asserts each key of a shaped block it reads is in its shape
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/systems");
    let mut loaded = 0;
    for dir in std::fs::read_dir(&root).unwrap() {
        let dir = dir.unwrap().path();
        charming_rpg_dsl::load_system(&dir).unwrap();
        loaded += 1;
    }
    assert!(loaded >= 5);
}

#[test]
fn an_entity_needs_a_type_a_definition_or_its_choices() {
    // The shape asks for one of the three, and the loader is the same
    assert_eq!(
        shapes::ENTITY.choices[0].of,
        ["type", "definition", "choices"]
    );
    assert!(shapes::ENTITY.choices[0].at_most_one);
    let found = errors("entity \"cy\" {\n}\n");
    assert!(
        found.contains("needs one of `type`, `definition` or `choices`"),
        "{found}"
    );
    // Made by its choices, it needs no type: the game's process says it
    let found = errors("entity \"bob\" {\n  choices {\n    version = \"1\"\n  }\n}\n");
    assert!(!found.contains("needs one of"), "{found}");
}

#[test]
fn shapes_are_served_as_json() {
    let json = serde_json::to_value(shapes::all().collect::<Vec<_>>()).unwrap();
    assert_eq!(json[0]["ident"], "rule");
    assert_eq!(json[0]["fields"][1]["key"], "on");
    assert_eq!(json[0]["fields"][1]["value"], "event");
    assert_eq!(json[0]["fields"][0]["place"]["kind"], "not");
    assert_eq!(json[0]["choices"][0]["of"][1], "becomes");
    assert!(shapes::effect("set").is_some());
    assert!(shapes::effect("deal").is_none());
}

/// An encounter with every field of its shape but those left out, and one
/// creature with the given fields.
fn encounter(leave_out: &[&str], creature: &[(&str, &str)]) -> String {
    let fields: String = shapes::ENCOUNTER
        .fields
        .iter()
        .filter(|f| !leave_out.contains(&f.key))
        .map(|f| format!("  {} = {}\n", f.key, sample(f.value)))
        .collect();
    let creature: String = creature
        .iter()
        .map(|(k, v)| format!("    {k} = {v}\n"))
        .collect();
    format!("encounter \"e\" {{\n{fields}  creature \"c\" {{\n{creature}  }}\n}}\n")
}

#[test]
fn an_encounter_and_its_creatures_are_read_by_their_shapes() {
    // Every field of both, together
    let every: Vec<(&str, &str)> = shapes::CREATURE
        .fields
        .iter()
        .filter(|f| f.key != "entity")
        .map(|f| (f.key, sample(f.value)))
        .collect();
    let found = errors(&encounter(&[], &every));
    assert!(!found.contains("unknown argument"), "{found}");
    let found = errors(&encounter(&[], &[("entity", "entity.ann")]));
    assert!(!found.contains("unknown argument"), "{found}");
    // What the shapes need, the loader needs
    let found = errors(&encounter(&["place"], &[("definition", "definition.wolf")]));
    assert!(found.contains("needs `place`"), "{found}");
    let found = errors(&encounter(&[], &[]));
    assert!(found.contains("needs one of `definition`"), "{found}");
    let found = errors(&encounter(
        &[],
        &[("definition", "definition.wolf"), ("entity", "entity.ann")],
    ));
    assert!(found.contains("needs one of `definition`"), "{found}");
    // An encounter with no creature loads: it starts nothing, and is warned of
    let found = errors(&encounter(&[], &[]).replace("  creature \"c\" {\n  }\n", ""));
    assert!(!found.contains("creature"), "{found}");
    assert!(shapes::ENCOUNTER.choices.is_empty());
}

#[test]
fn a_shapes_sentence_names_only_its_own_fields_and_every_one_it_needs() {
    for shape in shapes::all() {
        let named: Vec<&str> = shape
            .say
            .split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}').map(|(k, _)| k))
            .collect();
        for key in &named {
            assert!(
                shape.fields.iter().any(|f| f.key == *key),
                "`{}` says `{{{key}}}`, which is none of its fields",
                shape.ident
            );
        }
        for f in shape.fields.iter().filter(|f| f.need == Need::Required) {
            assert!(
                named.contains(&f.key),
                "`{}` needs `{}`, but does not say it",
                shape.ident,
                f.key
            );
        }
        // Each `[` closed, and none inside another
        let mut open = false;
        for c in shape.say.chars() {
            match c {
                '[' => {
                    assert!(!open, "`{}` says `[` within `[`", shape.ident);
                    open = true;
                }
                ']' => {
                    assert!(open, "`{}` says `]` with no `[`", shape.ident);
                    open = false;
                }
                _ => {}
            }
        }
        assert!(!open, "`{}` leaves a `[` open", shape.ident);
    }
}

/// Blocks no game system or scenario in the repository has, each written
/// once, so every shape is met: each `.charmrpg` file in `tests/shape_fixtures/`,
/// a file to each part of the language, loaded alone, errors and all, as
/// only what the loader asks of each block counts.
fn fixtures() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/shape_fixtures");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.sort();
    let found: Vec<(String, String)> = files
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "charmrpg"))
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            (p.display().to_string(), text)
        })
        .collect();
    // None found would hold every shape to nothing
    assert!(
        found.len() > 1,
        "only {} shape fixtures were read",
        found.len()
    );
    found
}

/// Each game system alone, and each scenario with the game system it
/// names, in `content/` and `web-tests/content/`, as
/// `scripts/check-content.sh` loads them.
fn every_game() -> Vec<Vec<std::path::PathBuf>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dirs = |p: std::path::PathBuf| -> Vec<std::path::PathBuf> {
        let mut found: Vec<_> = std::fs::read_dir(p)
            .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        found.sort();
        found
    };
    let mut games = Vec::new();
    for base in ["content", "web-tests/content"] {
        let systems = dirs(root.join(base).join("systems"));
        for system in &systems {
            games.push(vec![system.clone()]);
        }
        for scenario in dirs(root.join(base).join("scenarios")) {
            let text =
                std::fs::read_to_string(scenario.join("scenario.charmrpg")).unwrap_or_default();
            let named = text.lines().find_map(|l| {
                let rest = l
                    .trim()
                    .strip_prefix("system")?
                    .trim_start()
                    .strip_prefix('=')?;
                Some(rest.trim().trim_matches('"').to_string())
            });
            let system = named.and_then(|n| {
                systems.iter().find(|s| {
                    std::fs::read_to_string(s.join("system.charmrpg"))
                        .is_ok_and(|t| t.contains(&format!("system \"{n}\"")))
                })
            });
            if let Some(system) = system {
                games.push(vec![system.clone(), scenario]);
            }
        }
    }
    games
}

#[test]
fn every_shape_is_met_and_offers_what_the_loader_takes_where_it_is() {
    shapes::asked();
    let games = every_game();
    assert!(games.len() > 20, "found {} games", games.len());
    for dirs in &games {
        let _ = charming_rpg_dsl::load_dirs(dirs);
    }
    for (path, text) in fixtures() {
        let _ = load_sources(&[(&path, &text)], true);
    }
    let asked = shapes::asked();
    let mut unmet = Vec::new();
    for shape in shapes::all() {
        let met: Vec<_> = asked
            .iter()
            .filter(|((id, _), _)| *id == shape.id)
            .collect();
        if met.is_empty() {
            unmet.push(shape.id);
            continue;
        }
        for ((_, parent), keys) in met {
            for key in shape.allowed(*parent) {
                assert!(
                    keys.contains(key),
                    "`{}` offers `{key}`{}, which the loader does not take there",
                    shape.id,
                    parent.map(|p| format!(" in a `{p}`")).unwrap_or_default()
                );
            }
            for key in keys {
                assert!(
                    shape.has(key),
                    "the loader takes `{key}` of `{}`, which its shape does not say",
                    shape.id
                );
            }
        }
    }
    assert!(
        unmet.is_empty(),
        "no content has these, so nothing holds them to the loader; write each in a file of tests/shape_fixtures/: {unmet:?}"
    );
    // Each id once, and each child's shape one there is
    let mut ids: Vec<_> = shapes::all().map(|s| s.id).collect();
    ids.sort_unstable();
    let before = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), before, "two shapes have one id");
    for shape in shapes::all() {
        for child in shape.children {
            if let Some(id) = child.shape {
                assert!(
                    id == "effect" || shapes::by_id(id).is_some(),
                    "`{}`'s `{}` takes the shape `{id}`, which there is not",
                    shape.id,
                    child.ident
                );
            }
        }
    }
}

/// A name of a field's `options` as the workshop's blocks write it, by the
/// kind of value the field declares: bare for a name, in quotes for text.
fn written_as(value: Value, option: &str) -> String {
    match value {
        Value::Name => option.to_string(),
        Value::Text => format!("\"{option}\""),
        other => panic!("a field with options is a name or text, not {other:?}"),
    }
}

/// Each name a field offers, or written in a socket for a name, is written
/// as the field declares and taken by the loader in that form: a field
/// which says it is a name, read by the loader as text, has the blocks
/// write a value the language refuses, e.g. `grid = square`.
#[test]
fn every_option_a_field_offers_is_written_as_the_loader_reads_it() {
    // Where each field is written in a fixture, as the loader read it
    let mut sites = std::collections::BTreeMap::new();
    for (path, text) in fixtures() {
        let _ = shapes::written();
        let _ = load_sources(&[(&path, &text)], true);
        for (key, spans) in shapes::written() {
            sites
                .entry(key)
                .or_insert_with(|| (path.clone(), text.clone(), spans[0]));
        }
    }
    let mut unmet = Vec::new();
    let mut wrong = Vec::new();
    for shape in shapes::all() {
        let held = shape
            .fields
            .iter()
            .filter(|f| !f.options.is_empty() || f.value == Value::Name);
        for field in held {
            let Some((path, text, span)) = sites.get(&(shape.id, field.key)) else {
                unmet.push(format!("{}'s `{}`", shape.id, field.key));
                continue;
            };
            let (start, end) = (span.start as usize, span.end as usize);
            // A name with no fixed options: the one the fixture writes
            let written = [text[start..end].trim_matches('"')];
            let options = if field.options.is_empty() {
                &written[..]
            } else {
                field.options
            };
            for option in options {
                let value = written_as(field.value, option);
                let changed = format!("{}{value}{}", &text[..start], &text[end..]);
                let after = start + value.len();
                let refused: Vec<_> = load_sources(&[(path, &changed)], true)
                    .err()
                    .map(|f| f.diagnostics)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|d| {
                        d.span
                            .is_some_and(|s| start <= s.start as usize && s.end as usize <= after)
                    })
                    .map(|d| d.message)
                    .collect();
                if !refused.is_empty() {
                    wrong.push(format!(
                        "{}'s `{}` offers `{option}`, which the blocks write `{} = {value}`, but the loader refuses it: {refused:?}",
                        shape.id, field.key, field.key
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        unmet.is_empty(),
        "no fixture writes these, so nothing holds their options to the loader; write each in a file of tests/shape_fixtures/: {unmet:?}"
    );
}
