//! The engine and the language, for the browser, as three modules built
//! from this one crate, each with a feature: `creation`, the engine's
//! previews for making a character (see `creation`), `maps`, its previews on
//! a map (see `maps`), and `workshop`, a file's structure for the workshop
//! (see `workshop`). Each page fetches only the one it uses, so playing on
//! a map fetches none of making a character, which is usually done in
//! another session, and the workshop's reading of HCL adds nothing to
//! either (see Module budget in docs/page/module.md).
//!
//! JavaScript passes JSON. It asks for memory with `alloc`, writes UTF-8 to
//! it, and gets back a pointer to a length and JSON, to read and `release`.

#[cfg(feature = "creation")]
pub mod creation;
#[cfg(feature = "maps")]
pub mod maps;
#[cfg(feature = "workshop")]
pub mod workshop;

/// # Safety
/// `ptr` and `len` came from `alloc`, and the caller filled them.
unsafe fn with_input<R>(ptr: *mut u8, len: usize, read: impl FnOnce(&str) -> R) -> Option<R> {
    let bytes = unsafe { taken_back(ptr, len) };
    String::from_utf8(bytes.into_vec())
        .ok()
        .map(|text| read(&text))
}

/// Bytes handed to JavaScript, as a boxed slice: its length is exactly its
/// size, which a `Vec`'s capacity is not promised to be, so `len` alone is
/// enough to free it.
fn handed_over(bytes: Box<[u8]>) -> *mut u8 {
    Box::into_raw(bytes).cast::<u8>()
}

/// # Safety
/// `ptr` and `len` came from `handed_over`, and are taken back once.
unsafe fn taken_back(ptr: *mut u8, len: usize) -> Box<[u8]> {
    unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) }
}

/// Memory for JavaScript to write to. `with_input` frees it.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    handed_over(vec![0; len].into_boxed_slice())
}

/// Frees what a function gave back.
///
/// # Safety
/// `ptr` and `len` came from a function's answer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(ptr: *mut u8, len: usize) {
    drop(unsafe { taken_back(ptr, len) });
}

/// Bytes which outlive this call: four for the length of the rest, then JSON.
fn answer(json: &str) -> *mut u8 {
    let size = u32::try_from(json.len()).unwrap_or(0);
    let mut bytes = Vec::with_capacity(json.len() + 4);
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(json.as_bytes());
    handed_over(bytes.into_boxed_slice())
}
