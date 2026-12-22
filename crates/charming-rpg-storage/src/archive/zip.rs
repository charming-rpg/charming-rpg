//! Files as a `.zip`, and back: the few parts of the format an archive needs
//! (see Taking a design away in docs/API.md, and Archives in docs/server/api-server.md).
//!
//! A zip written here is the same for the same files every time: in path
//! order, deflated, dated 1 January 1980. A zip read here may come from
//! anywhere, so nothing in it is trusted: each file is inflated no further
//! than the limits allow, its size and checksum must be as it says, and a
//! path which could reach outside the folder it is unpacked in is refused.

use std::collections::BTreeMap;
use std::io::{Read, Write};

/// What a zip read may hold, and what it is, for the words of a refusal,
/// e.g. "a design".
pub struct Limits {
    pub files: usize,
    pub file_bytes: usize,
    pub bytes: usize,
    pub what: &'static str,
}

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// Its names are UTF-8.
const UTF8: u16 = 0x0800;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;
/// 1 January 1980, the first day a zip can say.
const DATE: u16 = (1 << 5) | 1;
/// Version 2.0, which deflating needs.
const VERSION: u16 = 20;
/// The most entries looked at, files or not, so a zip of empty entries
/// takes no time either.
const MOST_ENTRIES: usize = 1024;

/// `files` as a zip, by their paths.
pub fn write(files: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    write_as(files, DEFLATED)
}

fn write_as(files: &BTreeMap<String, Vec<u8>>, method: u16) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, text) in files {
        let data = match method {
            DEFLATED => {
                let mut d =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
                // Writing to memory cannot fail
                let _ = d.write_all(text);
                d.finish().unwrap_or_default()
            }
            _ => text.clone(),
        };
        let mut crc = flate2::Crc::new();
        crc.update(text);
        let offset = out.len();
        let fixed = |b: &mut Vec<u8>| {
            put16(b, VERSION);
            put16(b, UTF8);
            put16(b, method);
            put16(b, 0);
            put16(b, DATE);
            put32(b, crc.sum());
            put32(b, size32(data.len()));
            put32(b, size32(text.len()));
            put16(b, size16(name.len()));
            put16(b, 0);
        };
        put32(&mut out, LOCAL);
        fixed(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&data);

        put32(&mut central, CENTRAL);
        put16(&mut central, VERSION);
        fixed(&mut central);
        // No comment, on disk 0, with no attributes
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, 0);
        put32(&mut central, size32(offset));
        central.extend_from_slice(name.as_bytes());
    }
    let at = out.len();
    out.extend_from_slice(&central);
    put32(&mut out, END);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, size16(files.len()));
    put16(&mut out, size16(files.len()));
    put32(&mut out, size32(central.len()));
    put32(&mut out, size32(at));
    put16(&mut out, 0);
    out
}

/// An archive's limits keep every size far below these.
fn size32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn size16(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

fn put16(out: &mut Vec<u8>, n: u16) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn get16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn get32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Whether a path in a zip stays inside the folder it is unpacked in, and
/// is one every computer can write: no `..`, nothing absolute, no `\\`,
/// `:` or control characters.
fn safe_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name
            .chars()
            .any(|c| c == '\\' || c == ':' || c.is_control())
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The files of a zip, by path. Folders, and files whose names start with
/// `.` or are in `__MACOSX`, as some computers add, are passed over.
pub fn read(zip: &[u8], limits: &Limits) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let what = limits.what;
    let broken = || format!("this is not a zip, or it is broken: it should be {what}, zipped");
    // The end record is at the end, before a comment of at most 64 KB
    let from = zip.len().saturating_sub(22 + 0xffff);
    let end = (from..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| get32(zip, i) == Some(END))
        .ok_or_else(broken)?;
    let entries = usize::from(get16(zip, end + 10).ok_or_else(broken)?);
    let mut at = get32(zip, end + 16).ok_or_else(broken)? as usize;
    if entries == 0xffff || at == 0xffff_ffff {
        return Err(format!(
            "this zip is in the large form, ZIP64, which {what} never needs"
        ));
    }
    if entries > MOST_ENTRIES {
        return Err(format!(
            "this zip has {entries} entries, and {what} holds at most {} files",
            limits.files
        ));
    }
    let mut files = BTreeMap::new();
    let mut total = 0;
    for _ in 0..entries {
        if get32(zip, at) != Some(CENTRAL) {
            return Err(broken());
        }
        let field = |n: usize| get16(zip, at + n).ok_or_else(broken);
        let flags = field(8)?;
        let method = field(10)?;
        let crc = get32(zip, at + 16).ok_or_else(broken)?;
        let packed = get32(zip, at + 20).ok_or_else(broken)? as usize;
        let size = get32(zip, at + 24).ok_or_else(broken)? as usize;
        let name_len = usize::from(field(28)?);
        let extra = usize::from(field(30)?);
        let comment = usize::from(field(32)?);
        let local = get32(zip, at + 42).ok_or_else(broken)? as usize;
        let name = zip.get(at + 46..at + 46 + name_len).ok_or_else(broken)?;
        let name = String::from_utf8(name.to_vec())
            .map_err(|_| "a file in this zip has a name which is not text".to_string())?;
        at += 46 + name_len + extra + comment;

        if name.ends_with('/')
            || name.starts_with("__MACOSX/")
            || name.rsplit('/').next().is_some_and(|n| n.starts_with('.'))
        {
            continue;
        }
        if !safe_path(&name) {
            return Err(format!(
                "`{name}` is a path which could reach outside the folder it is unpacked in, so this zip is not taken"
            ));
        }
        if flags & 1 != 0 {
            return Err(format!("`{name}` is encrypted, and {what} is not"));
        }
        if method != STORED && method != DEFLATED {
            return Err(format!(
                "`{name}` is compressed in a way this server does not read: zip it as most tools do, deflated"
            ));
        }
        if files.len() == limits.files {
            return Err(format!("{what} holds at most {} files", limits.files));
        }
        if size > limits.file_bytes {
            return Err(format!(
                "`{name}` is {} KB, and a file of {what} is at most {} KB",
                size.div_ceil(1024),
                limits.file_bytes / 1024
            ));
        }
        total += size;
        if total > limits.bytes {
            return Err(format!(
                "the files of {what} are at most {} MB in all",
                limits.bytes / (1024 * 1024)
            ));
        }

        // The file's own header, which may have an extra field of its own
        if get32(zip, local) != Some(LOCAL) {
            return Err(broken());
        }
        let skip = usize::from(get16(zip, local + 26).ok_or_else(broken)?)
            + usize::from(get16(zip, local + 28).ok_or_else(broken)?);
        let start = local + 30 + skip;
        let data = zip.get(start..start + packed).ok_or_else(broken)?;
        // Inflated no further than it says, and one byte more to see if it lied
        let mut bytes = Vec::with_capacity(size);
        let read = match method {
            DEFLATED => flate2::read::DeflateDecoder::new(data)
                .take(size as u64 + 1)
                .read_to_end(&mut bytes),
            _ => data.take(size as u64 + 1).read_to_end(&mut bytes),
        };
        let mut crc_of = flate2::Crc::new();
        crc_of.update(&bytes);
        if read.is_err() || bytes.len() != size || crc_of.sum() != crc {
            return Err(format!(
                "`{name}` is broken in this zip: it is not what the zip says it is"
            ));
        }
        files.insert(name, bytes);
    }
    Ok(files)
}

/// Files all in one folder, without it: `mill/scenario.charmrpg` is
/// `scenario.charmrpg`, as a design is downloaded in a folder of its own.
pub fn without_folder<T>(files: BTreeMap<String, T>) -> BTreeMap<String, T> {
    let folder = |path: &str| path.split_once('/').map(|(f, _)| f.to_string());
    let first = files.keys().next().and_then(|p| folder(p));
    match first {
        Some(f)
            if files
                .keys()
                .all(|p| folder(p).as_deref() == Some(f.as_str())) =>
        {
            files
                .into_iter()
                .map(|(p, t)| (p[f.len() + 1..].to_string(), t))
                .collect()
        }
        _ => files,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::*;

    const LIMITS: Limits = Limits {
        files: 4,
        file_bytes: 1024,
        bytes: 1536,
        what: "a design",
    };

    fn files(pairs: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        pairs
            .iter()
            .map(|(p, t)| (p.to_string(), t.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn files_go_out_and_come_back_the_same() {
        let design = files(&[
            ("old_mill/scenario.charmrpg", "scenario \"x\" {}\n"),
            ("old_mill/maps/crypt.charmrpg", "# A crypt\n"),
        ]);
        let zip = write(&design);
        assert_eq!(&zip[..4], &LOCAL.to_le_bytes());
        // The same every time
        assert_eq!(zip, write(&design));
        assert_eq!(read(&zip, &LIMITS).unwrap(), design);
        // Stored, not deflated, as some tools do
        assert_eq!(read(&write_as(&design, STORED), &LIMITS).unwrap(), design);
        // Bytes which are not text come back as they went
        let picture = BTreeMap::from([("a.webp".to_string(), vec![0, 159, 146, 150, 255])]);
        assert_eq!(read(&write(&picture), &LIMITS).unwrap(), picture);
    }

    #[test]
    fn files_all_in_one_folder_lose_it() {
        let mut one = files(&[("x/a.charmrpg", "a")]);
        assert_eq!(without_folder(one.clone()), files(&[("a.charmrpg", "a")]));
        one.insert("b.charmrpg".into(), b"b".to_vec());
        assert_eq!(without_folder(one.clone()), one);
        let deeper = files(&[("x/a.charmrpg", "a"), ("x/y/b.charmrpg", "b")]);
        assert_eq!(
            without_folder(deeper),
            files(&[("a.charmrpg", "a"), ("y/b.charmrpg", "b")])
        );
    }

    #[test]
    fn what_computers_add_is_passed_over() {
        let zip = write(&files(&[
            ("x/a.charmrpg", "a"),
            ("x/.DS_Store", "junk"),
            ("__MACOSX/x/a.charmrpg", "junk"),
        ]));
        assert_eq!(
            read(&zip, &LIMITS).unwrap(),
            files(&[("x/a.charmrpg", "a")])
        );
    }

    #[test]
    fn a_path_out_of_its_folder_is_refused() {
        for bad in [
            "../a",
            "x/../../a",
            "/etc/a",
            "x\\a",
            "c:/a",
            "x//a",
            "x/./a",
        ] {
            let said = read(&write(&files(&[(bad, "a")])), &LIMITS).unwrap_err();
            assert!(said.contains("could reach outside"), "{bad}: {said}");
        }
    }

    #[test]
    fn a_zip_bomb_is_inflated_no_further_than_the_limits() {
        // A file which says it is small, and inflates to far more
        let mut zip = write(&files(&[("x/a.charmrpg", &"a".repeat(100_000))]));
        let big = zip.len() - 22 - 46 - "x/a.charmrpg".len() + 24;
        zip[big..big + 4].copy_from_slice(&10u32.to_le_bytes());
        let said = read(&zip, &LIMITS).unwrap_err();
        assert!(said.contains("not what the zip says"), "{said}");
        // One which says it is large is refused before it is inflated
        let zip = write(&files(&[("x/a.charmrpg", &"a".repeat(1025))]));
        assert!(read(&zip, &LIMITS).unwrap_err().contains("at most 1 KB"));
        let zip = write(&files(&[
            ("x/a.charmrpg", &"a".repeat(1000)),
            ("x/b.charmrpg", &"b".repeat(1000)),
        ]));
        assert!(read(&zip, &LIMITS).unwrap_err().contains("in all"));
        let five = files(&[("a", ""), ("b", ""), ("c", ""), ("d", ""), ("e", "")]);
        assert!(
            read(&write(&five), &LIMITS)
                .unwrap_err()
                .contains("at most 4 files")
        );
    }

    #[test]
    fn a_broken_zip_is_said_to_be() {
        let mut zip = write(&files(&[("x/a.charmrpg", "some text")]));
        assert!(
            read(&zip[..zip.len() - 5], &LIMITS)
                .unwrap_err()
                .contains("not a zip")
        );
        assert!(read(b"hello", &LIMITS).unwrap_err().contains("not a zip"));
        // A changed byte of its data fails its checksum
        let data = 30 + "x/a.charmrpg".len();
        zip[data] ^= 0xff;
        assert!(read(&zip, &LIMITS).is_err());
    }

    #[test]
    fn an_encrypted_file_is_refused() {
        let mut zip = write(&files(&[("x/a.charmrpg", "a")]));
        let central = zip.len() - 22 - 46 - "x/a.charmrpg".len();
        zip[central + 8] |= 1;
        assert!(read(&zip, &LIMITS).unwrap_err().contains("encrypted"));
    }
}
