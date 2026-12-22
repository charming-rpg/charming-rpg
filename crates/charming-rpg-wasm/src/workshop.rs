//! A file's structure, for the workshop's Structure view, and edits made to
//! it (see The text and the structure in MVP44.md). It reads HCL and CSV as
//! `charming-rpg fmt` does, and knows nothing of any game, so the Structure view
//! and the text follow each other as the designer types, with no request
//! to the server.

use charming_rpg_dsl::chosen::{EndingWords, Reward, ending_hcl};
use charming_rpg_dsl::structure::{self, CsvEdit, Edit};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{answer, with_input};

/// A file: its path, which says what kind of file it is, and its text.
#[derive(Deserialize)]
struct File {
    path: String,
    text: String,
}

/// A file and a change to it.
#[derive(Deserialize)]
struct Changing {
    path: String,
    text: String,
    edit: Value,
}

/// The structure of `{"path", "text"}`: `{"structure": ...}`, or
/// `{"unreadable": {"line", "column", "message"}}`.
pub fn structure_of(asked: &str) -> Value {
    let Ok(file) = serde_json::from_str::<File>(asked) else {
        return json!({ "error": "not a file" });
    };
    match structure::of_file(&file.path, &file.text) {
        Ok(s) => json!({ "structure": s }),
        Err(e) => json!({ "unreadable": e }),
    }
}

/// `{"path", "text", "edit"}` with the edit made: `{"text": ...}`, or
/// `{"error": ...}` saying why it cannot be.
pub fn edited(asked: &str) -> Value {
    let Ok(changing) = serde_json::from_str::<Changing>(asked) else {
        return json!({ "error": "not a file and an edit" });
    };
    let out = if charming_rpg_dsl::has_extension(&changing.path, "csv") {
        serde_json::from_value::<CsvEdit>(changing.edit)
            .map_err(|e| e.to_string())
            .and_then(|e| structure::edit_csv(&changing.text, &e))
    } else if charming_rpg_dsl::is_content_file(&changing.path) {
        serde_json::from_value::<Edit>(changing.edit)
            .map_err(|e| e.to_string())
            .and_then(|e| structure::edit_hcl(&changing.text, &e))
    } else {
        Err("only an HCL or CSV file is changed by its structure".into())
    };
    match out {
        Ok(text) => json!({ "text": text }),
        Err(e) => json!({ "error": e }),
    }
}

/// An ending asked for as its block: `{"name", "words", "rewards"}`, its
/// words as `charming_rpg_dsl::chosen::EndingWords` and each reward as a
/// `Reward`, answered `{"text": "ending \"name\" { ... }\n"}` for
/// `{"edit": "set_block"}` to put in a file, or `{"error": ...}` (see
/// Endings in docs/dsl/scenarios.md).
pub fn ending_block(asked: &str) -> Value {
    #[derive(Deserialize)]
    struct Ending {
        name: String,
        #[serde(default)]
        words: EndingWords,
        #[serde(default)]
        rewards: Vec<Reward>,
    }
    match serde_json::from_str::<Ending>(asked) {
        Ok(e) => json!({ "text": ending_hcl(&e.name, &e.words, &e.rewards) }),
        Err(e) => json!({ "error": e.to_string() }),
    }
}

fn respond(json: &Value) -> *mut u8 {
    answer(&json.to_string())
}

/// See `structure_of`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn structure(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| {
        let out = unsafe { with_input(ptr, len, structure_of) };
        respond(&out.unwrap_or_else(|| json!({ "error": "not text" })))
    })
}

/// See `ending_block`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ending(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| {
        let out = unsafe { with_input(ptr, len, ending_block) };
        respond(&out.unwrap_or_else(|| json!({ "error": "not text" })))
    })
}

/// See `edited`.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn edit(ptr: *mut u8, len: usize) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| {
        let out = unsafe { with_input(ptr, len, edited) };
        respond(&out.unwrap_or_else(|| json!({ "error": "not text" })))
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::*;

    #[test]
    fn a_file_goes_to_its_structure_and_an_edit_back_to_text() {
        let file = json!({ "path": "a.charmrpg", "text": "entity \"a\" {\n  STR = 3\n}\n" });
        let s = structure_of(&file.to_string());
        assert_eq!(s["structure"]["kind"], "hcl");
        assert_eq!(s["structure"]["elements"][0]["body"][0]["value"], "3");
        let asked = json!({
            "path": "a.charmrpg",
            "text": file["text"],
            "edit": { "edit": "set_value", "at": [0, 0], "value": "4" },
        });
        assert_eq!(
            edited(&asked.to_string())["text"],
            "entity \"a\" {\n  STR = 4\n}\n"
        );
        let broken = json!({ "path": "a.charmrpg", "text": "entity {" });
        assert_eq!(structure_of(&broken.to_string())["unreadable"]["line"], 1);
        let csv = json!({
            "path": "a.csv",
            "text": "id,n\na,1\n",
            "edit": { "edit": "set_cell", "row": 0, "column": 1, "value": "2" },
        });
        assert_eq!(edited(&csv.to_string())["text"], "id,n\na,2\n");
        let wrong = json!({ "path": "a.charmrpg", "text": "", "edit": { "edit": "fly" } });
        assert!(edited(&wrong.to_string())["error"].is_string());
    }

    #[test]
    fn an_ending_is_written_as_its_block_and_put_in_a_file() {
        let asked = json!({
            "name": "won",
            "words": { "label": "Won", "rewards": "100 XP each" },
            "rewards": [{
                "procedure": "gain_xp",
                "to": { "param": "who", "whom": {"kind": "seated"} },
                "values": [{ "name": "amount", "value": {"kind": "number", "value": "100"} }],
            }],
        });
        let block = ending_block(&asked.to_string())["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(
            block,
            "ending \"won\" {\n  label   = \"Won\"\n  rewards = \"100 XP each\"\n\n  effect \"gain_xp\" {\n    for_each = seated()\n    who      = each\n    amount   = 100\n  }\n}\n"
        );
        let put = json!({
            "path": "endings.charmrpg",
            "text": "",
            "edit": { "edit": "set_block", "at": [], "text": block },
        });
        assert_eq!(edited(&put.to_string())["text"], block);
        assert!(ending_block("{}")["error"].is_string());
    }
}
