//! A theme's files: stylesheets and SVG pictures (see Themes in docs/dsl/sheets.md).
//! Content can carry them, so they are checked here to be only what they
//! say: SVG a picture, never code, and CSS kept to the sheet it styles. The
//! loader checks them, and the server checks them again as it serves them.

/// The most a theme's file may hold, in bytes.
pub const MAX_THEME_FILE: usize = 512 * 1024;

/// Whether a name can be a theme's file: a plain name, in the theme's own
/// folder, of a stylesheet or a picture.
pub fn is_theme_file(name: &str) -> bool {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !name.starts_with('.');
    plain && (name.ends_with(".css") || name.ends_with(".svg"))
}

/// What is wrong with an SVG file, if anything: a script, an element which
/// holds other documents, an event attribute, or a reference outside the
/// file.
pub fn svg_problem(text: &str) -> Option<String> {
    if text.len() > MAX_THEME_FILE {
        return Some(format!("it is larger than {} KB", MAX_THEME_FILE / 1024));
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("<!entity") {
        return Some("it declares an entity, which can reach outside the file".into());
    }
    // A DOCTYPE can give an element attributes the file never shows, such
    // as an `onload`; a picture needs none, so any `<!` but a comment or
    // character data is refused.
    let mut rest = lower.as_str();
    while let Some(at) = rest.find("<!") {
        rest = &rest[at + 2..];
        if !rest.starts_with("--") && !rest.starts_with("[cdata[") {
            let word: String = rest.chars().take_while(char::is_ascii_alphabetic).collect();
            return Some(format!(
                "it has a declaration, `<!{word}`, which a picture of a theme does not need, and which can add what the file does not show"
            ));
        }
    }
    // A character reference or a CSS escape can spell `url(` or `on` where
    // the check reads something else.
    if lower.contains("&#") || style_text(&lower).contains('\\') {
        return Some("it has a character reference (`&#...;`) or an escape (`\\`), which can hide what it names; write it out".into());
    }
    if !lower.contains("<svg") {
        return Some("it has no `<svg>` element".into());
    }
    for tag in tags(&lower) {
        let name = tag.name;
        // `<s:style>` is a `<style>` to a browser, if `s` is SVG's namespace.
        if let Some((prefix, _)) = name.split_once(':') {
            return Some(format!(
                "it has `<{name}>`, an element with a prefix, `{prefix}:`; a picture writes SVG's own names, with none"
            ));
        }
        if matches!(
            name,
            "script"
                | "foreignobject"
                | "iframe"
                | "embed"
                | "object"
                | "audio"
                | "video"
                | "image"
                | "feimage"
                | "a"
        ) {
            return Some(format!(
                "it has a `<{name}>` element, which a picture of a theme cannot have"
            ));
        }
        for (key, value) in tag.attributes {
            if key.starts_with("on") {
                return Some(format!(
                    "it has an event attribute, `{key}`, which runs code"
                ));
            }
            if (key == "href" || key.ends_with(":href")) && !value.starts_with('#') {
                return Some(format!(
                    "`{key}` refers to `{value}`, outside the file; a picture can refer only to its own elements, with `#id`"
                ));
            }
            if let Some(problem) = outside_reference(&value) {
                return Some(problem);
            }
        }
    }
    if let Some(problem) = outside_reference(&style_text(&lower)) {
        return Some(problem);
    }
    None
}

/// The ids of an SVG file's elements, in the order written, for a figure's
/// anchors.
pub fn svg_ids(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for tag in tags(text) {
        for (key, value) in tag.attributes {
            if key == "id" && !ids.contains(&value) {
                ids.push(value);
            }
        }
    }
    ids
}

/// The `viewBox` of an SVG file's outermost element, as written, so a
/// client can draw over the picture in its own coordinates.
pub fn svg_view_box(text: &str) -> Option<String> {
    let svg = tags(text).into_iter().find(|t| t.name == "svg")?;
    let found = svg.attributes.into_iter().find(|(k, _)| k == "viewbox")?;
    let fine = found
        .1
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '.' | '-' | ','));
    fine.then_some(found.1)
}

/// What is wrong with a theme's stylesheet, if anything. It must not fetch
/// anything but the theme's own files, and its braces must match, so the
/// selector it is served inside holds all of it.
pub fn css_problem(text: &str) -> Option<String> {
    if text.len() > MAX_THEME_FILE {
        return Some(format!("it is larger than {} KB", MAX_THEME_FILE / 1024));
    }
    let Some(code) = without_comments_and_strings(text) else {
        return Some("a comment or text in quotes does not end".into());
    };
    let lower = code.to_ascii_lowercase();
    if lower.contains("@import") {
        return Some("it has `@import`; a theme's stylesheet is one file".into());
    }
    if lower.contains("expression(") || lower.contains("javascript:") {
        return Some("it has something which runs code".into());
    }
    // An escape can spell `@import` or `url(` where the check reads
    // something else; in quotes it is only text, such as `"\\201C"`.
    if lower.contains('\\') {
        return Some(
            "it has an escape (`\\`) outside quotes, which can hide what it names; write it out"
                .into(),
        );
    }
    // These fetch by a name in quotes, which `url(...)` below would not see.
    for fetching in ["image-set(", "src("] {
        if lower.contains(fetching) {
            return Some(format!(
                "it has `{fetching}`, which can fetch from outside the theme; use `url(...)` with one of the theme's own files"
            ));
        }
    }
    if lower.contains("</") {
        return Some("it has `</`, which a stylesheet does not need".into());
    }
    let mut depth = 0usize;
    for c in code.chars() {
        match c {
            '{' => depth += 1,
            '}' => match depth.checked_sub(1) {
                Some(d) => depth = d,
                None => return Some("it has a `}` with no `{` before it".into()),
            },
            _ => {}
        }
    }
    if depth != 0 {
        return Some("it has a `{` with no `}` after it".into());
    }
    // `url(...)` with the quotes kept, to see what it names.
    let mut rest = text.to_ascii_lowercase();
    while let Some(at) = rest.find("url(") {
        let after = &rest[at + 4..];
        let end = after.find(')').unwrap_or(after.len());
        let target = after[..end].trim().trim_matches(['"', '\'']).to_string();
        let own =
            target.starts_with('#') || is_theme_file(target.split('#').next().unwrap_or_default());
        if !own {
            return Some(format!(
                "`url({target})` is not one of the theme's own files; a stylesheet can use only those, by name, e.g. `url(\"marks.svg#gem\")`"
            ));
        }
        rest = after[end..].to_string();
    }
    None
}

/// A theme's stylesheet as it is served: inside the selector of the sheets
/// which use it, by CSS nesting, so it cannot style the rest of the page.
/// Declarations written outside any rule, such as colour tokens, apply to
/// the sheet itself.
pub fn scoped_css(theme: &str, text: &str) -> String {
    format!(".sheet[data-themes~=\"{theme}\"] {{\n{text}\n}}\n")
}

/// The name of the theme a `theme.charmrpg` declares, to scope its stylesheet
/// as it is served.
pub fn theme_name(text: &str) -> Option<String> {
    let body = hcl_edit::parser::parse_body(text).ok()?;
    body.into_blocks()
        .find(|b| b.ident.as_str() == "theme")
        .and_then(|b| b.labels.first().map(|l| l.as_str().to_string()))
}

/// The text of every `<style>` element and `style` attribute.
fn style_text(lower: &str) -> String {
    let mut out = String::new();
    let mut rest = lower;
    while let Some(at) = rest.find("<style") {
        let after = &rest[at..];
        let end = after.find("</style").unwrap_or(after.len());
        out.push_str(&after[..end]);
        rest = &after[end..];
        if rest.is_empty() {
            break;
        }
        rest = &rest[1..];
    }
    if out.contains("@import") {
        return "url(@import)".into();
    }
    out
}

/// What is wrong with a reference in a picture, if it reaches outside it.
fn outside_reference(value: &str) -> Option<String> {
    if value.contains("javascript:") {
        return Some("it has a `javascript:` link, which runs code".into());
    }
    let mut rest = value;
    while let Some(at) = rest.find("url(") {
        let after = rest[at + 4..].trim_start().trim_start_matches(['"', '\'']);
        if !after.starts_with('#') {
            return Some("it has a `url(...)` outside the file; a picture can refer only to its own elements, with `url(#id)`".into());
        }
        rest = after;
    }
    None
}

struct Tag<'t> {
    name: &'t str,
    attributes: Vec<(String, String)>,
}

/// The opening tags of an XML text, with their attributes. Comments,
/// processing instructions and character data are left out. It reads only
/// as much XML as a check needs.
fn tags(text: &str) -> Vec<Tag<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix("!--") {
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        if let Some(after) = rest
            .strip_prefix("![cdata[")
            .or_else(|| rest.strip_prefix("![CDATA["))
        {
            rest = after.find("]]>").map_or("", |end| &after[end + 3..]);
            continue;
        }
        if rest.starts_with(['/', '?', '!']) {
            continue;
        }
        let end = tag_end(rest);
        let inside = &rest[..end];
        rest = &rest[end.min(rest.len())..];
        let name_end = inside
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .unwrap_or(inside.len());
        let name = &inside[..name_end];
        out.push(Tag {
            name,
            attributes: attributes(&inside[name_end..]),
        });
    }
    out
}

/// Where a tag ends, at its `>`, outside quotes.
fn tag_end(text: &str) -> usize {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return i,
            _ => {}
        }
    }
    text.len()
}

/// The attributes of a tag, as `key="value"` or `key='value'`. Keys are
/// lowercase.
fn attributes(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let Some(eq) = rest.find('=') else {
            // A key with no value, e.g. `<x onload>`, still counts.
            for key in rest.split_whitespace() {
                out.push((key.to_ascii_lowercase(), String::new()));
            }
            return out;
        };
        let key = rest[..eq].trim();
        for bare in key.split_whitespace().rev().skip(1) {
            out.push((bare.to_ascii_lowercase(), String::new()));
        }
        let key = key.split_whitespace().last().unwrap_or_default();
        let after = rest[eq + 1..].trim_start();
        let (value, next) = match after.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let body = &after[1..];
                let end = body.find(q).unwrap_or(body.len());
                (&body[..end], &body[(end + 1).min(body.len())..])
            }
            _ => {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            }
        };
        out.push((key.to_ascii_lowercase(), value.trim().to_string()));
        rest = next;
    }
}

/// CSS with comments and quoted text taken out, or `None` if a comment or
/// a string does not end.
fn without_comments_and_strings(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut closed = false;
                while let Some(c) = chars.next() {
                    if c == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return None;
                }
            }
            // A new line ends a string in CSS, unclosed, so what follows it is
            // read as rules again.
            '"' | '\'' => {
                let mut closed = false;
                while let Some(d) = chars.next() {
                    if d == '\\' {
                        chars.next();
                    } else if d == c {
                        closed = true;
                        break;
                    } else if d == '\n' || d == '\r' || d == '\u{c}' {
                        break;
                    }
                }
                if !closed {
                    return None;
                }
                out.push_str("\"\"");
            }
            other => out.push(other),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_only_a_picture() {
        let fine = r##"<svg xmlns="http://www.w3.org/2000/svg"><g id="torso"><use href="#gem"/></g><path id="gem" fill="url(#shade)"/></svg>"##;
        assert_eq!(svg_problem(fine), None);
        assert_eq!(svg_ids(fine), ["torso", "gem"]);
        for bad in [
            "<svg><script>alert(1)</script></svg>",
            "<svg onload=\"x()\"></svg>",
            "<svg><foreignObject></foreignObject></svg>",
            "<svg><use href=\"other.svg#a\"/></svg>",
            "<svg><use xlink:href='http://x/a.svg#a'/></svg>",
            "<svg><rect fill=\"url(http://x/y)\"/></svg>",
            "<svg><style>@import url(x.css);</style></svg>",
            "<!DOCTYPE svg [<!ENTITY x SYSTEM \"file:///etc\">]><svg></svg>",
            "<svg><a href=\"#x\">x</a></svg>",
            // Ways round the checks found by a security review (see What
            // players send in BACKLOG.md)
            "<!DOCTYPE svg [<!ATTLIST svg onload CDATA \"alert(1)\">]><svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            "<!doctype svg><svg></svg>",
            "<svg><s:style xmlns:s=\"http://www.w3.org/2000/svg\">@import url(x.css);</s:style></svg>",
            "<svg><s:script xmlns:s=\"http://www.w3.org/2000/svg\">alert(1)</s:script></svg>",
            "<svg><rect fill=\"&#117;rl(http://x/y)\"/></svg>",
            "<svg><style>rect { fill: u\\72l(http://x/y) }</style></svg>",
        ] {
            assert!(svg_problem(bad).is_some(), "{bad}");
        }
        // A comment and character data are still fine.
        assert_eq!(
            svg_problem("<svg><!-- a note --><style><![CDATA[rect { fill: red }]]></style></svg>"),
            None
        );
    }

    #[test]
    fn a_stylesheet_stays_in_its_scope() {
        let fine = "--paper: #fdf6e3;\n.sheet-stat { background: url(\"marks.svg#gem\"); }\n/* } */ .x::after { content: \"}\"; }";
        assert_eq!(css_problem(fine), None);
        for bad in [
            "} body { display: none; }",
            ".a { color: red;",
            "@import url(x.css);",
            ".a { background: url(https://x/y.png); }",
            ".a { background: url(../../secret.svg); }",
            "/* open",
            // Ways round the checks found by a security review (see What
            // players send in BACKLOG.md)
            ".a { content: \"\n} } body { display: none } .b { content: \" }",
            "@\\69mport url(x.css);",
            ".a { background: u\\72l(https://x/y.png); }",
            ".a { background: image-set(\"https://x/y.png\" 1x); }",
        ] {
            assert!(css_problem(bad).is_some(), "{bad}");
        }
        // An escape in quotes is only text.
        assert_eq!(css_problem(".q::before { content: \"\\201C\"; }"), None);
        assert!(scoped_css("mysystem", ".a{}").starts_with(".sheet[data-themes~=\"mysystem\"] {"));
    }
}
