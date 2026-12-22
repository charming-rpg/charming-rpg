//! Reading CSV files for tables (see Tables in docs/dsl/tables.md): RFC 4180, UTF-8, with the
//! position of every cell, so errors can name the line and column.

use std::ops::Range;

/// One cell: its text, with quotes undone, and where it is in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cell {
    pub(crate) text: String,
    pub(crate) at: Range<usize>,
}

/// The records of a CSV file, header first. Blank lines are skipped, and a
/// leading byte order mark is ignored. An error gives where it is.
pub(crate) fn parse(text: &str) -> Result<Vec<Vec<Cell>>, (usize, String)> {
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let bytes = text.as_bytes();
    let mut records = Vec::new();
    let mut record: Vec<Cell> = Vec::new();
    let mut i = start;
    // Whether the record so far is one empty, unquoted cell: a blank line.
    let mut blank = true;
    loop {
        let cell_start = i;
        let mut value = String::new();
        let quoted = bytes.get(i) == Some(&b'"');
        if quoted {
            i += 1;
            loop {
                match bytes.get(i) {
                    None => {
                        return Err((cell_start, "this quoted cell has no closing `\"`".into()));
                    }
                    Some(b'"') if bytes.get(i + 1) == Some(&b'"') => {
                        value.push('"');
                        i += 2;
                    }
                    Some(b'"') => {
                        i += 1;
                        break;
                    }
                    Some(_) => {
                        let rest = &text[i..];
                        let next = rest.find('"').unwrap_or(rest.len());
                        value.push_str(&rest[..next]);
                        i += next;
                    }
                }
            }
            if !matches!(bytes.get(i), None | Some(b',' | b'\n' | b'\r')) {
                return Err((
                    i,
                    "text after a closing `\"`; a quote inside a quoted cell is written twice, `\"\"`"
                        .into(),
                ));
            }
        } else {
            let rest = &text[i..];
            let end = rest.find([',', '\n', '\r']).unwrap_or(rest.len());
            let raw = &rest[..end];
            if let Some(q) = raw.find('"') {
                return Err((
                    i + q,
                    "a `\"` inside a cell which does not start with one; put the whole cell in quotes, and write the `\"` twice"
                        .into(),
                ));
            }
            value.push_str(raw);
            i += end;
        }
        blank = blank && record.is_empty() && !quoted && value.is_empty();
        record.push(Cell {
            text: value,
            at: cell_start..i,
        });
        match bytes.get(i) {
            Some(b',') => {
                i += 1;
                blank = false;
            }
            Some(b'\r') if bytes.get(i + 1) == Some(&b'\n') => {
                i += 2;
                finish(&mut records, &mut record, blank);
                blank = true;
            }
            Some(b'\n' | b'\r') => {
                i += 1;
                finish(&mut records, &mut record, blank);
                blank = true;
            }
            _ => {
                finish(&mut records, &mut record, blank);
                return Ok(records);
            }
        }
    }
}

fn finish(records: &mut Vec<Vec<Cell>>, record: &mut Vec<Cell>, blank: bool) {
    let done = std::mem::take(record);
    if !blank {
        records.push(done);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str) -> Vec<Vec<String>> {
        parse(text)
            .unwrap()
            .into_iter()
            .map(|r| r.into_iter().map(|c| c.text).collect())
            .collect()
    }

    #[test]
    fn reads_records_and_quotes() {
        assert_eq!(
            texts("id,name\nstone,\"Round, rock\"\r\n\nbone,\"Say \"\"bonk\"\"\"\n"),
            vec![
                vec!["id", "name"],
                vec!["stone", "Round, rock"],
                vec!["bone", "Say \"bonk\""],
            ]
        );
    }

    #[test]
    fn keeps_empty_cells_and_lines_in_quotes() {
        assert_eq!(
            texts("\u{feff}a,b,c\n,,\n\"one\ntwo\",x,"),
            vec![
                vec!["a", "b", "c"],
                vec!["", "", ""],
                vec!["one\ntwo", "x", ""]
            ]
        );
    }

    #[test]
    fn knows_where_each_cell_is() {
        let records = parse("a,b\nstone,\"x\"\n").unwrap();
        assert_eq!(records[1][0].at, 4..9);
        assert_eq!(records[1][1].at, 10..13);
    }

    #[test]
    fn reports_quotes_out_of_place() {
        assert_eq!(parse("a\n\"open").unwrap_err().0, 2);
        assert_eq!(parse("a\nsay \"hi\"").unwrap_err().0, 6);
        assert_eq!(parse("a\n\"hi\"x").unwrap_err().0, 6);
    }
}
