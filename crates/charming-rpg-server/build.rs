//! Records the git commit Charming is built from, so a running server and
//! the `charming-rpg` command can say exactly what they are (see Versions in
//! docs/server/versions.md), and whether what was built differs from that commit.
//! `CHARMING_COMMIT` gives it instead, e.g. when building from a source
//! archive without git; otherwise, without git, it is `unknown`.

use std::path::Path;
use std::process::Command;

/// What goes into the binary: the code, and the documents the page serves
/// as guides: DSL.md, ENGINE.md, PAGE.md and SERVER.md with their sub-pages in docs/dsl/, docs/engine/, docs/page/ and docs/server/, docs/SCENARIO_DESIGN.md, docs/COOKBOOK.md and docs/GLOSSARY.md, which the page serves
/// as guides (see Guides in docs/page/module.md). Changes elsewhere,
/// e.g. to other documents or to content, do not make a build dirty.
const SOURCES: [&str; 14] = [
    "crates",
    "Cargo.toml",
    "Cargo.lock",
    "DSL.md",
    "docs/dsl",
    "ENGINE.md",
    "docs/engine",
    "PAGE.md",
    "docs/page",
    "SERVER.md",
    "docs/server",
    "docs/SCENARIO_DESIGN.md",
    "docs/COOKBOOK.md",
    "docs/GLOSSARY.md",
];

fn main() {
    books();
    // The browser's modules are optional, so a plain `cargo build` needs no
    // WebAssembly target (see `scripts/build-module.sh`).
    let mut compressed = Vec::new();
    for (file, cfg) in [
        ("creation.wasm", "creation_module"),
        ("maps.wasm", "maps_module"),
        ("workshop.wasm", "workshop_module"),
    ] {
        println!("cargo:rustc-check-cfg=cfg({cfg})");
        println!("cargo:rerun-if-changed=web/{file}");
        if Path::new("web").join(file).is_file() {
            println!("cargo:rustc-cfg={cfg}");
            compressed.push(read_page_file(file));
        }
    }
    let stale = modules_stale(!compressed.is_empty());
    compressed.push(("style.css".to_string(), stylesheet()));
    // The page's own scripts, which `web::FILES` names
    println!("cargo:rerun-if-changed=web");
    let mut page: Vec<String> = std::fs::read_dir("web")
        .expect("the page's files can be listed")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".js"))
        .collect();
    // Others' code the page carries, as it was published
    println!("cargo:rerun-if-changed=web/vendor");
    page.extend(
        std::fs::read_dir("web/vendor")
            .expect("the page's vendored files can be listed")
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(".js"))
            .map(|name| format!("vendor/{name}")),
    );
    page.sort();
    for name in &page {
        println!("cargo:rerun-if-changed=web/{name}");
    }
    compressed.extend(page.iter().map(|name| read_page_file(name)));
    compress(&compressed);
    println!("cargo:rerun-if-env-changed=CHARMING_COMMIT");
    let given = std::env::var("CHARMING_COMMIT")
        .ok()
        .filter(|c| !c.is_empty());
    let found = given.is_none().then(git_commit).flatten();
    if given.is_none() && found.is_none() {
        // A path which never exists makes Cargo run this again on every
        // build, so `unknown` lasts only as long as git cannot answer.
        println!("cargo:rerun-if-changed=.commit-not-found");
    }
    let dirty = found.is_some() && git_dirty();
    let commit = given.or(found).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=CHARMING_COMMIT={commit}");
    println!("cargo:rustc-env=CHARMING_MODULES={stale}");
    println!(
        "cargo:rustc-env=CHARMING_DIRTY={}",
        if dirty { "dirty" } else { "" }
    );
}

/// What the browser's modules say they were built from, and whether that is
/// not what this server is built from: `scripts/build-module.sh` writes
/// `web/modules.stamp` beside them, with a digest of their sources, and this
/// works the same digest out. It says nothing where there are no modules, and
/// otherwise their commit if their sources differ from this server's, or
/// `unstamped` if they carry none, and warns, so a developer who built the
/// server over another commit's modules is told while building (see
/// Versions in docs/page/module.md). A source archive built in Docker has no git, and
/// the same sources, so the digests agree.
fn modules_stale(modules: bool) -> String {
    use sha2::{Digest, Sha256};
    let root = Path::new("../..");
    let stamp = root.join("crates/charming-rpg-server/web/modules.stamp");
    println!("cargo:rerun-if-changed=web/modules.stamp");
    for dir in [
        "charming-rpg-wasm",
        "charming-rpg-engine",
        "charming-rpg-dsl",
    ] {
        println!("cargo:rerun-if-changed=../{dir}/src");
        println!("cargo:rerun-if-changed=../{dir}/Cargo.toml");
    }
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    if !modules {
        return String::new();
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    fn walk(dir: &Path, root: &Path, files: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, root, files);
            } else if let Ok(bytes) = std::fs::read(&path) {
                let name = path.strip_prefix(root).unwrap_or(&path);
                files.push((name.to_string_lossy().replace('\\', "/"), bytes));
            }
        }
    }
    for dir in [
        "charming-rpg-wasm",
        "charming-rpg-engine",
        "charming-rpg-dsl",
    ] {
        walk(&root.join("crates").join(dir).join("src"), root, &mut files);
        let toml = root.join("crates").join(dir).join("Cargo.toml");
        if let Ok(bytes) = std::fs::read(&toml) {
            files.push((format!("crates/{dir}/Cargo.toml"), bytes));
        }
    }
    if let Ok(bytes) = std::fs::read(root.join("Cargo.lock")) {
        files.push(("Cargo.lock".into(), bytes));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut lines = Sha256::new();
    for (name, bytes) in &files {
        lines.update(format!("{name} {:x}\n", Sha256::digest(bytes)));
    }
    let ours = format!("{:x}", lines.finalize());
    let text = std::fs::read_to_string(&stamp).unwrap_or_default();
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
            .map(|v| v.trim().to_string())
    };
    if field("sources").as_deref() == Some(ours.as_str()) {
        return String::new();
    }
    let built = field("commit").unwrap_or_else(|| "unstamped".to_string());
    println!(
        "cargo:warning=the browser modules in crates/charming-rpg-server/web were not built from this server's sources (they say {built}): run scripts/build-module.sh"
    );
    built
}

/// One of the page's files, by its path under `web/`, with its bytes.
fn read_page_file(file: &str) -> (String, Vec<u8>) {
    let bytes = std::fs::read(Path::new("web").join(file)).expect("a page's file can be read");
    (file.to_string(), bytes)
}

/// The page's stylesheet, served as one file, `style.css`, and kept as
/// parts in `web/style/`, each an area of the page, so that two changes to
/// different areas do not meet at the end of one long file. The parts are
/// joined in the order of their names, which begin with a number, as the
/// order of rules matters to the cascade, with a blank line between. The
/// whole is written to `OUT_DIR/style.css`, which `web::FILES` includes,
/// and only when it differs, so the crate is not built again for nothing.
fn stylesheet() -> Vec<u8> {
    let folder = Path::new("web").join("style");
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut parts: Vec<String> = std::fs::read_dir(&folder)
        .expect("the stylesheet's parts can be listed")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".css"))
        .collect();
    parts.sort();
    let mut whole = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        println!("cargo:rerun-if-changed=web/style/{part}");
        let bytes = std::fs::read(folder.join(part)).expect("a stylesheet's part can be read");
        assert!(
            bytes.ends_with(b"\n"),
            "web/style/{part} ends with a new line, so the next part starts on its own"
        );
        // A blank line between parts, as between the rules within one
        if i > 0 {
            whole.push(b'\n');
        }
        whole.extend(bytes);
    }
    let out = Path::new(&std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR")).join("style.css");
    if std::fs::read(&out).ok().as_deref() != Some(whole.as_slice()) {
        std::fs::write(&out, &whole).expect("OUT_DIR can be written");
    }
    whole
}

/// Compresses each of the page's files and modules once, here, gzipped and
/// with brotli, so the server sends each as the browser accepts it without
/// working at it on every request (see `web::encoded`), and writes
/// `compressed.rs`, which names them for `web.rs`. Brotli is a quarter
/// smaller than gzip for the engine's module. Neither holds a time, so the
/// same file always gives the same bytes.
///
/// This runs again whenever the commit changes, as `CHARMING_COMMIT` does,
/// and brotli at its best takes seconds, so a file is compressed again only
/// when it differs from the copy kept beside what it gave.
fn compress(files: &[(String, Vec<u8>)]) {
    use std::fmt::Write as _;
    let out = Path::new(&std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR")).join("compressed");
    std::fs::create_dir_all(&out).expect("OUT_DIR can be written");
    let mut table = String::from(
        "/// Each of the page's files and modules, by its path: gzipped, and with brotli.\n\
         pub const COMPRESSED: &[(&str, &[u8], &[u8])] = &[\n",
    );
    for (file, bytes) in files {
        let kept = out.join(file);
        if let Some(folder) = kept.parent() {
            std::fs::create_dir_all(folder).expect("OUT_DIR can be written");
        }
        if std::fs::read(&kept).ok().as_deref() != Some(bytes.as_slice()) {
            std::fs::write(out.join(format!("{file}.gz")), gzipped(bytes))
                .expect("OUT_DIR can be written");
            std::fs::write(out.join(format!("{file}.br")), brotli(bytes))
                .expect("OUT_DIR can be written");
            std::fs::write(&kept, bytes).expect("OUT_DIR can be written");
        }
        let at = |end: &str| {
            format!("include_bytes!(concat!(env!(\"OUT_DIR\"), \"/compressed/{file}{end}\"))")
        };
        writeln!(table, "    (\"/{file}\", {}, {}),", at(".gz"), at(".br")).expect("a string");
    }
    table.push_str("];\n");
    std::fs::write(out.join("../compressed.rs"), table).expect("OUT_DIR can be written");
}

fn gzipped(bytes: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gzip.write_all(bytes).expect("gzip writes to memory");
    gzip.finish().expect("gzip writes to memory")
}

/// At its best: quality 11, and a window of 16 MB, as large as a module.
fn brotli(bytes: &[u8]) -> Vec<u8> {
    let params = brotli::enc::BrotliEncoderParams {
        quality: 11,
        lgwin: 24,
        size_hint: bytes.len(),
        ..Default::default()
    };
    let mut out = Vec::new();
    brotli::BrotliCompress(&mut &bytes[..], &mut out, &params).expect("brotli writes to memory");
    out
}

/// Whether the sources differ from the commit, counting new files.
fn git_dirty() -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for source in SOURCES {
        println!("cargo:rerun-if-changed={}", root.join(source).display());
    }
    Command::new("git")
        .args(["status", "--porcelain", "--"])
        .args(SOURCES)
        .current_dir(root)
        .output()
        .is_ok_and(|o| o.status.success() && !o.stdout.is_empty())
}

fn git_commit() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let commit = String::from_utf8(output.stdout).ok()?.trim().to_string();
    // Run again when the commit changes: HEAD itself (a detached HEAD, or a
    // switch of branch), and the branch it points to.
    let git_dir = Command::new("git")
        .args(["rev-parse", "--absolute-git-dir"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|d| d.trim().to_string());
    if let Some(dir) = git_dir {
        let dir = Path::new(&dir);
        let head = dir.join("HEAD");
        println!("cargo:rerun-if-changed={}", head.display());
        println!(
            "cargo:rerun-if-changed={}",
            dir.join("packed-refs").display()
        );
        if let Some(branch) = std::fs::read_to_string(&head)
            .ok()
            .and_then(|h| h.strip_prefix("ref: ").map(|r| r.trim().to_string()))
        {
            println!("cargo:rerun-if-changed={}", dir.join(branch).display());
        }
    }
    Some(commit)
}

/// The documents which are an index to sub-pages, as the page serves them
/// (see Guides in docs/page/module.md): the guide's name, the index, and
/// the folder its sub-pages are in.
const BOOKS: [(&str, &str); 4] = [
    ("language", "DSL.md"),
    ("engine", "ENGINE.md"),
    ("page", "PAGE.md"),
    ("server", "SERVER.md"),
];

/// Writes `OUT_DIR/books.rs`: each index and, in the order its numbered list
/// gives, its sub-pages, as `include_str!` of each, so a guide made from
/// them is never a copy which falls behind, and a sub-page added to an
/// index is in the guide with no list to keep here.
fn books() {
    let root = Path::new("../..");
    let mut out = String::from("&[\n");
    for (guide, index) in BOOKS {
        let path = root.join(index);
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).expect("an index can be read");
        let here = |file: &str| {
            root.canonicalize()
                .expect("the repository can be found")
                .join(file)
                .display()
                .to_string()
        };
        out.push_str(&format!(
            "    Book {{ guide: {guide:?}, index: include_str!({:?}), pages: &[\n",
            here(index)
        ));
        for line in text.lines() {
            // `1. [Files](docs/dsl/files.md): A directory of ...`
            let Some((number, rest)) = line.split_once(". [") else {
                continue;
            };
            if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Some(file) = rest
                .split_once("](")
                .and_then(|(_, after)| after.split_once(')'))
                .map(|(file, _)| file)
            else {
                continue;
            };
            println!("cargo:rerun-if-changed={}", root.join(file).display());
            out.push_str(&format!(
                "        ({file:?}, include_str!({:?})),\n",
                here(file)
            ));
        }
        out.push_str("    ] },\n");
    }
    out.push(']');
    let dest = Path::new(&std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR")).join("books.rs");
    std::fs::write(dest, out).expect("OUT_DIR can be written");
}
