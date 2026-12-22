//! Help for players and GMs, in the page (see Guides in docs/page/module.md): each guide
//! is written in Markdown in `help/`, beside the page, made into HTML once,
//! the first time it is asked for, and served as a page of its own, under
//! the page's own policy, so nothing in a guide runs or loads but the
//! page's stylesheet.

use std::sync::LazyLock;

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, REFERRER_POLICY};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use pulldown_cmark::{Alignment, CowStr, Event, Options, Parser, Tag, TagEnd, html};

use crate::base::Base;
use crate::web;
use crate::worlds::Worlds;

/// Each guide: its name in its address, `help/<name>`, and its Markdown,
/// in the order the guides are listed. The first is the one `help` opens.
pub const GUIDES: &[(&str, &str)] = &[
    ("start", include_str!("../help/start.md")),
    ("player", include_str!("../help/player.md")),
    ("gm", include_str!("../help/gm.md")),
    ("design", include_str!("../../../docs/SCENARIO_DESIGN.md")),
    ("workshop", include_str!("../help/workshop.md")),
    ("maps", include_str!("../help/maps.md")),
    ("language", include_str!("../help/language.md")),
    ("engine", include_str!("../../../ENGINE.md")),
    ("page", include_str!("../../../PAGE.md")),
    ("server", include_str!("../../../SERVER.md")),
    ("cookbook", include_str!("../../../docs/COOKBOOK.md")),
    ("glossary", include_str!("../../../docs/GLOSSARY.md")),
];

/// The guides anyone may read, with no session, on a server with sign-in:
/// what Charming is and how it works, which someone deciding whether to sign
/// in wants. The rest are for those already in (see Guides in docs/page/module.md).
pub const PUBLIC: &[&str] = &["start"];

/// The cookie which carries a session to the guides, as a browser's
/// navigation to a page of its own sends no `Authorization` header. It is set
/// with the page's other cookies as it signs in and refreshes, for `help`
/// alone, holds the session as it is, and is taken away with them (see
/// Sessions in cookies in docs/server/signing-in.md).
pub const COOKIE_NAME: &str = "charming_help";

/// The guides which are for GMs alone, on a server with sign-in: how a world
/// runs, the page, and running Charming, which a player has no need of and
/// would be overwhelmed by (the user, 2026-12-17).
pub const GM_ONLY: &[&str] = &["engine", "page", "server"];

/// Whether the request carries a session which is still good, and if it
/// does, whether it is a GM's: someone the server lets run worlds.
fn signed_in(worlds: &Worlds, headers: &HeaderMap) -> Option<bool> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().strip_prefix(COOKIE_NAME)?.strip_prefix('='))
        .find_map(|session| worlds.session(session))
        .map(|user| user.gm)
}

/// What a reader may open: every guide, only those for players, or the
/// public ones alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// A GM, or anyone on a server with no sign-in.
    Gm,
    /// Someone signed in who may not run worlds.
    Player,
    /// No session.
    Stranger,
}

impl Reader {
    fn of(worlds: &Worlds, headers: &HeaderMap) -> Self {
        if worlds.sign_in().is_none() {
            return Self::Gm;
        }
        match signed_in(worlds, headers) {
            Some(true) => Self::Gm,
            Some(false) => Self::Player,
            None => Self::Stranger,
        }
    }

    fn may_read(self, guide: &str) -> bool {
        match self {
            Self::Gm => true,
            Self::Player => !GM_ONLY.contains(&guide),
            Self::Stranger => PUBLIC.contains(&guide),
        }
    }
}

/// A document of the repository which is an index to sub-pages in a folder
/// of their own, DSL.md, ENGINE.md, PAGE.md or SERVER.md, with its sub-pages
/// in the order its numbered list gives them. `build.rs` writes the list, so
/// a guide made from one is never a copy which falls behind it.
struct Book {
    /// The guide made from it: its name in its address.
    guide: &'static str,
    /// The index, with its opening.
    index: &'static str,
    /// Each sub-page, by its path in the repository, with its Markdown.
    pages: &'static [(&'static str, &'static str)],
}

const BOOKS: &[Book] = include!(concat!(env!("OUT_DIR"), "/books.rs"));

/// What a guide made from a book leaves out, as it is read by those signed
/// in to any server: the page, by its path, with the headings of it left out,
/// or the whole page if there are none. The stack's, how signing in is
/// guarded, and the operators' setup tell how this server is held together
/// and where its secrets are, and a guide is read by every user.
const LEFT_OUT: &[(&str, &[&str])] = &[
    // Running Charming: the stack and its secrets, how sessions are kept
    // and guarded, and how the build is cached
    ("docs/server/stack.md", &[]),
    ("docs/server/signing-in.md", &[]),
    ("docs/server/versions.md", &[]),
    (
        "docs/server/api-server.md",
        &[
            "Each world in its own worker",
            "Tokens on the server",
            "Limits",
            "Limits for those signed in",
            "Discord",
            "Files from content",
            "The file store",
            "Traces, logs and metrics",
            "What the page sends",
        ],
    ),
    ("docs/server/users.md", &["The users' store"]),
    // The page: how it is served, its policy and how it is built
    (
        "docs/page/module.md",
        &[
            "Serving the page",
            "Versions",
            "Safety",
            "The page's security policy",
            "Drawing with Preact",
            "What the page measures",
            "Module budget",
        ],
    ),
];

/// A page without what a guide leaves out of it.
fn kept(path: &str, text: &str) -> String {
    let Some((_, headings)) = LEFT_OUT.iter().find(|(file, _)| *file == path) else {
        return text.to_string();
    };
    if headings.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let mut code = false;
    // The level of the heading being left out, while it is
    let mut leaving: Option<usize> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        } else if !code && line.starts_with('#') {
            let level = line.len() - line.trim_start_matches('#').len();
            let words = line.trim_start_matches('#').trim();
            if leaving.is_some_and(|l| level <= l) {
                leaving = None;
            }
            if leaving.is_none() && level > 1 && headings.contains(&words) {
                leaving = Some(level);
            }
        }
        if leaving.is_none() {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// A book's sub-pages as one Markdown text, each beginning with its title,
/// without the line which says it is part of the index.
fn joined(guide: &str) -> String {
    let Some(book) = BOOKS.iter().find(|b| b.guide == guide) else {
        return String::new();
    };
    let mut out = String::new();
    for (path, text) in book.pages {
        let text = kept(path, text);
        if text.is_empty() {
            continue;
        }
        let mut skipped = false;
        for line in text.lines() {
            if !skipped && line.starts_with("Part of [") {
                skipped = true;
                continue;
            }
            // The blank line which followed it
            if skipped && line.is_empty() && out.ends_with("\n\n") {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
    }
    // A pointer to a heading which is left out has nowhere to go
    for (path, _) in book.pages {
        for left in LEFT_OUT
            .iter()
            .filter(|(file, _)| file == path)
            .flat_map(|(_, headings)| headings.iter())
        {
            out = out
                .replace(&format!(" (see {left})"), "")
                .replace(&format!("(see {left})"), "");
        }
    }
    out
}

/// The language's specification, DSL.md's sections joined, of which the
/// `language` guide is made, after its own opening, by `language`.
static SPECIFICATION: LazyLock<String> = LazyLock::new(|| joined("language"));

/// How a scenario is designed, `docs/SCENARIO_DESIGN.md`, which the `design`
/// guide is, made fit to serve by `design`.
const DESIGN: &str = "design";

/// The recipes, `docs/COOKBOOK.md`, which the `cookbook` guide is, made fit
/// to serve as the design guide is (by `reading`), and which the scenario
/// guide's later steps link to by recipe.
const COOKBOOK: &str = "cookbook";

/// The words an author meets, `docs/GLOSSARY.md`, which the `glossary` guide
/// is, made as the cookbook is, with its pointers into the language, the
/// design guide and the cookbook made links to them (by `glossary`).
const GLOSSARY: &str = "glossary";

/// The documents of the repository served as guides, by their file's name,
/// so a link to one from another, `[the glossary](GLOSSARY.md)`, goes to
/// the guide on the page.
const SERVED: &[(&str, &str)] = &[
    ("SCENARIO_DESIGN.md", DESIGN),
    ("COOKBOOK.md", COOKBOOK),
    ("GLOSSARY.md", GLOSSARY),
];

/// A guide's list of its sections, as made: the language's.
const CONTENTS: &str = "<h2 id=\"contents\">Contents</h2>";

/// What says a passage is about how Charming is built, or points into its
/// repository, which a reader of the page cannot open: its code, its other
/// documents, and its plans.
const INSIDE: &[&str] = &[
    ".md",
    "crates/",
    ".rs`",
    "::",
    "charming-rpg-dsl",
    "charming_rpg_dsl",
    "charming-rpg-engine",
    "MVP",
    "BACKLOG",
    "docs/",
    "LICENSE",
    "scripts/",
    "web-tests/",
    "Implementation Status",
];

/// What says a passage in brackets cites an example in the repository,
/// e.g. "(`content/systems/lanterns/asks.charmrpg`)", where a sentence
/// which names `content/` says where content goes, which an author needs.
const CITED: &[&str] = &["`content/"];

const SECURITY_POLICY: HeaderName = HeaderName::from_static("content-security-policy");
const NO_SNIFF: HeaderName = HeaderName::from_static("x-content-type-options");

/// A guide made into HTML: its title, its first heading, and its body.
pub struct Made {
    pub name: &'static str,
    pub title: String,
    pub body: String,
}

/// Every guide, made once.
static MADE: LazyLock<Vec<Made>> = LazyLock::new(|| {
    GUIDES
        .iter()
        .map(|(name, text)| {
            let text = if *name == "language" {
                format!("{text}\n{}", language(&SPECIFICATION))
            } else if let Some(book) = BOOKS.iter().find(|b| b.guide == *name) {
                book_guide(book)
            } else if *name == DESIGN {
                design(text)
            } else if *name == COOKBOOK {
                cookbook(text)
            } else if *name == GLOSSARY {
                glossary(text)
            } else {
                (*text).to_string()
            };
            let (title, body) = made(&text);
            Made { name, title, body }
        })
        .collect()
});

/// The guides as made, for tests and for the page's list of them.
pub fn guides() -> &'static [Made] {
    &MADE
}

/// The language as its specification gives it, for those who write it:
/// each section a heading of the guide, each heading a level lower, under
/// the guide's own title; what is about how it is built, or points into the repository,
/// left out, a passage in brackets or a sentence at a time; and what is
/// specified but not built said as not yet in the language, as an author
/// needs to know it. Examples, in code blocks, are kept as they are.
pub fn language(specification: &str) -> String {
    made_from(specification, "language", "Not yet in the language", false)
}

/// A guide made from a book: the opening of its index, and then its
/// sub-pages, as `language` makes the language's, but that what is not built
/// is "not yet in Charming".
fn book_guide(book: &Book) -> String {
    // Its opening, without the pointers to other documents and the list of
    // its sections, which the guide has as its contents
    let opening = book
        .index
        .split("\nElsewhere:")
        .next()
        .and_then(|o| o.split("\n## The sections").next())
        .unwrap_or_default();
    let text = format!("{opening}\n{}", joined(book.guide));
    made_from(&text, book.guide, "Not yet in Charming", true)
}

/// A specification made fit to serve as the guide `guide`, `titled` if it
/// begins with the guide's own title and opening, which its contents follow.
fn made_from(specification: &str, guide: &str, not_built: &str, titled: bool) -> String {
    let specification = linked(specification);
    let mut out = String::new();
    let mut code = false;
    // Its sections, to go to, as it is long: each a link to its heading
    let mut contents = String::from("## Contents\n\n");
    let mut title = titled;
    for line in specification.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        } else if !code && line.starts_with("# ") {
            if title {
                title = false;
                continue;
            }
            // Its sections, not the headings in them
            let words = line
                .trim_start_matches('#')
                .trim_start()
                .replace("What is built", "What is available")
                .replace("Not built", not_built);
            contents.push_str(&format!("* [{words}](help/{guide}#{})\n", anchor(&words)));
        }
    }
    if !titled {
        out.push_str(&contents);
        out.push('\n');
    }
    code = false;
    let mut title = titled;
    let mut listed = !titled;
    for line in specification.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if code {
            out.push_str(&commented(line));
            out.push('\n');
            continue;
        }
        if line.starts_with('#') {
            if title && line.starts_with("# ") {
                // The guide's own title stays the first heading
                title = false;
                out.push_str(line);
                out.push('\n');
                continue;
            }
            if !listed {
                out.push_str(&contents);
                out.push('\n');
                listed = true;
            }
            let heading = line
                .replace("What is built", "What is available")
                .replace("Not built", not_built);
            if heading.starts_with("######") {
                out.push_str(&heading);
            } else {
                out.push('#');
                out.push_str(&heading);
            }
            out.push('\n');
            continue;
        }
        let said = cleaned_as(&without_links(line), not_built);
        let bare = said.trim().trim_start_matches(['*', '-', ' ']);
        if !line.trim().is_empty() && (bare.is_empty() || bare == format!("{not_built}:")) {
            continue;
        }
        out.push_str(&said);
        out.push('\n');
    }
    out
}

/// What begins the sentence of `docs/SCENARIO_DESIGN.md` which points to
/// its worked example, in a game system's repository of its own: the served
/// guide leaves it out, as it is read before signing in, and names no game
/// system the server may not have.
const EXAMPLE: &str = "A worked example";

/// How a scenario is designed, as `docs/SCENARIO_DESIGN.md` says it, for
/// those who design one: a list of its sections after its opening; each
/// link into the repository, to a line of content or a file, shown as its
/// words, which a reader of the page cannot open; and what is about how
/// Charming is built left out, as `language` leaves it. Examples, in code
/// blocks, are kept as they are.
pub fn design(source: &str) -> String {
    reading(DESIGN, source)
}

/// The recipes, as `docs/COOKBOOK.md` gives them, made as `design` makes the
/// design guide: a list of its recipes, links into the repository said as
/// their words, and what points into how Charming is built left out. Its
/// examples are kept as they are.
pub fn cookbook(source: &str) -> String {
    reading(COOKBOOK, source)
}

/// The words an author meets, as `docs/GLOSSARY.md` gives them, made as the
/// cookbook is, but that each pointer to a heading of the language, the
/// design guide or the cookbook, "(see Origins in docs/dsl/rules.md)", is a link to
/// it in its guide, "(see [Origins](help/language#origins))". A pointer to
/// what is not served, such as ENGINE.md, is left out, as in every guide.
pub fn glossary(source: &str) -> String {
    reading(GLOSSARY, source)
}

/// A text with each "(see ...)" which points at headings of the guides
/// made links to them, by `referred`, outside its examples.
fn linked(text: &str) -> String {
    let mut code = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("```") {
                code = !code;
                line.to_string()
            } else if code {
                line.to_string()
            } else {
                referred(line)
            }
        })
        .collect();
    if text.ends_with('\n') {
        out.push(String::new());
    }
    out.join("\n")
}

/// A line with each "(see ...)" which points at headings of the guides made
/// links to them, those which point elsewhere dropped from it; one which
/// points at none of them is left, for `cleaned` to leave out.
fn referred(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("(see ") {
        let Some(close) = rest[at..].find(')') else {
            break;
        };
        let inner = &rest[at + "(see ".len()..at + close];
        let links = pointer_links(inner);
        out.push_str(&rest[..at]);
        if links.is_empty() {
            out.push_str(&rest[at..=at + close]);
        } else {
            out.push_str(&format!("(see {})", join_links(&links)));
        }
        rest = &rest[at + close + 1..];
    }
    out.push_str(rest);
    out
}

/// Links in a list, "A, B, and C".
fn join_links(links: &[String]) -> String {
    match links {
        [] => String::new(),
        [one] => one.clone(),
        [first, last] => format!("{first}, and {last}"),
        [init @ .., last] => format!("{}, and {last}", init.join(", ")),
    }
}

/// The documents which are an index to sub-pages are named by their
/// folder: "docs/dsl/files.md" is of the book whose sub-pages are in
/// "docs/dsl/".
fn book_of(path: &str) -> Option<(&'static Book, String)> {
    BOOKS.iter().find_map(|book| {
        // Only those served as a guide
        GUIDES
            .iter()
            .any(|(name, _)| *name == book.guide)
            .then_some(())?;
        book.pages
            .iter()
            .find(|(file, _)| *file == path)
            .map(|(file, text)| (book, kept(file, text)))
    })
}

/// What a pointer says, "Origins in docs/dsl/rules.md", "Dice notation, and
/// Dice in a roll, in docs/dsl/dice.md", "Chapters in SCENARIO_DESIGN.md" or
/// "COOKBOOK.md, Add a skill", as a link to each heading in its guide which
/// the guide shows. Pointers to what is not served have none.
fn pointer_links(inner: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = inner;
    // Each heading, or list of them, followed by " in <the file they are in>"
    while let Some((at, path)) = file_after(rest) {
        let group = &rest[..at];
        if let Some((book, text)) = book_of(path) {
            for words in headings_of(group, &text) {
                let words = as_shown(book.guide, &words);
                links.push(format!("[{words}](help/{}#{})", book.guide, anchor(&words)));
            }
        }
        let after = &rest[at + " in ".len() + path.len()..];
        match [", and ", " and ", ", "]
            .iter()
            .find_map(|sep| after.strip_prefix(sep))
        {
            Some(more) => rest = more,
            None => {
                rest = after;
                break;
            }
        }
    }
    // The design guide's and the cookbook's pointers, "Chapters in
    // SCENARIO_DESIGN.md", "COOKBOOK.md, Add a skill"
    for piece in rest.split(", and ").filter(|p| !p.is_empty()) {
        links.extend(guide_link(piece));
    }
    links
}

/// Where the first " in docs/<folder>/<page>.md" of a pointer is, and the
/// path it names.
fn file_after(text: &str) -> Option<(usize, &str)> {
    let mut from = 0;
    while let Some(found) = text[from..].find(" in docs/") {
        let at = from + found;
        let path = &text[at + " in ".len()..];
        let end = path
            .find(|c: char| !(c.is_ascii_lowercase() || c == '-' || c == '/' || c == '.'))
            .unwrap_or(path.len());
        let path = &path[..end];
        if path.ends_with(".md") {
            return Some((at, path));
        }
        from = at + 1;
    }
    None
}

/// The headings of a page a list of them names: "Dice notation, and Dice in
/// a roll", or a single one, which may have an "and" of its own. A list with
/// something which is no heading of the page names none.
fn headings_of(group: &str, page: &str) -> Vec<String> {
    let group = group.trim();
    if headed(page.lines(), group) {
        return vec![group.to_string()];
    }
    for sep in [", and ", " and ", ", "] {
        for (at, _) in group.match_indices(sep) {
            let first = &group[..at];
            if headed(page.lines(), first) {
                let more = headings_of(&group[at + sep.len()..], page);
                if !more.is_empty() {
                    let mut all = vec![first.to_string()];
                    all.extend(more);
                    return all;
                }
            }
        }
    }
    Vec::new()
}

/// "Chapters in SCENARIO_DESIGN.md" or "COOKBOOK.md, Add a skill" as a link
/// to that heading in its guide, if the guide shows it.
fn guide_link(pointer: &str) -> Option<String> {
    let (guide, words) = if let Some(words) = pointer.strip_suffix(" in SCENARIO_DESIGN.md") {
        (DESIGN, words)
    } else {
        (COOKBOOK, pointer.strip_prefix("COOKBOOK.md, ")?)
    };
    let shown = match guide {
        DESIGN => headed(
            served(DESIGN, include_str!("../../../docs/SCENARIO_DESIGN.md")),
            words,
        ),
        _ => headed(
            served(COOKBOOK, include_str!("../../../docs/COOKBOOK.md")),
            words,
        ),
    };
    shown.then(|| format!("[{words}](help/{guide}#{})", anchor(words)))
}

/// Whether `words` are a heading among `lines`, outside their examples.
fn headed<'a>(lines: impl Iterator<Item = &'a str>, words: &str) -> bool {
    let mut code = false;
    lines.into_iter().any(|line| {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        !code && line.starts_with('#') && line.trim_start_matches('#').trim() == words
    })
}

/// A document of the repository made a guide, `name`, by `design`,
/// `cookbook` or `glossary`.
fn reading(name: &str, source: &str) -> String {
    let source = linked(source);
    let source = source.as_str();
    let mut contents = String::from("## Contents\n\n");
    let mut code = false;
    for line in served(name, source) {
        if line.trim_start().starts_with("```") {
            code = !code;
        } else if !code && (line.starts_with("## ") || line.starts_with("### ")) {
            // A part, and its steps or topics under it
            let indent = if line.starts_with("### ") { "  " } else { "" };
            let words = line.trim_start_matches('#').trim_start();
            contents.push_str(&format!(
                "{indent}* [{words}](help/{name}#{})\n",
                anchor(words)
            ));
        }
    }
    let mut out = String::new();
    code = false;
    let mut listed = false;
    for line in served(name, source) {
        if line.trim_start().starts_with("```") {
            code = !code;
            out.push_str(line);
        } else if code {
            out.push_str(&commented(line));
        } else if line.starts_with('#') {
            if line.starts_with("## ") && !listed {
                out.push_str(&contents);
                out.push('\n');
                listed = true;
            }
            out.push_str(line);
        } else {
            let line = cleaned(&without_links(line));
            let kept: Vec<&str> = sentences(&line)
                .into_iter()
                .filter(|s| !s.contains(EXAMPLE))
                .collect();
            out.push_str(&kept.join(" "));
        }
        out.push('\n');
    }
    out
}

/// The guide's lines, without the sections it leaves out.
fn served<'a>(name: &str, source: &'a str) -> impl Iterator<Item = &'a str> {
    // The cookbook's list of what is not in the language yet is left out
    let leaves = match name {
        COOKBOOK => "Coming after",
        _ => "\0",
    };
    let mut code = false;
    let mut example = false;
    source.lines().filter(move |line| {
        if line.trim_start().starts_with("```") {
            code = !code;
        } else if !code && line.starts_with("## ") {
            example = line
                .trim_start_matches('#')
                .trim_start()
                .starts_with(leaves);
        }
        !example
    })
}

/// A line without the links which go outside the guides, into the
/// repository: `[the bell](../content/x.charmrpg#L9 'trigger "bell"')` is
/// `the bell`. A link to a guide, `help/gm#start`, or to the web, is kept.
fn without_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        // The words, back to the bracket which opens them
        let Some(open) = rest[..at].rfind('[') else {
            break;
        };
        let Some(close) = rest[at..].find(')') else {
            break;
        };
        let target = &rest[at + 2..at + close];
        // A document served as a guide, in the same folder or another
        let file = target.split('#').next().unwrap_or(target);
        let file = file.rsplit('/').next().unwrap_or(file);
        let guide = SERVED.iter().find(|(name, _)| *name == file);
        if target.starts_with("help/") || target.starts_with("https://") {
            out.push_str(&rest[..at + close + 1]);
        } else if let Some(href) = page_link(target) {
            out.push_str(&rest[..at]);
            out.push_str(&format!("]({href})"));
        } else if let Some((_, guide)) = guide.filter(|_| !target.contains('#')) {
            out.push_str(&rest[..at]);
            out.push_str(&format!("](help/{guide})"));
        } else {
            out.push_str(&rest[..open]);
            out.push_str(&rest[open + 1..at]);
        }
        rest = &rest[at + close + 1..];
    }
    out.push_str(rest);
    out
}

/// The address in the guides of a link to a heading of a sub-page of
/// DSL.md, ENGINE.md, PAGE.md or SERVER.md, "docs/engine/maps.md#maps", if
/// the guide shows it.
fn page_link(target: &str) -> Option<String> {
    let (path, slug) = target.split_once('#')?;
    let mut parts = path.rsplit('/');
    let file = parts.next()?;
    let folder = parts.next()?;
    let path = format!("docs/{folder}/{file}");
    let (book, text) = book_of(&path)?;
    let heading = text.lines().find_map(|line| {
        let words = line.strip_prefix('#')?.trim_start_matches('#').trim();
        (github_slug(words) == slug).then(|| words.to_string())
    })?;
    Some(format!(
        "help/{}#{}",
        book.guide,
        anchor(&as_shown(book.guide, &heading))
    ))
}

/// A heading as its guide shows it: what is not built said as the guide
/// says it, "Not yet in the language" or "Not yet in Charming".
fn as_shown(guide: &str, heading: &str) -> String {
    let not_built = if guide == "language" {
        "Not yet in the language"
    } else {
        "Not yet in Charming"
    };
    heading
        .replace("What is built", "What is available")
        .replace("Not built", not_built)
}

/// A heading's anchor as GitHub makes it, which the documents' links use:
/// lowercased, what is not a letter, a digit, `-` or `_` left out, and a
/// space a `-`.
fn github_slug(heading: &str) -> String {
    heading
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// A line of an example, its comment without a pointer into Charming:
/// `light {  # optional; see Senses and light in docs/engine/maps.md` is
/// `light {  # optional`.
fn commented(line: &str) -> String {
    let Some(at) = line.find(" # ") else {
        return line.to_string();
    };
    let (code, comment) = line.split_at(at);
    if !INSIDE.iter().any(|m| comment.contains(m)) {
        return line.to_string();
    }
    let kept = comment
        .find("see ")
        .map_or("", |see| &comment[..see])
        .trim_end()
        .trim_end_matches([';', ','])
        .trim_end();
    if kept.trim() == "#" || kept.is_empty() {
        code.trim_end().to_string()
    } else {
        format!("{code}{kept}")
    }
}

/// One line of the specification, without what is about the building of
/// Charming: each bracketed passage which points inside it, then each
/// sentence which still does.
fn cleaned(line: &str) -> String {
    cleaned_as(line, "Not yet in the language")
}

/// `cleaned`, with what is not built said as `not_built`.
fn cleaned_as(line: &str, not_built: &str) -> String {
    let said = line
        .replace("**Not built**", &format!("**{not_built}**"))
        .replace("Not built yet", not_built)
        .replace("Not built", not_built);
    let said = without_mentions(&without_brackets(&said));
    // A table's row keeps its cells, whatever they say
    if !INSIDE.iter().any(|m| said.contains(m)) || said.trim_start().starts_with('|') {
        return said;
    }
    // A list item keeps its mark, and what is left of it
    let (mark, rest) = match said.find(|c: char| c != ' ' && c != '*' && c != '-') {
        Some(at) if said[..at].contains("* ") || said[..at].contains("- ") => said.split_at(at),
        _ => ("", said.as_str()),
    };
    let kept: Vec<&str> = sentences(rest)
        .into_iter()
        .filter(|s| !INSIDE.iter().any(|m| s.contains(m)))
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    format!("{mark}{}", kept.join(" "))
}

/// Text without a passing mention of a document, which a sentence says
/// more than: "as described in FEATURES.md", "the Reference concept in
/// FEATURES.md".
fn without_mentions(text: &str) -> String {
    let mut said = text.to_string();
    for document in [
        "FEATURES.md",
        "ENGINE.md",
        "PAGE.md",
        "SERVER.md",
        "STATES.md",
    ] {
        // Only FEATURES.md is named for a concept, "the Reference concept
        // in FEATURES.md"; "is in ENGINE.md" points elsewhere, and goes
        let mut mentions = vec![format!(", as described in {document}")];
        if document == "FEATURES.md" {
            mentions.push(format!(" in {document}"));
        }
        for mention in mentions {
            // Only where the sentence goes on after it: one which ends
            // there points elsewhere, and goes as a whole
            while let Some(at) = said.find(&mention) {
                let after = &said[at + mention.len()..];
                if after.is_empty() || after.starts_with('.') || after.starts_with(';') {
                    break;
                }
                said.replace_range(at..at + mention.len(), "");
            }
        }
    }
    // The sections of ENGINE.md, PAGE.md, SERVER.md and FEATURES.md are files of their
    // own, in `docs/engine/`, `docs/page/`, `docs/server/` and `docs/features/`: ", as described in docs/engine/maps.md",
    // and, of FEATURES.md, as a concept is named, " in docs/features/maps.md"
    for (opening, folder) in [
        (", as described in ", "docs/engine/"),
        (", as described in ", "docs/page/"),
        (", as described in ", "docs/server/"),
        (", as described in ", "docs/features/"),
        (" in ", "docs/features/"),
    ] {
        let opening = format!("{opening}{folder}");
        let mut from = 0;
        while let Some(found) = said[from..].find(&opening) {
            let at = from + found;
            let name = at + opening.len();
            let long = said[name..]
                .find(|c: char| !(c.is_ascii_lowercase() || c == '-'))
                .unwrap_or(said.len() - name);
            let end = name + long + ".md".len();
            if !said[name + long..].starts_with(".md") {
                from = name;
                continue;
            }
            let after = &said[end..];
            if after.is_empty() || after.starts_with('.') || after.starts_with(';') {
                from = end;
                continue;
            }
            said.replace_range(at..end, "");
            from = at;
        }
    }
    said
}

/// Text without each bracketed passage, outside code, which points inside
/// Charming, e.g. "(see Walls in ENGINE.md)", and the space before it.
fn without_brackets(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut code = false;
    while let Some(&c) = chars.get(i) {
        if c == '`' {
            code = !code;
        }
        if c == '(' && !code {
            // Its end, with what is in it, code and brackets within too
            let mut depth = 0;
            let mut inner = false;
            let mut end = None;
            for (j, &d) in chars.iter().enumerate().skip(i) {
                if d == '`' {
                    inner = !inner;
                } else if !inner && d == '(' {
                    depth += 1;
                } else if !inner && d == ')' {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(j);
                        break;
                    }
                }
            }
            if let Some(end) = end {
                let passage: String = chars.get(i..=end).unwrap_or_default().iter().collect();
                if INSIDE.iter().chain(CITED).any(|m| passage.contains(m)) {
                    if out.ends_with(' ') {
                        out.pop();
                    }
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// A passage's sentences, each with its stop, broken only outside code.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut code = false;
    let bytes = text.as_bytes();
    for (i, c) in text.char_indices() {
        if c == '`' {
            code = !code;
        }
        if !code && (c == '.' || c == ';') && bytes.get(i + 1) == Some(&b' ') {
            out.push(text[start..=i].trim());
            start = i + 1;
        }
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

/// A heading's anchor, as a guide links to it: lowercased, each run of
/// what is not a letter or digit one `-`, with none at either end, so
/// `## Making a character` is `making-a-character`.
pub fn anchor(heading: &str) -> String {
    let mut out = String::new();
    for c in heading.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// A guide's Markdown as HTML, and its title, the text of its first
/// heading. Each heading has its anchor as its `id`. HTML written in the
/// Markdown is shown as text, never passed through, so a guide cannot add
/// a script or a style the page's policy would refuse.
fn made(text: &str) -> (String, String) {
    let events: Vec<Event> = Parser::new_ext(text, Options::ENABLE_TABLES).collect();
    let mut out = Vec::with_capacity(events.len());
    let mut title = None;
    let mut i = 0;
    while let Some(event) = events.get(i) {
        match event {
            Event::Start(Tag::Heading {
                level,
                classes,
                attrs,
                ..
            }) => {
                let mut words = String::new();
                for inner in events.iter().skip(i + 1) {
                    match inner {
                        Event::End(TagEnd::Heading(_)) => break,
                        Event::Text(t) | Event::Code(t) => words.push_str(t),
                        _ => {}
                    }
                }
                if title.is_none() {
                    title = Some(words.clone());
                }
                out.push(Event::Start(Tag::Heading {
                    level: *level,
                    id: Some(CowStr::from(anchor(&words))),
                    classes: classes.clone(),
                    attrs: attrs.clone(),
                }));
            }
            Event::Html(raw) | Event::InlineHtml(raw) => out.push(Event::Text(raw.clone())),
            // A column's alignment would be a `style` on each cell, which
            // the page's policy refuses, so every column is as the page's
            Event::Start(Tag::Table(columns)) => out.push(Event::Start(Tag::Table(
                columns.iter().map(|_| Alignment::None).collect(),
            ))),
            other => out.push(other.clone()),
        }
        i += 1;
    }
    let mut body = String::new();
    html::push_html(&mut body, out.into_iter());
    (title.unwrap_or_else(|| "Help".to_string()), body)
}

/// Text made safe to put in HTML.
fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// A guide's page: the page's stylesheet, the list of guides, the one shown
/// marked, and the guide. Every address in it is relative to its `<base>`,
/// the path the server is served under, as the page's are.
fn page(guide: &Made, base: &str, reader: Reader) -> String {
    let style = web::stamped("/style.css");
    let list: String = guides()
        .iter()
        .filter(|g| reader.may_read(g.name))
        .map(|g| {
            let current = if g.name == guide.name {
                " aria-current=\"page\""
            } else {
                ""
            };
            format!(
                "<li><a href=\"help/{}\"{current}>{}</a></li>",
                g.name,
                escaped(&g.title)
            )
        })
        .collect();
    // A long guide's contents, beside it, where the screen is wide enough:
    // its Contents heading and the list after it
    let contents = guide.body.find(CONTENTS).and_then(|at| {
        let end = guide.body[at..].find("</ul>")? + at + "</ul>".len();
        Some((at, end))
    });
    let shown = match contents {
        Some((at, end)) => format!(
            "<div class=\"help-with-contents\">\n  <nav class=\"help-contents\" aria-label=\"Contents\">\n{}\n  </nav>\n  \
             <main class=\"help-guide\">\n{}{}</main>\n</div>",
            &guide.body[at..end],
            &guide.body[..at],
            &guide.body[end..]
        ),
        None => format!("<main class=\"help-guide\">\n{}</main>", guide.body),
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en-GB\">\n<head>\n  <meta charset=\"utf-8\">\n  \
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  \
         <base href=\"{base}/\">\n  <link rel=\"icon\" href=\"icon.svg\" type=\"image/svg+xml\">\n  \
         <link rel=\"icon\" href=\"icon-32.png\" type=\"image/png\" sizes=\"32x32\">\n  <link rel=\"stylesheet\" href=\"{style}\">\n  \
         <title>{} · Charming help</title>\n</head>\n<body class=\"help\">\n  \
         <header class=\"help-bar\">\n    <a href=\"./\">Charming</a>\n    \
         <nav class=\"help-list\" aria-label=\"Guides\"><ul>{list}</ul></nav>\n    \
         <details class=\"help-fold\"><summary>Guides</summary>\
         <nav aria-label=\"Guides\"><ul>{list}</ul></nav></details>\n  </header>\n  {shown}\n</body>\n</html>\n",
        escaped(&guide.title),
    )
}

/// `help`: the first guide.
pub async fn first(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    base: Option<Extension<Base>>,
) -> Response {
    let first = GUIDES.first().map_or("start", |(name, _)| *name);
    answer(&worlds, &headers, first, base)
}

/// `help/{guide}`: a guide by its name.
pub async fn guide(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    Path(name): Path<String>,
    base: Option<Extension<Base>>,
) -> Response {
    answer(&worlds, &headers, &name, base)
}

/// A guide, or why not. On a server with sign-in, a guide but the public
/// ones is for a session alone; with none, there is nothing to sign in to.
fn answer(
    worlds: &Worlds,
    headers: &HeaderMap,
    name: &str,
    base: Option<Extension<Base>>,
) -> Response {
    let Some(guide) = guides().iter().find(|g| g.name == name) else {
        return (
            StatusCode::NOT_FOUND,
            [(CONTENT_TYPE, "text/plain; charset=utf-8")],
            format!("There is no guide called {name:?}. The guides are at help."),
        )
            .into_response();
    };
    let base = base.map_or_else(String::new, |Extension(Base(b))| b.to_string());
    let reader = Reader::of(worlds, headers);
    if !reader.may_read(guide.name) {
        let why = if reader == Reader::Player {
            format!(
                "This guide is for GMs, who run worlds. What Charming is, and how to play, is at {base}/help/player."
            )
        } else {
            format!(
                "This guide is for those signed in. Sign in at {base}/, and open it again from there; what Charming is, and how it works, is at {base}/help/start."
            )
        };
        let status = if reader == Reader::Player {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::UNAUTHORIZED
        };
        return (
            status,
            [
                (CONTENT_TYPE, "text/plain; charset=utf-8"),
                (CACHE_CONTROL, "no-store"),
            ],
            why,
        )
            .into_response();
    }
    (
        [
            (CONTENT_TYPE, "text/html; charset=utf-8"),
            (SECURITY_POLICY, web::POLICY),
            (NO_SNIFF, "nosniff"),
            (REFERRER_POLICY, "no-referrer"),
            (CACHE_CONTROL, "no-cache"),
        ],
        page(guide, &base, reader),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        BOOKS, COOKBOOK, DESIGN, EXAMPLE, GLOSSARY, INSIDE, SPECIFICATION, anchor, book_guide,
        cleaned, commented, cookbook, design, glossary, guides, joined, language, referred,
        without_links,
    };

    #[test]
    fn a_pointer_into_charming_is_left_out_and_the_rule_kept() {
        // In brackets
        assert_eq!(
            cleaned("A world copies a map (see Maps in docs/engine/maps.md), and keeps it."),
            "A world copies a map, and keeps it."
        );
        assert_eq!(
            cleaned("It is checked (`load/maps.rs`) as it loads."),
            "It is checked as it loads."
        );
        // A bracket of the language's own is kept
        assert_eq!(
            cleaned("A wall (see Walls) stops it."),
            "A wall (see Walls) stops it."
        );
        // A passing mention, of a concept, goes; the sentence stays
        assert_eq!(
            cleaned(
                "* Watchers may only use `emit` effects, as described in FEATURES.md: rules do the rest"
            ),
            "* Watchers may only use `emit` effects: rules do the rest"
        );
        // A section in a file of its own, in `docs/engine/`, `docs/page/` or `docs/server/`, goes as
        // its document does
        assert_eq!(
            cleaned("Walls block sight, as described in docs/engine/maps.md, and doors do not."),
            "Walls block sight, and doors do not."
        );
        assert_eq!(
            cleaned("A map is drawn, as described in docs/page/maps.md, for the eye. It is kept."),
            "A map is drawn, for the eye. It is kept."
        );
        assert_eq!(
            cleaned("A token is sent, as described in docs/server/api-server.md, and kept."),
            "A token is sent, and kept."
        );
        assert_eq!(
            cleaned("A token is placed, as described in docs/features/maps.md, and kept."),
            "A token is placed, and kept."
        );
        assert_eq!(
            cleaned("| `circle` | Areas, matching the templates in docs/features/maps.md |"),
            "| `circle` | Areas, matching the templates |"
        );
        // A sentence which only points elsewhere goes as a whole
        assert_eq!(
            cleaned("Rolls are made by the engine. How they are shown is in PAGE.md."),
            "Rolls are made by the engine."
        );
        // A table's row keeps its cells
        assert_eq!(
            cleaned("| `circle` | Areas, matching the templates in FEATURES.md |"),
            "| `circle` | Areas, matching the templates |"
        );
        // Where content goes is the author's to know
        assert_eq!(
            cleaned("A tile set is a folder in `content/tilesets/<name>`."),
            "A tile set is a folder in `content/tilesets/<name>`."
        );
        // What is not built is said, in an author's words
        assert_eq!(
            cleaned("* Not built: a rule on an action"),
            "* Not yet in the language: a rule on an action"
        );
        assert_eq!(
            cleaned("* Not built: see What MVP 51 left in BACKLOG.md"),
            ""
        );
        // An example's comment
        assert_eq!(
            commented("    light {   # optional; see Senses and light in docs/engine/maps.md"),
            "    light {   # optional"
        );
        assert_eq!(
            commented("  trigger \"<name>\" { ... }   # see Triggers in docs/engine/maps.md"),
            "  trigger \"<name>\" { ... }"
        );
    }

    #[test]
    fn the_language_keeps_every_heading_and_example_and_nothing_of_how_it_is_built() {
        let specification = SPECIFICATION.as_str();
        let made = language(specification);
        let outside = |text: &str| -> Vec<String> {
            let mut code = false;
            let mut out = Vec::new();
            for line in text.lines() {
                if line.trim_start().starts_with("```") {
                    code = !code;
                } else if !code {
                    out.push(line.to_string());
                }
            }
            out
        };
        for line in outside(&made) {
            for m in INSIDE {
                assert!(!line.contains(m), "{m:?} is left in: {line}");
            }
            assert!(!line.contains("Not built"), "{line}");
        }
        assert!(made.contains("Not yet in the language"));
        // Every heading of every section, a level lower
        let headings: Vec<String> = outside(specification)
            .into_iter()
            .filter(|l| l.starts_with('#'))
            .map(|l| format!("#{}", l.replace("What is built", "What is available")))
            .collect();
        let now: Vec<String> = outside(&made)
            .into_iter()
            .filter(|l| l.starts_with('#') && l != "## Contents")
            .collect();
        assert_eq!(now, headings);
        // Its contents list each section
        let listed = made.split("## Contents").nth(1).unwrap_or_default();
        let sections = headings.iter().filter(|h| h.starts_with("## "));
        assert!(sections.clone().count() > 30, "every section is a heading");
        for section in sections {
            let words = section.trim_start_matches('#').trim_start();
            assert!(
                listed.contains(&format!("* [{words}]")),
                "{section} is not in the contents"
            );
        }
        // As many examples, each as long
        assert_eq!(
            made.matches("```").count(),
            specification.matches("```").count()
        );
        assert!(
            made.len() > specification.len() * 9 / 10,
            "most of it is kept"
        );
    }

    #[test]
    fn the_design_guide_shows_links_into_the_repository_as_words() {
        assert_eq!(
            without_links(
                "The [bell](../content/x.charmrpg#L9 'trigger \"bell\"') and [GM](help/gm#a) in [`x.md`](x.md)"
            ),
            "The bell and [GM](help/gm#a) in `x.md`"
        );
        let source = include_str!("../../../docs/SCENARIO_DESIGN.md");
        let made = design(source);
        // Its link to the glossary goes to the glossary's guide
        assert!(made.contains("[the glossary](help/glossary)"));
        let mut code = false;
        for line in made.lines() {
            if line.trim_start().starts_with("```") {
                code = !code;
            } else if !code {
                for m in INSIDE {
                    assert!(!line.contains(m), "{m:?} is left in: {line}");
                }
                for link in line.split("](").skip(1) {
                    assert!(
                        link.starts_with("help/") || link.starts_with("https://"),
                        "a link is left in: {line}"
                    );
                }
            }
        }
        assert!(made.contains("## Contents"));
        // The steps are listed under their part
        assert!(made.contains("  * [1. Know the table](help/design#1-know-the-table)"));
        assert!(made.contains("Choose a manual GM for a game of many rules"));
        // Every heading, and every example; not the sentence pointing to the
        // worked example, in a game system's repository of its own
        assert!(source.contains(EXAMPLE));
        let heads = |text: &str| text.lines().filter(|l| l.starts_with('#')).count();
        assert!(heads(&made) > heads(source));
        assert_eq!(made.matches("```").count(), source.matches("```").count());
        for told in [
            EXAMPLE,
            "a fifth edition scenario",
            "charming-rpg-system-fifth",
        ] {
            assert!(!made.contains(told), "{told:?} is shown");
        }
        assert!(!DESIGN.is_empty());
    }

    #[test]
    fn the_cookbook_guide_lists_every_recipe_and_leaves_the_repository_out() {
        let source = include_str!("../../../docs/COOKBOOK.md");
        let made = cookbook(source);
        let mut code = false;
        for line in made.lines() {
            if line.trim_start().starts_with("```") {
                code = !code;
            } else if !code {
                for m in INSIDE {
                    assert!(!line.contains(m), "{m:?} is left in: {line}");
                }
                for link in line.split("](").skip(1) {
                    assert!(
                        link.starts_with("help/") || link.starts_with("https://"),
                        "a link is left in: {line}"
                    );
                }
            }
        }
        // Each recipe, and each part of one, is in the contents, under the
        // cookbook's own address
        let mut fenced = false;
        let mut recipes = 0;
        let before = source.find("## Coming after").unwrap();
        for line in source[..before].lines() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
            } else if !fenced && (line.starts_with("## ") || line.starts_with("### ")) {
                let words = line.trim_start_matches('#').trim_start();
                assert!(
                    made.contains(&format!("[{words}](help/{COOKBOOK}#{})", anchor(words))),
                    "{words} is not in the contents"
                );
                recipes += 1;
            }
        }
        assert!(recipes > 40, "the recipes are listed");
        assert_eq!(made.matches("```").count(), source.matches("```").count());
        // What the language does not have yet is not a recipe
        assert!(!made.contains("Coming after"));
    }

    /// The glossary as a guide: every part in its contents, nothing of the
    /// repository, and its pointers into the language, the design guide and
    /// the cookbook made links to their headings there, which the served
    /// guides' test then follows.
    #[test]
    fn the_glossary_guide_links_its_words_to_the_other_guides() {
        let source = include_str!("../../../docs/GLOSSARY.md");
        let made = glossary(source);
        let mut code = false;
        for line in made.lines() {
            if line.trim_start().starts_with("```") {
                code = !code;
            } else if !code {
                for m in INSIDE {
                    assert!(!line.contains(m), "{m:?} is left in: {line}");
                }
                for link in line.split("](").skip(1) {
                    assert!(link.starts_with("help/"), "a link is left in: {line}");
                }
            }
        }
        for line in source.lines().filter(|l| l.starts_with("## ")) {
            let words = line.trim_start_matches('#').trim_start();
            assert!(
                made.contains(&format!("[{words}](help/{GLOSSARY}#{})", anchor(words))),
                "{words} is not in the contents"
            );
        }
        // A pointer to a heading of a served guide is a link to it; one to
        // what is not served goes, and its sentence stays
        assert!(made.contains("(see [Origins](help/language#origins))"));
        assert!(made.contains(
            "(see [Dice notation](help/language#dice-notation), and [Roll the game's own dice](help/cookbook#roll-the-game-s-own-dice))"
        ));
        assert!(made.contains(
            "[Grade a roll: a partial success](help/cookbook#grade-a-roll-a-partial-success)"
        ));
        assert!(made.contains("[Chapters](help/design#chapters)"));
        assert!(made.contains("[Ticks and passes](help/engine#ticks-and-passes)"));
        assert!(made.contains("**Tick** - everything one change sets off"));
    }

    /// A pointer to a heading of a sub-page of the language is a link to it
    /// in its guide; one to a heading which is not there, or a document
    /// which is not served, is left for `cleaned` to leave out.
    #[test]
    fn a_pointer_to_the_languages_sub_pages_is_a_link_to_its_guide() {
        assert_eq!(
            referred("A rule (see Origins in docs/dsl/rules.md) is heard."),
            "A rule (see [Origins](help/language#origins)) is heard."
        );
        assert_eq!(
            referred(
                "(see Dice notation in docs/dsl/dice.md, and Dice in a roll in docs/dsl/rolls.md)"
            ),
            "(see [Dice notation](help/language#dice-notation), and [Dice in a roll](help/language#dice-in-a-roll))"
        );
        // A list of headings of one page, one of which has an "and" of its own
        assert_eq!(
            referred("(see Procedures and Functions in docs/dsl/procedures.md)"),
            "(see [Procedures and Functions](help/language#procedures-and-functions))"
        );
        assert_eq!(
            referred("(see Procedures and Functions, and Tables in docs/dsl/procedures.md)"),
            "(see Procedures and Functions, and Tables in docs/dsl/procedures.md)"
        );
        assert_eq!(
            referred("(see Costs in docs/dsl/abilities.md)"),
            "(see Costs in docs/dsl/abilities.md)"
        );
        assert_eq!(
            referred("(see Walls in docs/dsl/nothing.md)"),
            "(see Walls in docs/dsl/nothing.md)"
        );
        // And the passage which is left goes
        assert_eq!(
            cleaned(&referred(
                "A trap (see Costs in docs/dsl/abilities.md) is sprung."
            )),
            "A trap is sprung."
        );
    }

    /// The engine's, the page's and the server's documents as guides: each
    /// made from its index and its sub-pages in the index's order, every
    /// heading and example kept but what a guide leaves out, nothing of the
    /// repository shown, and every link a link to a guide.
    #[test]
    fn the_engine_the_page_and_the_server_are_guides_of_their_documents() {
        for (guide, title) in [
            ("engine", "# How a World Runs"),
            ("page", "# The page"),
            ("server", "# Running Charming"),
        ] {
            let book = BOOKS.iter().find(|b| b.guide == guide).unwrap();
            assert!(book.pages.len() >= 8, "{guide}: its sub-pages are read");
            let made = book_guide(book);
            let source = joined(guide);
            assert!(made.starts_with(title), "{guide}: {}", &made[..40]);
            let mut code = false;
            let mut headings = Vec::new();
            for line in made.lines() {
                if line.trim_start().starts_with("```") {
                    code = !code;
                } else if !code {
                    for m in INSIDE {
                        assert!(!line.contains(m), "{guide}: {m:?} is left in: {line}");
                    }
                    assert!(!line.contains("Not built"), "{guide}: {line}");
                    for link in line.split("](").skip(1) {
                        assert!(
                            link.starts_with("help/") || link.starts_with("https://"),
                            "{guide}: a link is left in: {line}"
                        );
                    }
                    if line.starts_with('#') && line != "## Contents" {
                        headings.push(line.to_string());
                    }
                }
            }
            // Every heading of every sub-page, a level lower, after the title
            let mut code = false;
            let mut wanted = vec![title.to_string()];
            for line in source.lines() {
                if line.trim_start().starts_with("```") {
                    code = !code;
                } else if !code && line.starts_with('#') {
                    let line = line.replace("Not built", "Not yet in Charming");
                    wanted.push(format!("#{line}"));
                }
            }
            assert_eq!(headings, wanted, "{guide}: every heading is kept");
            // Its contents list each section
            let listed = made.split("## Contents").nth(1).unwrap_or_default();
            let sections = wanted.iter().filter(|h| h.starts_with("## "));
            assert!(sections.clone().count() >= 5, "{guide}: its sections");
            for section in sections {
                let words = section.trim_start_matches('#').trim_start();
                assert!(
                    listed.contains(&format!("* [{words}](help/{guide}#{})", anchor(words))),
                    "{guide}: {section} is not in the contents"
                );
            }
            // As many examples, each as long
            assert_eq!(made.matches("```").count(), source.matches("```").count());
            assert!(made.len() > source.len() * 8 / 10, "{guide}: most is kept");
        }
        // What is not built is said so
        let engine = guides().iter().find(|g| g.name == "engine").unwrap();
        assert!(engine.body.contains("Not yet in Charming"));
        // What tells how this server is held together is left out, whole or
        // by heading, and what it names with it
        let server = book_guide(BOOKS.iter().find(|b| b.guide == "server").unwrap());
        for left in [
            "Backing up",
            "Certificates",
            "Signing in with Google",
            "Sessions in cookies",
            "Tokens on the server",
            "Traces, logs and metrics",
            "The file store",
            "The users' store",
        ] {
            assert!(
                !server
                    .lines()
                    .any(|l| l.trim_start_matches('#').trim() == left),
                "{left:?} is a heading"
            );
        }
        for told in ["secrets.key", "charming_session", "files.key"] {
            assert!(!server.contains(told), "{told:?} is shown");
        }
        let page = book_guide(BOOKS.iter().find(|b| b.guide == "page").unwrap());
        for left in ["The page's security policy", "Module budget", "Safety"] {
            assert!(
                !page
                    .lines()
                    .any(|l| l.trim_start_matches('#').trim() == left),
                "{left:?} is a heading"
            );
        }
        // And a pointer into what is left out is no link
        assert_eq!(
            referred("(see Sessions in docs/server/signing-in.md)"),
            "(see Sessions in docs/server/signing-in.md)"
        );
        // A heading which says "Not built" is shown as the guide says it
        assert_eq!(
            referred("(see Not built on maps in docs/engine/maps.md)"),
            "(see [Not yet in Charming on maps](help/engine#not-yet-in-charming-on-maps))"
        );
        assert_eq!(
            referred("(see Maps in docs/engine/maps.md)"),
            "(see [Maps](help/engine#maps))"
        );
        assert_eq!(
            referred(
                "(see Reading a map in docs/dsl/maps.md, and The map screen in docs/page/maps.md)"
            ),
            "(see [Reading a map](help/language#reading-a-map), and [The map screen](help/page#the-map-screen))"
        );
    }

    /// A link from one served document to another goes to its guide.
    #[test]
    fn a_link_to_a_document_served_as_a_guide_goes_to_the_guide() {
        assert_eq!(
            without_links("The words are in [the glossary](GLOSSARY.md)."),
            "The words are in [the glossary](help/glossary)."
        );
        assert_eq!(
            without_links("See [the cookbook](docs/COOKBOOK.md)."),
            "See [the cookbook](help/cookbook)."
        );
        assert_eq!(without_links("[DSL](../DSL.md)"), "DSL");
    }

    /// The scenario guide's later steps link to recipes by their words, so a
    /// recipe renamed in `docs/COOKBOOK.md` fails here, not as a dead link.
    #[test]
    fn each_recipe_the_scenario_guide_names_is_a_heading_of_the_cookbook() {
        let script = include_str!("../web/guide.js");
        let start = script
            .find("const LATER = [")
            .expect("LATER is in guide.js");
        let list = &script[start..start + script[start..].find("];").unwrap()];
        let source = include_str!("../../../docs/COOKBOOK.md");
        let headings: Vec<&str> = source
            .lines()
            .filter_map(|l| l.strip_prefix("## "))
            .collect();
        let mut named = 0;
        for line in list.lines().skip(1) {
            // `["Lay the trail", "React to an event; Spring a trap"],`
            let quoted: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
            let Some(recipes) = quoted.get(1) else {
                continue;
            };
            for recipe in recipes.split("; ") {
                assert!(
                    headings.contains(&recipe),
                    "{recipe:?} is no recipe of docs/COOKBOOK.md"
                );
                named += 1;
            }
        }
        assert!(named >= 6, "the recipes are read from guide.js");
    }
}
