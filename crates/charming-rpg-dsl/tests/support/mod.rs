//! What the generated-input tests share (see Tests from generated input in
//! docs/DEVELOPERS.md): a small deterministic generator, and the cases to
//! run. Each test file is its own crate, and uses only some of this. The
//! engine's and the server's tests include it by path.

#![allow(dead_code)]

/// How many cases a test runs: `default` for the ordinary run, which takes
/// seconds, or what `CHARMING_FUZZ_CASES` says, for a long run by hand,
/// e.g. `CHARMING_FUZZ_CASES=20000 cargo test --test fuzz_load`.
pub fn cases(default: usize) -> usize {
    std::env::var("CHARMING_FUZZ_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(default)
}

/// The seed of every run, so it is the same each time. `CHARMING_FUZZ_SEED`
/// changes it, for a long run by hand.
pub fn seed() -> u64 {
    std::env::var("CHARMING_FUZZ_SEED")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0x00C0_FFEE)
}

/// SplitMix64: a fixed algorithm, so a seed gives the same cases on every
/// computer.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `n`, which is not 0.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    pub fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// Source text broken in one way, chosen by `rng`. It works on characters,
/// so the text stays text.
pub fn mutate(text: &str, rng: &mut Rng) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let words: Vec<&str> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .filter(|w| !w.is_empty())
        .collect();
    match rng.below(10) {
        // A line gone
        0 => without_line(&lines, rng.below(lines.len())),
        // A line twice
        1 => {
            let at = rng.below(lines.len());
            let mut out = lines.clone();
            out.insert(at, lines[at]);
            out.join("\n")
        }
        // Two lines swapped
        2 => {
            let (a, b) = (rng.below(lines.len()), rng.below(lines.len()));
            let mut out = lines.clone();
            out.swap(a, b);
            out.join("\n")
        }
        // The text cut short
        3 => {
            let chars: Vec<char> = text.chars().collect();
            chars[..rng.below(chars.len() + 1)].iter().collect()
        }
        // One character changed to another
        4 => {
            let mut chars: Vec<char> = text.chars().collect();
            if !chars.is_empty() {
                let at = rng.below(chars.len());
                chars[at] = *rng.pick(&[
                    '{', '}', '[', ']', '"', '=', ',', '\n', '#', '$', '0', '-', '(', ')', ' ', 'x',
                ]);
            }
            chars.into_iter().collect()
        }
        // A character gone
        5 => {
            let mut chars: Vec<char> = text.chars().collect();
            if !chars.is_empty() {
                chars.remove(rng.below(chars.len()));
            }
            chars.into_iter().collect()
        }
        // A word of the file put where another is
        6 if !words.is_empty() => replace_word(text, rng.pick(&words), rng.pick(&words), rng),
        // A number changed
        7 => {
            let number = *rng.pick(&["0", "-1", "99999999999", "1000000", "3.5", "1d", "d20"]);
            let at = rng.below(lines.len());
            let mut out = lines.clone();
            let line = out[at].replace(|c: char| c.is_ascii_digit(), "");
            let changed = if out[at].len() == line.len() {
                format!("{} {number}", out[at])
            } else {
                out[at].replacen(|c: char| c.is_ascii_digit(), number, 1)
            };
            out[at] = &changed;
            out.join("\n")
        }
        // A piece of the file put in the middle of itself
        8 => {
            let chars: Vec<char> = text.chars().collect();
            let from = rng.below(chars.len().max(1));
            let to = (from + rng.below(200)).min(chars.len());
            let at = rng.below(chars.len() + 1);
            let piece: String = chars[from..to].iter().collect();
            let mut out: String = chars[..at].iter().collect();
            out.push_str(&piece);
            out.extend(&chars[at..]);
            out
        }
        // A line's indentation and spacing disturbed
        _ => {
            let at = rng.below(lines.len());
            let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
            out[at] = format!("  \t {}  ", out[at].replace(' ', "   "));
            out.join("\n")
        }
    }
}

fn without_line(lines: &[&str], at: usize) -> String {
    let mut out = lines.to_vec();
    out.remove(at);
    out.join("\n")
}

/// One occurrence of `old`, chosen by `rng`, as `new`.
fn replace_word(text: &str, old: &str, new: &str, rng: &mut Rng) -> String {
    let at: Vec<usize> = text.match_indices(old).map(|(i, _)| i).collect();
    let i = *rng.pick(&at);
    format!("{}{new}{}", &text[..i], &text[i + old.len()..])
}

/// Text of no kind: mostly the language's own punctuation and words, so it
/// gets past the first line of the parser.
pub fn soup(rng: &mut Rng) -> String {
    const PARTS: &[&str] = &[
        "{",
        "}",
        "[",
        "]",
        "(",
        ")",
        "=",
        ",",
        "\n",
        " ",
        "\"",
        "#",
        "$",
        "${",
        "<<EOT\n",
        "EOT\n",
        "0",
        "1",
        "-1",
        "1.5",
        "1d20",
        "true",
        "false",
        "null",
        "!",
        "&&",
        "||",
        "==",
        "?",
        ":",
        ".",
        "..",
        "*",
        "/",
        "%",
        "game_system",
        "scenario",
        "action",
        "rule",
        "entity",
        "type",
        "attribute",
        "effect",
        "trigger",
        "map",
        "status",
        "roll",
        "name",
        "label",
        "requires",
        "set",
        "add",
        "if",
        "for",
        "each",
        "self",
        "actor",
        "target",
        "len",
        "min",
        "max",
        "\\",
        "\u{e9}",
        "\u{1F600}",
        "\t",
        "\r\n",
        "\0",
    ];
    let mut out = String::new();
    for _ in 0..rng.below(60) {
        out.push_str(rng.pick(PARTS));
    }
    out
}

/// Arbitrary bytes, read as text the way a file's are.
pub fn bytes(rng: &mut Rng) -> String {
    let n = rng.below(300);
    let raw: Vec<u8> = (0..n).map(|_| rng.next().to_le_bytes()[0]).collect();
    String::from_utf8_lossy(&raw).into_owned()
}

/// A smaller `text` which still `fails`: lines taken away while it does, then
/// stretches of characters.
pub fn shrink(text: &str, fails: &dyn Fn(&str) -> bool) -> String {
    let mut best = text.to_string();
    for width in [64, 16, 4, 1] {
        let mut at = 0;
        while at < best.lines().count() {
            let lines: Vec<&str> = best.split('\n').collect();
            let cut = (at + width).min(lines.len());
            let mut shorter: Vec<&str> = lines[..at].to_vec();
            shorter.extend(&lines[cut..]);
            let shorter = shorter.join("\n");
            if fails(&shorter) {
                best = shorter;
            } else {
                at += 1;
            }
        }
    }
    for width in [32, 8, 2, 1] {
        let mut at = 0;
        while at < best.chars().count() {
            let chars: Vec<char> = best.chars().collect();
            let cut = (at + width).min(chars.len());
            let shorter: String = chars[..at].iter().chain(&chars[cut..]).collect();
            if fails(&shorter) {
                best = shorter;
            } else {
                at += 1;
            }
        }
    }
    best
}

/// What a closure gives, or the message of its panic. A case which panics is
/// caught and reported once and small, so the hook's own message for each of
/// the hundreds a shrink tries is only noise.
pub fn caught<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    thread_local!(static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let loud = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                loud(info);
            }
        }));
    });
    QUIET.set(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    QUIET.set(false);
    result.map_err(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "a panic".to_string())
    })
}

/// The message of the closure's panic, if it panics.
pub fn panics<T>(f: impl FnOnce() -> T) -> Option<String> {
    caught(f).err()
}

/// Where two values first differ, as a path.
pub fn first_difference(a: &serde_json::Value, b: &serde_json::Value, at: &str) -> String {
    use serde_json::Value::{Array, Object};
    match (a, b) {
        (Object(x), Object(y)) => {
            for (k, v) in x {
                match y.get(k) {
                    Some(w) if w != v => return first_difference(v, w, &format!("{at}.{k}")),
                    None => return format!("{at}.{k} gone"),
                    _ => {}
                }
            }
            y.keys()
                .find(|k| !x.contains_key(*k))
                .map_or(at.to_string(), |k| format!("{at}.{k} new"))
        }
        (Array(x), Array(y)) => {
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                if v != w {
                    return first_difference(v, w, &format!("{at}[{i}]"));
                }
            }
            format!("{at} length {} and {}", x.len(), y.len())
        }
        _ => format!("{at}: {a} and {b}"),
    }
}
