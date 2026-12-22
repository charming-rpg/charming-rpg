//! Archives: what a group makes, a scenario, house rules, a character or a
//! world, as one zip with a manifest saying what it is, what it needs, who
//! made it, and every file it holds with its hash (see Archives in
//! docs/server/api-server.md). One reader and one writer for every kind; what each kind
//! holds is its own folder, which the server and the command line fill and
//! read.
//!
//! An archive written here is the same for the same files and manifest
//! every time. One read here may come from anywhere: the zip is held to
//! limits (see `zip`), and every file must be one the manifest lists, of
//! its size and SHA-256, or the archive is refused, saying why.

pub mod zip;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::files::FileHash;

/// The manifest's own version. An archive of a later one is refused, as
/// what it says may mean something this Charming does not know.
pub const FORMAT: u32 = 1;

/// The manifest's file, at the archive's root. Not `.charmrpg`, so the
/// loader never reads it as content, and not a dotfile, so nothing passes
/// over it.
pub const MANIFEST: &str = "charming-archive.json";

/// Where an archive's pictures and sounds are, each by its hash.
pub const ASSETS: &str = "assets";

/// Where a game system's archive carries the scenarios played with it, each
/// in a folder of its id, e.g. `scenarios/myscenario/`.
pub const SCENARIOS: &str = "scenarios";

/// The most any archive holds, for one read where no kind's own limits
/// apply, as `charming-rpg verify` reads one on the GM's own computer.
pub const ANY: zip::Limits = zip::Limits {
    files: 1024,
    file_bytes: 256 * 1024 * 1024,
    bytes: 1024 * 1024 * 1024,
    what: "an archive",
};

/// What an archive holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Scenario,
    Layer,
    Character,
    World,
    /// A game system, with the scenarios played with it: the operator's to
    /// install, never a GM's to import.
    System,
}

impl Kind {
    /// The folder at the archive's root its own files are in.
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Scenario => "scenario",
            Kind::Layer => "layer",
            Kind::Character => "character",
            Kind::World => "world",
            Kind::System => "system",
        }
    }

    /// Whether a file at `path` has a place in an archive of this kind: in
    /// its folder, or in `assets/`; and for a game system, in the folder of
    /// a scenario it carries.
    pub fn holds(self, path: &str) -> bool {
        let inside = |folder: &str| {
            path.strip_prefix(folder)
                .is_some_and(|r| r.starts_with('/'))
        };
        if inside(self.folder()) || inside(ASSETS) {
            return true;
        }
        self == Kind::System
            && path
                .strip_prefix(SCENARIOS)
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|r| r.split_once('/').is_some_and(|(id, _)| !id.is_empty()))
    }

    /// Where the places for files are, in words.
    fn places(self) -> String {
        match self {
            Kind::System => format!(
                "its files are in `{}/`, its scenarios' in `{SCENARIOS}/<id>/`, its pictures and sounds in `{ASSETS}/`",
                self.folder()
            ),
            _ => format!(
                "its files are in `{}/`, its pictures and sounds in `{ASSETS}/`",
                self.folder()
            ),
        }
    }

    /// What it is, in words, e.g. "a scenario".
    pub fn words(self) -> &'static str {
        match self {
            Kind::Scenario => "a scenario",
            Kind::Layer => "house rules",
            Kind::Character => "a character",
            Kind::World => "a world",
            Kind::System => "a game system",
        }
    }
}

/// What an archive says of itself (see The manifest in Archives in
/// docs/server/api-server.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub kind: Kind,
    /// What the thing calls itself: a scenario's or a layer's id; a name
    /// to show for a character or a world, which are given new ids.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// 32 hex digits, made the first time the thing is archived and kept
    /// with it, so a later version is known as one.
    pub lineage: String,
    #[serde(default)]
    pub needs: Needs,
    pub made: Made,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// An SPDX identifier, as the maker says, e.g. `CC-BY-4.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
    /// Every file but the manifest, in path order.
    #[serde(default)]
    pub files: Vec<Entry>,
}

/// What an archive needs, which it does not carry, or carries for the
/// server to take in with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Needs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<Need>,
    /// For house rules over one scenario alone, that scenario.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<Need>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerNeed>,
    /// The shared tile sets, in the server's `content/tilesets/`, which the
    /// archive's maps name, by name, sorted. The archive does not carry them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tilesets: Vec<String>,
    /// The shared themes, in the server's `content/themes/`, which the
    /// archive's content names, by name, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub themes: Vec<String>,
}

/// The shared tile sets and themes an archive needs which a content
/// directory lacks, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Missing {
    pub tilesets: Vec<String>,
    pub themes: Vec<String>,
}

impl Missing {
    pub fn is_empty(&self) -> bool {
        self.tilesets.is_empty() && self.themes.is_empty()
    }

    /// Every one missing, in words, and where they come from.
    pub fn words(&self) -> String {
        let mut parts = Vec::new();
        for (what, names) in [("tile set", &self.tilesets), ("theme", &self.themes)] {
            match names.as_slice() {
                [] => {}
                [one] => parts.push(format!("the {what} {one}")),
                many => parts.push(format!("the {what}s {}", many.join(", "))),
            }
        }
        format!(
            "it needs {}, which this server's content lacks. Shared tile sets and themes come with Charming, in `content/tilesets/` and `content/themes/`: a newer Charming may have them",
            parts.join(" and ")
        )
    }
}

impl Needs {
    /// Which of its shared tile sets and themes `content` (the content
    /// directory, with `tilesets/` and `themes/` in it) does not have.
    pub fn missing_in(&self, content: &std::path::Path) -> Missing {
        let lacks = |folder: &str, file: &str, names: &[String]| -> Vec<String> {
            names
                .iter()
                .filter(|n| {
                    // A name from an archive is a folder's name, or it is not found
                    let plain = !n.is_empty()
                        && n.chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
                    !plain || !content.join(folder).join(n).join(file).is_file()
                })
                .cloned()
                .collect()
        };
        Missing {
            tilesets: lacks("tilesets", "tileset.charmrpg", &self.tilesets),
            themes: lacks("themes", "theme.charmrpg", &self.themes),
        }
    }
}

/// A game system or a scenario, by its id, and the version it was made and
/// checked with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// A layer it needs, and whether the archive carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerNeed {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default)]
    pub carried: bool,
}

/// When and by what it was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Made {
    /// The thing's own time, in milliseconds since the Unix epoch: a
    /// design's revision's, a character's last change, a world's last
    /// tick's. Not when it was downloaded, so the archive is the same.
    pub at: u64,
    /// The Charming and API versions which made it, e.g. "Charming 0.31.0,
    /// API 1.177.0".
    pub by: String,
    /// A design's revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
}

/// A file the archive holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    /// For a picture or a sound, what is kept of it with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<String>,
}

/// What is kept with a picture or a sound in an archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub label: Option<String>,
    pub licence: Option<String>,
    pub credit: Option<String>,
}

/// An archive read and checked: its manifest, and its files by path, the
/// manifest's aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    pub manifest: Manifest,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Archive {
    /// The kind's own files, by their paths inside its folder.
    pub fn own(&self) -> BTreeMap<String, &[u8]> {
        let prefix = format!("{}/", self.manifest.kind.folder());
        self.files
            .iter()
            .filter_map(|(p, b)| {
                p.strip_prefix(&prefix)
                    .map(|p| (p.to_string(), b.as_slice()))
            })
            .collect()
    }

    /// The scenarios a game system's archive carries: each one's files, by
    /// their paths inside its folder, by its id.
    pub fn carried(&self) -> BTreeMap<String, BTreeMap<String, &[u8]>> {
        let mut out: BTreeMap<String, BTreeMap<String, &[u8]>> = BTreeMap::new();
        let prefix = format!("{SCENARIOS}/");
        for (path, bytes) in &self.files {
            let Some((id, rest)) = path.strip_prefix(&prefix).and_then(|r| r.split_once('/'))
            else {
                continue;
            };
            out.entry(id.to_string())
                .or_default()
                .insert(rest.to_string(), bytes.as_slice());
        }
        out
    }

    /// The kind's own files as text, by their paths inside its folder, or
    /// which one is not text.
    pub fn own_text(&self) -> Result<BTreeMap<String, String>, String> {
        self.own()
            .into_iter()
            .map(|(p, b)| match String::from_utf8(b.to_vec()) {
                Ok(text) => Ok((p, text)),
                Err(_) => Err(format!(
                    "`{p}` is not text, and a file of {} is",
                    self.manifest.kind.words()
                )),
            })
            .collect()
    }

    /// Its pictures and sounds: each one's hash, bytes and what is kept of it.
    pub fn assets(&self) -> Vec<(FileHash, &[u8], About)> {
        let prefix = format!("{ASSETS}/");
        self.manifest
            .files
            .iter()
            .filter(|e| e.path.starts_with(&prefix))
            .filter_map(|e| {
                let bytes = self.files.get(&e.path)?;
                let hash = FileHash::parse(&e.sha256)?;
                Some((
                    hash,
                    bytes.as_slice(),
                    About {
                        label: e.label.clone(),
                        licence: e.licence.clone(),
                        credit: e.credit.clone(),
                    },
                ))
            })
            .collect()
    }
}

/// Where a picture or a sound goes in an archive: by its hash, with the
/// extension of its kind, e.g. `assets/3fa2...c1.webp`.
pub fn asset_path(hash: &FileHash, extension: &str) -> String {
    format!("{ASSETS}/{}.{extension}", hash.hex())
}

/// An archive of `manifest`, holding `files` by their paths in it, each of
/// the kind's own in its folder and each asset in `assets/`, with what is
/// kept of each asset. The manifest's `files` are worked out from them, so
/// whatever it held is replaced.
pub fn write(
    mut manifest: Manifest,
    files: &BTreeMap<String, Vec<u8>>,
    about: &BTreeMap<String, About>,
) -> Result<Vec<u8>, String> {
    manifest.format = FORMAT;
    manifest.files = Vec::new();
    // Sorted, each once, so the same needs make the same archive
    for names in [&mut manifest.needs.tilesets, &mut manifest.needs.themes] {
        names.sort();
        names.dedup();
    }
    for (path, bytes) in files {
        if !manifest.kind.holds(path) {
            return Err(format!(
                "`{path}` has no place in {}: {}",
                manifest.kind.words(),
                manifest.kind.places()
            ));
        }
        let told = about.get(path).cloned().unwrap_or_default();
        manifest.files.push(Entry {
            path: path.clone(),
            bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            sha256: FileHash::of(bytes).hex(),
            label: told.label,
            licence: told.licence,
            credit: told.credit,
        });
    }
    let mut all = files.clone();
    let text = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("the manifest could not be written: {e}"))?;
    all.insert(MANIFEST.to_string(), text);
    Ok(zip::write(&all))
}

/// An archive's contents read and checked against its manifest, within
/// `limits`, or why it is refused.
pub fn read(bytes: &[u8], limits: &zip::Limits) -> Result<Archive, String> {
    let mut files = zip::read(bytes, limits)?;
    let manifest = files.remove(MANIFEST).ok_or_else(|| {
        format!("this zip has no `{MANIFEST}`, so it is not an archive of Charming's")
    })?;
    let manifest = manifest_of(&manifest)?;
    let mut listed = BTreeMap::new();
    for entry in &manifest.files {
        if listed.insert(entry.path.as_str(), entry).is_some() {
            return Err(format!("the manifest lists `{}` twice", entry.path));
        }
    }
    for (path, bytes) in &files {
        let Some(entry) = listed.remove(path.as_str()) else {
            return Err(format!(
                "`{path}` is in the archive, but not in its manifest, so it may have been added on the way"
            ));
        };
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if entry.bytes != size || FileHash::of(bytes).hex() != entry.sha256 {
            return Err(format!(
                "`{path}` is not the file the manifest says, so it has been changed on the way"
            ));
        }
        if !manifest.kind.holds(path) {
            return Err(format!(
                "`{path}` has no place in {}: {}",
                manifest.kind.words(),
                manifest.kind.places()
            ));
        }
    }
    if let Some(path) = listed.keys().next() {
        return Err(format!(
            "the manifest lists `{path}`, which is not in the archive"
        ));
    }
    Ok(Archive { manifest, files })
}

impl Manifest {
    /// What it says of itself, in words, a line each: what it is and who
    /// made it, what it needs, and what it holds.
    pub fn words(&self) -> Vec<String> {
        let mut first = self.name.clone();
        if let Some(version) = &self.version {
            first.push_str(&format!(" {version}"));
        }
        first.push_str(&format!(", {}", self.kind.words()));
        if !self.authors.is_empty() {
            first.push_str(&format!(" by {}", self.authors.join(", ")));
        }
        if let Some(licence) = &self.licence {
            first.push_str(&format!(", {licence}"));
        }
        let mut lines = vec![first];
        if let Some(attribution) = &self.attribution {
            lines.push(attribution.clone());
        }
        let of = |need: &Need| match &need.version {
            Some(v) => format!("{} {v}", need.id),
            None => need.id.clone(),
        };
        if let Some(system) = &self.needs.system {
            lines.push(format!("Plays with {}", of(system)));
        }
        if let Some(scenario) = &self.needs.scenario {
            lines.push(format!("For the scenario {}", of(scenario)));
        }
        for layer in &self.needs.layers {
            let need = Need {
                id: layer.id.clone(),
                version: layer.version.clone(),
            };
            let carried = if layer.carried {
                ", carried with it"
            } else {
                ""
            };
            lines.push(format!("With house rules {}{carried}", of(&need)));
        }
        let names = |what: &str, names: &[String]| match names {
            [] => None,
            [one] => Some(format!("the {what} {one}")),
            many => Some(format!("the {what}s {}", many.join(", "))),
        };
        let shared: Vec<String> = [
            names("tile set", &self.needs.tilesets),
            names("theme", &self.needs.themes),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !shared.is_empty() {
            lines.push(format!("Needs {}", shared.join(" and ")));
        }
        if self.kind == Kind::System {
            let carried: std::collections::BTreeSet<&str> = self
                .files
                .iter()
                .filter_map(|e| e.path.strip_prefix(&format!("{SCENARIOS}/")))
                .filter_map(|r| r.split_once('/').map(|(id, _)| id))
                .collect();
            if !carried.is_empty() {
                let ids: Vec<&str> = carried.into_iter().collect();
                lines.push(format!("Carries the scenarios {}", ids.join(", ")));
            }
        }
        let assets = self
            .files
            .iter()
            .filter(|e| e.path.starts_with(&format!("{ASSETS}/")))
            .count();
        let made = match self.made.revision {
            // "with", as "by" is its authors
            Some(revision) => format!("Made with {}, at revision {revision}", self.made.by),
            None => format!("Made with {}", self.made.by),
        };
        lines.push(made);
        let files = match self.files.len() {
            1 => "1 file".to_string(),
            n => format!("{n} files"),
        };
        lines.push(match assets {
            0 => format!("{files}, each as the manifest says"),
            1 => format!("{files}, 1 of them a picture or a sound, each as the manifest says"),
            n => format!("{files}, {n} of them pictures or sounds, each as the manifest says"),
        });
        lines
    }
}

/// The manifest, read, of a format this Charming reads.
pub fn manifest_of(text: &[u8]) -> Result<Manifest, String> {
    #[derive(Deserialize)]
    struct Format {
        format: u32,
    }
    let format: Format =
        serde_json::from_slice(text).map_err(|e| format!("`{MANIFEST}` cannot be read: {e}"))?;
    if format.format > FORMAT {
        return Err(format!(
            "this archive is of format {}, made by a later Charming than this server, which reads format {FORMAT}: the server's operator can update it",
            format.format
        ));
    }
    let manifest: Manifest = serde_json::from_slice(text)
        .map_err(|e| format!("`{MANIFEST}` is not as an archive's manifest is: {e}"))?;
    if manifest.lineage.len() != 32 || !manifest.lineage.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("the manifest's `lineage` is not 32 hex digits".into());
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::*;

    const LIMITS: zip::Limits = zip::Limits {
        files: 8,
        file_bytes: 4096,
        bytes: 8192,
        what: "an archive",
    };

    fn manifest() -> Manifest {
        Manifest {
            format: FORMAT,
            kind: Kind::Scenario,
            id: "the_old_mill".into(),
            name: "The Old Mill".into(),
            version: Some("1.2.0".into()),
            lineage: "6f1c0e8a9d2b47e3a5c4f0b1d2e3a4b5".into(),
            needs: Needs {
                system: Some(Need {
                    id: "uugh".into(),
                    version: Some("0.1.0".into()),
                }),
                ..Needs::default()
            },
            made: Made {
                at: 1_795_392_006_000,
                by: "Charming 0.31.0, API 1.177.0".into(),
                revision: Some(12),
            },
            authors: vec!["Ann".into()],
            licence: Some("CC-BY-4.0".into()),
            attribution: None,
            files: Vec::new(),
        }
    }

    fn files() -> BTreeMap<String, Vec<u8>> {
        BTreeMap::from([
            (
                "scenario/scenario.charmrpg".to_string(),
                b"scenario \"the_old_mill\" {}\n".to_vec(),
            ),
            ("assets/ab.webp".to_string(), vec![1, 2, 3]),
        ])
    }

    fn zip_with(files: &BTreeMap<String, Vec<u8>>, manifest: &Manifest) -> Vec<u8> {
        let mut all = files.clone();
        all.insert(MANIFEST.into(), serde_json::to_vec(manifest).unwrap());
        zip::write(&all)
    }

    #[test]
    fn an_archive_goes_out_and_comes_back_the_same() {
        let about = BTreeMap::from([(
            "assets/ab.webp".to_string(),
            About {
                label: Some("The yard".into()),
                licence: Some("CC0-1.0".into()),
                credit: None,
            },
        )]);
        let made = write(manifest(), &files(), &about).unwrap();
        // The same every time
        assert_eq!(made, write(manifest(), &files(), &about).unwrap());
        let read = read(&made, &LIMITS).unwrap();
        assert_eq!(read.files, files());
        assert_eq!(read.manifest.files.len(), 2);
        assert_eq!(read.manifest.files[0].path, "assets/ab.webp");
        assert_eq!(read.manifest.files[0].label.as_deref(), Some("The yard"));
        assert_eq!(
            read.manifest.files[1].sha256,
            FileHash::of(b"scenario \"the_old_mill\" {}\n").hex()
        );
        let own = read.own_text().unwrap();
        assert_eq!(own.keys().collect::<Vec<_>>(), ["scenario.charmrpg"]);
        assert_eq!(read.manifest.id, "the_old_mill");
    }

    #[test]
    fn a_file_changed_added_or_missing_on_the_way_is_refused() {
        let made = read(
            &write(manifest(), &files(), &BTreeMap::new()).unwrap(),
            &LIMITS,
        )
        .unwrap();
        let listed = made.manifest;
        // Changed
        let mut changed = files();
        changed.insert(
            "scenario/scenario.charmrpg".into(),
            b"scenario \"theft\" {}\n".to_vec(),
        );
        let said = read(&zip_with(&changed, &listed), &LIMITS).unwrap_err();
        assert!(said.contains("changed on the way"), "{said}");
        // Added
        let mut added = files();
        added.insert("scenario/more.charmrpg".into(), b"x".to_vec());
        let said = read(&zip_with(&added, &listed), &LIMITS).unwrap_err();
        assert!(said.contains("not in its manifest"), "{said}");
        // Missing
        let mut missing = files();
        missing.remove("assets/ab.webp");
        let said = read(&zip_with(&missing, &listed), &LIMITS).unwrap_err();
        assert!(said.contains("which is not in the archive"), "{said}");
        // A file outside the kind's folder
        let mut stray = listed;
        stray.files.push(Entry {
            path: "elsewhere/x".into(),
            bytes: 1,
            sha256: FileHash::of(b"x").hex(),
            label: None,
            licence: None,
            credit: None,
        });
        let mut with_stray = files();
        with_stray.insert("elsewhere/x".into(), b"x".to_vec());
        stray.files.sort_by(|a, b| a.path.cmp(&b.path));
        let said = read(&zip_with(&with_stray, &stray), &LIMITS).unwrap_err();
        assert!(said.contains("has no place in a scenario"), "{said}");
        assert!(write(manifest(), &with_stray, &BTreeMap::new()).is_err());
    }

    #[test]
    fn a_game_system_carries_its_scenarios_and_all_kinds_of_file() {
        let mut system = manifest();
        system.kind = Kind::System;
        system.id = "mysystem".into();
        system.name = "My System".into();
        system.needs = Needs::default();
        let files = BTreeMap::from([
            (
                "system/system.charmrpg".to_string(),
                b"system \"mysystem\" {}\n".to_vec(),
            ),
            ("system/art/pic.webp".to_string(), vec![0, 159, 146]),
            ("system/NOTICE.md".to_string(), b"Notice\n".to_vec()),
            (
                "scenarios/crypt/scenario.charmrpg".to_string(),
                b"a\n".to_vec(),
            ),
            (
                "scenarios/temple/maps/a.charmrpg".to_string(),
                b"b\n".to_vec(),
            ),
        ]);
        let made = write(system.clone(), &files, &BTreeMap::new()).unwrap();
        assert_eq!(
            made,
            write(system.clone(), &files, &BTreeMap::new()).unwrap()
        );
        let read = read(&made, &LIMITS).unwrap();
        assert_eq!(read.files, files);
        assert_eq!(read.own().len(), 3);
        let carried = read.carried();
        assert_eq!(carried.keys().collect::<Vec<_>>(), ["crypt", "temple"]);
        assert_eq!(
            carried["temple"].keys().collect::<Vec<_>>(),
            ["maps/a.charmrpg"]
        );
        let words = read.manifest.words();
        assert!(words[0].contains("a game system"), "{words:?}");
        assert!(words.contains(&"Carries the scenarios crypt, temple".to_string()));
        // A scenario's files directly in `scenarios/`, or another folder, have no place
        for stray in ["scenarios/loose.charmrpg", "world/x", "scenario/x"] {
            let mut bad = files.clone();
            bad.insert(stray.into(), b"x".to_vec());
            let said = write(system.clone(), &bad, &BTreeMap::new()).unwrap_err();
            assert!(said.contains("has no place in a game system"), "{said}");
        }
        // Only a game system carries scenarios
        assert!(write(manifest(), &files, &BTreeMap::new()).is_err());
    }

    #[test]
    fn the_shared_tile_sets_and_themes_needed_are_sorted_said_and_checked() {
        let mut m = manifest();
        m.needs.tilesets = vec!["swamp".into(), "dungeon".into(), "swamp".into()];
        m.needs.themes = vec!["parchment".into()];
        let made = write(m, &files(), &BTreeMap::new()).unwrap();
        let read = read(&made, &LIMITS).unwrap();
        assert_eq!(read.manifest.needs.tilesets, ["dungeon", "swamp"]);
        assert_eq!(read.manifest.needs.themes, ["parchment"]);
        let words = read.manifest.words();
        assert!(
            words.contains(&"Needs the tile sets dungeon, swamp and the theme parchment".into()),
            "{words:?}"
        );
        // Left out of the manifest when empty, so an archive needing none is as it was
        let plain = write(manifest(), &files(), &BTreeMap::new()).unwrap();
        let text = String::from_utf8_lossy(&plain).to_string();
        assert!(!text.contains("tilesets") && !text.contains("themes"));

        let dir = tempfile::tempdir().unwrap();
        for (folder, file, name) in [
            ("tilesets", "tileset.charmrpg", "dungeon"),
            ("themes", "theme.charmrpg", "parchment"),
        ] {
            let at = dir.path().join(folder).join(name);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join(file), "x").unwrap();
        }
        let missing = read.manifest.needs.missing_in(dir.path());
        assert_eq!(missing.tilesets, ["swamp"]);
        assert!(missing.themes.is_empty());
        let said = missing.words();
        assert!(said.contains("the tile set swamp"), "{said}");
        assert!(said.contains("content/tilesets/"), "{said}");
        // A name which is not a folder's is not found
        let odd = Needs {
            tilesets: vec!["../dungeon".into()],
            ..Needs::default()
        };
        assert_eq!(odd.missing_in(dir.path()).tilesets, ["../dungeon"]);
    }

    #[test]
    fn a_zip_with_no_manifest_or_a_later_one_is_said_to_be() {
        let said = read(&zip::write(&files()), &LIMITS).unwrap_err();
        assert!(said.contains("not an archive of Charming's"), "{said}");
        let mut later = serde_json::to_value(manifest()).unwrap();
        later["format"] = serde_json::json!(FORMAT + 1);
        later["what_a_later_one_says"] = serde_json::json!(true);
        let mut all = files();
        all.insert(MANIFEST.into(), serde_json::to_vec(&later).unwrap());
        let said = read(&zip::write(&all), &LIMITS).unwrap_err();
        assert!(said.contains("made by a later Charming"), "{said}");
        let mut odd = manifest();
        odd.lineage = "not hex".into();
        let said = read(&zip_with(&BTreeMap::new(), &odd), &LIMITS).unwrap_err();
        assert!(said.contains("lineage"), "{said}");
    }
}
