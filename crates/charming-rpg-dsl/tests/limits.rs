//! Content is written by users and checked on a shared server, so no
//! content, however large, may crash or stall the checker.

use charming_rpg_dsl::load_sources;

/// Loads `value` as the default of an attribute, on a thread with a small
/// stack, and returns what the checker says.
fn check_on_small_stack(value: String) -> String {
    let source = format!(
        "system \"s\" {{\n  name    = \"S\"\n  version = \"1\"\n}}\nentity_type \"b\" {{\n  attribute \"A\" {{\n    type    = number\n    default = {value}\n  }}\n}}\n"
    );
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(
            move || match load_sources(&[("g.charmrpg", &source)], false) {
                Ok(_) => String::new(),
                Err(e) => e.render(),
            },
        )
        .expect("the thread starts")
        .join()
        .expect("the checker overflowed its stack")
}

#[test]
fn a_very_long_chain_is_refused_not_a_crash() {
    // hcl-edit keeps `x.a.a.a` as a flat list, so its own limit never applies.
    let attrs = format!("x{}", ".a".repeat(200_000));
    let indexes = format!("x{}", "[0]".repeat(200_000));
    let legacy = format!("x{}", ".0".repeat(200_000));
    for value in [attrs, indexes, legacy] {
        let err = check_on_small_stack(value);
        assert!(
            err.contains("an expression may"),
            "{}",
            &err[..err.len().min(300)]
        );
        assert!(err.contains("with a `let` or a `function`"));
    }
}

#[test]
fn a_very_long_sum_is_refused_by_the_parser() {
    // The parser limits chained operators itself, so the checker is safe.
    let err = check_on_small_stack(vec!["1"; 200_000].join(" + "));
    assert!(err.contains("chained binary operators"), "{}", &err[..300]);
}

fn many_errors(n: usize) -> String {
    let mut source = String::from("system \"s\" {\n  name    = \"S\"\n  version = \"1\"\n}\n");
    for i in 0..n {
        source.push_str(&format!("x{i} = 1\n"));
    }
    let failure = load_sources(&[("g.charmrpg", &source)], false).expect_err("errors");
    assert!(failure.diagnostics.len() >= n);
    failure.render()
}

#[test]
fn many_errors_are_reported_quickly_and_not_all() {
    let started = std::time::Instant::now();
    let out = many_errors(80_000);
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    assert!(out.contains("x0 = 1"), "the first errors are shown");
    assert!(!out.contains("x79999 = 1"), "the last are not");
    assert!(out.contains("\n80000 errors\n"));
    let last = out.lines().last().unwrap_or_default();
    assert!(last.contains("first 200 are shown"), "{last}");
    assert!(last.contains("fix these, and check again for the 79800 more"));
}

#[test]
fn a_few_errors_are_all_reported() {
    let out = many_errors(3);
    assert!(out.contains("x2 = 1"));
    assert!(out.ends_with("3 errors\n"), "{out}");
}
