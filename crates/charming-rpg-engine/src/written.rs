//! What a player writes into the world, such as a note (see Notes in
//! docs/engine/sheets.md): plain text, of a length the world can keep, held to it
//! however it is sent, as another client may not show it as text, and the
//! world's record carries what was kept.

/// The most characters a player writes into one attribute.
pub const MAX_WRITTEN: usize = 20_000;

/// The text as it is kept, or why it is not, about `what`, e.g. "Notes":
/// at most `MAX_WRITTEN` characters; new lines and tabs, with a new line
/// sent as `\r\n` or `\r` kept as `\n`, but no other control character;
/// and no markup, which is a `<` starting a tag, a closing tag, a comment
/// or a declaration, as `<b`, `</`, `<!` or `<?` do. A `<` before a space,
/// a digit or anything else, as in "HP < 5" or "<3", is kept.
pub fn plain_text(text: &str, what: &str) -> Result<String, String> {
    plain_text_within(text, what, MAX_WRITTEN)
}

/// `plain_text` with a limit of its own, for the shorter texts users send:
/// a reason, a label, the words of a drawing.
pub fn plain_text_within(text: &str, what: &str, most: usize) -> Result<String, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let length = text.chars().count();
    if length > most {
        return Err(format!(
            "{what} can be at most {most} characters, and this is {length}."
        ));
    }
    if let Some(c) = text
        .chars()
        .find(|c| c.is_control() && *c != '\n' && *c != '\t')
    {
        return Err(format!(
            "{what} is plain text, and this has a control character (U+{:04X}) in it.",
            u32::from(c)
        ));
    }
    let all: Vec<char> = text.chars().collect();
    for (at, c) in all.iter().copied().enumerate() {
        if let Some(what_it_is) = unseen(&all, at) {
            return Err(format!(
                "{what} is plain text, and this has {what_it_is} (U+{:04X}) in it, which cannot be seen, so it may not say what it seems.",
                u32::from(c)
            ));
        }
    }
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let tag = c == '<'
            && chars
                .peek()
                .is_some_and(|(_, n)| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?'));
        if tag {
            let looks: String = text[at..]
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '>')
                .take(12)
                .collect();
            return Err(format!(
                "{what} is plain text, and `{looks}` would read as markup, which is not kept. Put a space after the `<`, or leave it out."
            ));
        }
    }
    Ok(text)
}

/// What a character is, if it cannot be seen and may change what text seems
/// to say, or hide that two texts differ: a bidirectional override or
/// isolate, a zero-width space, joiner or mark, or a byte order mark. A
/// zero-width joiner between two emoji, which joins them, is let be.
fn unseen(text: &[char], at: usize) -> Option<&'static str> {
    match text[at] {
        '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => {
            Some("a character which changes the direction of the text")
        }
        '\u{200B}' | '\u{200C}' | '\u{FEFF}' => Some("a zero-width character"),
        '\u{200D}' => {
            let joins = |c: Option<&char>| c.is_some_and(|c| !c.is_ascii() && !c.is_alphanumeric());
            let before = at.checked_sub(1).and_then(|b| text.get(b));
            (!(joins(before) && joins(text.get(at + 1)))).then_some("a zero-width character")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_which_cannot_be_seen_is_refused_but_for_emoji_joined() {
        for bad in [
            "a\u{202E}b",
            "a\u{2066}b",
            "a\u{200B}b",
            "a\u{200C}b",
            "\u{FEFF}a",
            "a\u{200D}b",
            "\u{200D}",
            "a\u{200D}",
        ] {
            let said = plain_text(bad, "Notes").unwrap_err();
            assert!(said.contains("cannot be seen"), "{bad:?}: {said}");
        }
        for fine in [
            "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
            "caf\u{e9} \u{1F600}",
        ] {
            assert_eq!(plain_text(fine, "Notes").as_deref(), Ok(fine));
        }
    }

    #[test]
    fn plain_text_is_kept_and_new_lines_are_one_kind() {
        assert_eq!(
            plain_text("Find the sword.\r\nHP < 5, <3\ttabbed\rend", "Notes"),
            Ok("Find the sword.\nHP < 5, <3\ttabbed\nend".into())
        );
        assert_eq!(plain_text("", "Notes"), Ok(String::new()));
        assert_eq!(plain_text("a -> b > c", "Notes"), Ok("a -> b > c".into()));
    }

    #[test]
    fn markup_is_refused_saying_what_looks_like_it() {
        for (text, looks) in [
            ("Hi <script>alert(1)</script>", "<script"),
            ("<b>bold</b>", "<b"),
            ("end </p>", "</p"),
            ("<!-- hidden -->", "<!--"),
            ("<?xml", "<?xml"),
            ("<img/src=x/onerror=alert(1)>", "<img/src=x/o"),
        ] {
            let said = plain_text(text, "Notes").unwrap_err();
            assert!(said.contains(&format!("`{looks}`")), "{text}: {said}");
            assert!(said.starts_with("Notes is plain text"), "{said}");
        }
    }

    #[test]
    fn control_characters_and_too_much_are_refused() {
        let said = plain_text("bell\u{7}", "Notes").unwrap_err();
        assert!(said.contains("U+0007"), "{said}");
        assert!(plain_text("zero\u{0}width", "Notes").is_err());
        let most = "é".repeat(MAX_WRITTEN);
        assert_eq!(
            plain_text(&most, "Notes").map(|t| t.chars().count()),
            Ok(MAX_WRITTEN)
        );
        let said = plain_text(&format!("{most}x"), "Notes").unwrap_err();
        assert!(said.contains("at most 20000 characters"), "{said}");
    }
}
