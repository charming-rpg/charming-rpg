//! The engine's previews for making a character, `creation.wasm`: what a
//! choice would do before it is made, the sheet as it would leave it, and
//! how a value was worked out (see Previews in docs/page/making-a-character.md). It runs
//! `charming_rpg_engine::draft`, which is what the server runs, so a preview
//! cannot disagree with the rules. It has no dice and changes nothing: every
//! choice still goes to the server.

use std::cell::RefCell;

use super::{answer, with_input};
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Preview, Request};
use serde::Deserialize;

thread_local! {
    /// The rules given by `load`.
    static RULES: RefCell<Option<GameDefinition>> = const { RefCell::new(None) };
}

/// What a preview is asked of: several choices of a step, for `previews`,
/// or one and the pages of the sheet, for `sheet_previews` (see Sheets in
/// DSL.md). One form for both, as each form read is code in the module.
#[derive(Deserialize)]
pub struct Asked {
    pub draft: Draft,
    pub step: String,
    #[serde(default)]
    pub request: Option<Request>,
    #[serde(default)]
    pub requests: Vec<Request>,
    /// The pages, for `sheet_previews`: each by its name, `null` for the
    /// first.
    #[serde(default)]
    pub pages: Vec<Option<String>>,
}

impl Asked {
    fn read(json: &str) -> Result<Self, String> {
        charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())
    }

    fn request(&self) -> Result<&Request, String> {
        self.request
            .as_ref()
            .ok_or_else(|| "no request was asked of".into())
    }
}

/// Reads rules, from `GET /api/v1/systems/{system}/creation`.
pub fn read_rules(json: &str) -> Result<GameDefinition, String> {
    charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())
}

/// What each of several choices of one step would make of a draft, the
/// draft worked out once for them all; `None` for one which cannot be.
pub fn work_out_many(rules: &GameDefinition, json: &str) -> Result<Vec<Option<Preview>>, String> {
    let asked = Asked::read(json)?;
    draft::previews(rules, &asked.draft, &asked.step, &asked.requests).map_err(|e| e.to_string())
}

/// Several pages of the sheet as a choice would leave them, the draft and
/// the choice worked out once for them all.
pub fn work_out_sheets(
    rules: &GameDefinition,
    json: &str,
) -> Result<Vec<charming_rpg_engine::sheet::SheetModel>, String> {
    let asked = Asked::read(json)?;
    let pages: Vec<Option<&str>> = asked.pages.iter().map(Option::as_deref).collect();
    draft::preview_sheets(rules, &asked.draft, &asked.step, asked.request()?, &pages)
        .map_err(|e| e.to_string())
}

/// What an explanation is asked of: a draft, and one of its values.
#[derive(Deserialize)]
pub struct ExplainAsked {
    pub draft: Draft,
    pub attribute: String,
}

/// How a value on a draft's sheet was worked out (see Explain in docs/engine/explain.md).
pub fn explain_draft(
    rules: &GameDefinition,
    json: &str,
) -> Result<charming_rpg_engine::explain::Explanation, String> {
    let asked: ExplainAsked = charming_rpg_dsl::from_json(json).map_err(|e| e.to_string())?;
    draft::explain(rules, &asked.draft, &asked.attribute).map_err(|e| e.to_string())
}

/// What was worked out, as JSON, or `None`.
fn json_of<T: serde::Serialize>(worked: Result<T, String>) -> Option<String> {
    serde_json::to_string(&worked.ok()?).ok()
}

/// The answer of an export: what `work` makes of the rules and the text
/// asked, or `null` if there are no rules or it cannot be worked out, so
/// the page shows nothing. One body for them all, as each is code in the
/// module.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
unsafe fn answered(
    ptr: *mut u8,
    len: usize,
    work: fn(&GameDefinition, &str) -> Option<String>,
) -> *mut u8 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| {
        let found = unsafe {
            with_input(ptr, len, |text| {
                RULES.with(|r| work(r.borrow().as_ref()?, text))
            })
        };
        answer(found.flatten().as_deref().unwrap_or("null"))
    })
}

/// Gives the module its rules. 1 if they could be read, otherwise 0.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn load(ptr: *mut u8, len: usize) -> u32 {
    // The module speaks only the API's form (see `charming_rpg_dsl::wire`).
    charming_rpg_dsl::wire::wire(|| {
        let rules = unsafe { with_input(ptr, len, read_rules) }.and_then(Result::ok);
        let ok = rules.is_some();
        RULES.with(|r| *r.borrow_mut() = rules);
        u32::from(ok)
    })
}

/// `previews`: what each of several choices of one step would do, as JSON,
/// a list with `null` for one which cannot be worked out, or `null` if the
/// draft cannot be. The page asks this for one choice too, so the module
/// holds one way of working a choice out.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn previews(ptr: *mut u8, len: usize) -> *mut u8 {
    // SAFETY: as this function's own.
    unsafe { answered(ptr, len, |rules, text| json_of(work_out_many(rules, text))) }
}

/// `sheet_previews`: several pages of the sheet as a choice would leave
/// them, a list in the order asked, or `null`, as for one page too.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sheet_previews(ptr: *mut u8, len: usize) -> *mut u8 {
    // SAFETY: as this function's own.
    unsafe {
        answered(ptr, len, |rules, text| {
            json_of(work_out_sheets(rules, text))
        })
    }
}

/// `explain`: how a value on a draft's sheet was worked out, as
/// `GET /api/v1/drafts/{id}/explain/{attribute}` says, or null.
///
/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn explain(ptr: *mut u8, len: usize) -> *mut u8 {
    // SAFETY: as this function's own.
    unsafe { answered(ptr, len, |rules, text| json_of(explain_draft(rules, text))) }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{alloc, release};
    use std::path::Path;

    use super::*;

    fn dicey() -> GameDefinition {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/systems/dicey");
        charming_rpg_dsl::load_system(&dir).unwrap()
    }

    #[test]
    fn rules_are_read_however_deep_their_expressions_nest() {
        // A sum of 60 is past serde_json's limit of 128 levels, and within
        // the loader's.
        let sum = vec!["self.A"; 60].join(" + ");
        let text = format!(
            "system \"s\" {{\n  name    = \"S\"\n  version = \"1\"\n}}\nentity_type \"b\" {{\n  attribute \"A\" {{\n    type    = number\n    default = 1\n  }}\n  derived \"S\" {{\n    value = {sum}\n  }}\n}}\n"
        );
        let game = charming_rpg_dsl::load_sources(&[("g.charmrpg", &text)], false).unwrap();
        let sent = serde_json::to_string(&draft::for_module(&game)).unwrap();
        assert!(read_rules(&sent).is_ok());
    }

    #[test]
    fn rules_sent_to_the_browser_give_what_the_server_gives() {
        let game = dicey();
        let sent = serde_json::to_string(&draft::for_module(&game)).unwrap();
        let rules = read_rules(&sent).unwrap();
        let draft = draft::new_draft(&game, 1).unwrap();
        let request = Request::Value {
            id: "BRAWN".into(),
            value: charming_rpg_dsl::decimal::Decimal::from_int(4).unwrap(),
        };
        let asked = serde_json::json!({
            "draft": draft, "step": "attributes", "requests": [request],
        });
        let here = work_out_many(&rules, &asked.to_string()).unwrap();
        let there = draft::preview(&game, &draft, "attributes", &request).unwrap();
        assert_eq!(here, vec![Some(there)]);
    }

    /// Kinetic Campus shows its runner's sheet beside the steps (see
    /// The sheet in character creation in docs/engine/sheets.md).
    #[test]
    fn a_sheet_preview_is_what_the_server_works_out() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/systems/Kinetic Campus");
        let game = charming_rpg_dsl::load_system(&dir).unwrap();
        let sent = serde_json::to_string(&draft::for_module(&game)).unwrap();
        let rules = read_rules(&sent).unwrap();
        let draft = draft::new_draft(&game, 1).unwrap();
        let request = Request::Picked {
            chosen: vec!["theatre_kid".into()],
        };
        let asked = serde_json::json!({
            "draft": draft, "step": "group", "request": request, "pages": [null],
        });
        let here = work_out_sheets(&rules, &asked.to_string()).unwrap();
        let there = draft::preview_sheet(&game, &draft, "group", &request, None).unwrap();
        assert_eq!(here, vec![there]);
        assert!(serde_json::to_string(&here).unwrap().contains("\"was\""));
    }

    /// A page of options is previewed in one call, the draft worked out
    /// once, each as `draft::preview` gives it alone, and one which cannot be is
    /// `None` among the rest.
    #[test]
    fn options_previewed_together_are_each_as_previewed_alone() {
        let game = dicey();
        let sent = serde_json::to_string(&draft::for_module(&game)).unwrap();
        let rules = read_rules(&sent).unwrap();
        let draft = draft::new_draft(&game, 1).unwrap();
        let value = |n| Request::Value {
            id: "BRAWN".into(),
            value: charming_rpg_dsl::decimal::Decimal::from_int(n).unwrap(),
        };
        let wrong = Request::Text { text: "no".into() };
        let requests = vec![value(2), wrong, value(4)];
        let asked = serde_json::json!({
            "draft": draft, "step": "attributes", "requests": requests,
        });
        let many = work_out_many(&rules, &asked.to_string()).unwrap();
        assert_eq!(many.len(), 3);
        for (one, request) in many.iter().zip(&requests) {
            let alone = draft::preview(&game, &draft, "attributes", request).ok();
            assert_eq!(one, &alone);
        }
        assert!(many[0].is_some() && many[1].is_none() && many[2].is_some());
    }

    /// Several pages of the sheet are previewed in one call, each as
    /// `draft::preview_sheet` gives it alone.
    #[test]
    fn pages_previewed_together_are_each_as_previewed_alone() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/systems/Kinetic Campus");
        let game = charming_rpg_dsl::load_system(&dir).unwrap();
        let sent = serde_json::to_string(&draft::for_module(&game)).unwrap();
        let rules = read_rules(&sent).unwrap();
        let draft = draft::new_draft(&game, 1).unwrap();
        let request = Request::Picked {
            chosen: vec!["theatre_kid".into()],
        };
        let first = draft::preview_sheet(&game, &draft, "group", &request, None).unwrap();
        let pages: Vec<Option<String>> = std::iter::once(None)
            .chain(first.pages.iter().map(|p| Some(p.name.clone())))
            .collect();
        assert!(pages.len() > 1, "{pages:?}");
        let asked = serde_json::json!({
            "draft": draft, "step": "group", "request": request, "pages": pages,
        });
        let many = work_out_sheets(&rules, &asked.to_string()).unwrap();
        assert_eq!(many.len(), pages.len());
        for (one, page) in many.iter().zip(&pages) {
            let alone =
                draft::preview_sheet(&game, &draft, "group", &request, page.as_deref()).unwrap();
            assert_eq!(one, &alone);
        }
    }

    #[test]
    fn a_preview_passes_through_memory_as_javascript_would() {
        let game = dicey();
        let sent = serde_json::to_vec(&draft::for_module(&game)).unwrap();
        let ptr = alloc(sent.len());
        // SAFETY: as JavaScript does, within what `alloc` gave.
        unsafe { std::ptr::copy_nonoverlapping(sent.as_ptr(), ptr, sent.len()) };
        // SAFETY: filled above.
        assert_eq!(unsafe { load(ptr, sent.len()) }, 1);

        let draft = draft::new_draft(&game, 1).unwrap();
        let request = Request::Text {
            text: "Sable".into(),
        };
        let asked = serde_json::json!({ "draft": draft, "step": "name", "requests": [request] });
        let asked = asked.to_string().into_bytes();
        let ptr = alloc(asked.len());
        // SAFETY: as above.
        unsafe { std::ptr::copy_nonoverlapping(asked.as_ptr(), ptr, asked.len()) };
        // SAFETY: filled above.
        let out = unsafe { previews(ptr, asked.len()) };
        // SAFETY: `answer` wrote its length, then that many bytes.
        let text = unsafe {
            let len = u32::from_le_bytes([*out, *out.add(1), *out.add(2), *out.add(3)]) as usize;
            let text = std::slice::from_raw_parts(out.add(4), len).to_vec();
            release(out, len + 4);
            String::from_utf8(text).unwrap()
        };
        assert!(text.contains("attribute_points"), "{text}");
    }
}
