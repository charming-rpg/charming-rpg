//! Generated input to what the workshop runs on every key: the structure of
//! a file and each edit made by it, the text editors of themes, dice and
//! decimals. Nothing panics, whatever the text (see Tests from generated
//! input in docs/DEVELOPERS.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see Worlds in docs/engine/worlds.md, Engine Behaviour)

mod support;

use charming_rpg_dsl::structure::{self, CsvEdit, Edit, Element};
use charming_rpg_dsl::{decimal::Decimal, dice::Dice, expr, themes};
use support::{Rng, bytes, cases, mutate, panics, seed, shrink, soup};

fn paths(elements: &[Element], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    for (i, e) in elements.iter().enumerate() {
        prefix.push(i);
        out.push(prefix.clone());
        if let Element::Block { body, .. } = e {
            paths(body, prefix, out);
        }
        prefix.pop();
    }
}

fn hcl_run(text: &str, rng_seed: u64) {
    let mut rng = Rng::new(rng_seed);
    let _ = structure::of_file("a.csv", text);
    let _ = structure::of_file("a.charmrpg", text);
    let _ = structure::top_blocks(&[("a.charmrpg", text)], "entity");
    for key in ["a", "b", "x y", ""] {
        let _ = structure::set_entity_at(text, key, "[1, 2]");
        let _ = structure::set_entity_value(text, key, "n", Some("1"));
        let _ = structure::set_entity_value(text, key, "n", None);
        let _ = structure::set_entity_choices(text, key, "x = 1");
        let _ = structure::add_after_entity(text, key, "entity \"z\" {}");
        let _ = structure::remove_entity(text, key);
        let _ = structure::take_map(text, key, "map \"a\" {}");
        let _ = structure::take_map_removing(
            text,
            key,
            "map \"a\" { trigger \"t\" {} }",
            &["t".into()],
            &["l".into()],
        );
    }
    let _ = structure::set_scenario_name(text, "N");
    let _ = structure::set_scenario_id(text, "n");
    let _ = structure::add_player(text, "p");
    if let Ok(elements) = structure::hcl(text) {
        let mut all = Vec::new();
        paths(&elements, &mut Vec::new(), &mut all);
        all.push(vec![]);
        all.push(vec![99]);
        for at in all.iter().take(60) {
            let value = ["1", "\"s\"", "[1,", "a b", "{x = 1}"][rng.below(5)].to_string();
            let edits = [
                Edit::SetValue {
                    at: at.clone(),
                    value: value.clone(),
                },
                Edit::AddAttribute {
                    at: at.clone(),
                    key: "k".into(),
                    value,
                },
                Edit::AddBlock {
                    at: at.clone(),
                    ident: "b".into(),
                    labels: vec!["l".into()],
                },
                Edit::Remove { at: at.clone() },
                Edit::SetBlock {
                    at: at.clone(),
                    text: "x \"y\" {\n}\n".into(),
                },
                Edit::SetBlock {
                    at: at.clone(),
                    text: "}".into(),
                },
                Edit::Copy {
                    at: at.clone(),
                    label: "c".into(),
                },
                Edit::Move {
                    at: at.clone(),
                    by: -1,
                },
                Edit::Move {
                    at: at.clone(),
                    by: 1,
                },
                Edit::Move {
                    at: at.clone(),
                    by: 0,
                },
                Edit::Move {
                    at: at.clone(),
                    by: i8::MIN,
                },
            ];
            for e in &edits {
                let _ = structure::edit_hcl(text, e);
            }
        }
    }
}

fn csv_run(text: &str, rng_seed: u64) {
    let mut rng = Rng::new(rng_seed);
    let _ = structure::grid(text);
    for _ in 0..12 {
        let row = rng.below(6);
        let column = rng.below(6);
        let cells = vec!["a".to_string(), "b,\"c".to_string(), "\n".to_string()];
        for e in [
            CsvEdit::SetCell {
                row,
                column,
                value: "v,\n\"".into(),
            },
            CsvEdit::AddRow {
                after: Some(row),
                cells: cells.clone(),
            },
            CsvEdit::AddRow { after: None, cells },
            CsvEdit::RemoveRow { row },
            CsvEdit::CopyRow {
                row,
                key: "k".into(),
            },
        ] {
            let _ = structure::edit_csv(text, &e);
        }
    }
}

fn small_run(text: &str) {
    let _ = themes::svg_problem(text);
    let _ = themes::svg_ids(text);
    let _ = themes::svg_view_box(text);
    let _ = themes::css_problem(text);
    let _ = themes::scoped_css("t", text);
    let _ = themes::theme_name(text);
    let _ = themes::is_theme_file(text);
    let _ = Dice::parse(text);
    let _ = Decimal::parse(text);
    let _ = expr::template_from_text(text, None);
    let _ = charming_rpg_dsl::prose::read(text);
    let _ = charming_rpg_dsl::prose::plain(text);
    let _ = charming_rpg_dsl::prose::warnings(text);
    let _ = charming_rpg_dsl::recipe::key_from(text);
    let _ = charming_rpg_dsl::design::field_words(text);
    let _ = charming_rpg_dsl::design::type_label(text);
}

fn all(text: &str, s: u64) {
    hcl_run(text, s);
    csv_run(text, s);
    small_run(text);
}

fn files() -> Vec<String> {
    let mut out = Vec::new();
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| {
                ["charmrpg", "csv", "svg", "css"].contains(&x.to_str().unwrap_or(""))
            }) && let Ok(t) = std::fs::read_to_string(&p)
            {
                out.push(t);
            }
        }
    }
    walk(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content"),
        &mut out,
    );
    out.sort();
    out
}

#[test]
fn generated_text_never_panics_the_structure_or_the_text_readers() {
    let mut rng = Rng::new(seed());
    let files = files();
    for case in 0..cases(40) {
        let text = match case % 3 {
            0 => soup(&mut rng),
            1 => bytes(&mut rng),
            _ => mutate(rng.pick(&files), &mut rng),
        };
        let s = rng.next();
        let bad = |t: &str| panics(|| all(t, s));
        if let Some(why) = bad(&text) {
            let small = shrink(&text, &|t| bad(t).is_some());
            panic!("{why}\nfor:\n{small:?}");
        }
    }
}

#[test]
fn text_cut_short_anywhere_never_panics_the_structure_or_the_text_readers() {
    let files = files();
    let mut rng = Rng::new(seed());
    for _ in 0..cases(4) {
        let text = rng.pick(&files);
        let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        for _ in 0..30 {
            let cut = boundaries
                .get(rng.below(boundaries.len().max(1)))
                .copied()
                .unwrap_or(0);
            let s = rng.next();
            if let Some(why) = panics(|| all(&text[..cut], s)) {
                panic!("{why}\ncut at {cut} of:\n{}", &text[..cut.min(400)]);
            }
        }
    }
}

#[test]
fn a_span_inside_a_character_is_placed_without_a_panic() {
    let mut map = charming_rpg_dsl::diag::SourceMap::default();
    map.add("a.charmrpg".into(), "é\nüü\n日本".into());
    for start in 0..14 {
        for end in [start, start + 1, start + 3] {
            let d = charming_rpg_dsl::diag::Diagnostic::new(
                Some(charming_rpg_dsl::diag::Span::new(0, start..end)),
                "x",
            );
            assert!(panics(|| map.render(&d)).is_none(), "{start}..{end}");
        }
    }
}
