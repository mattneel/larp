//! [`sources`] and [`SWITCHES`] against the crate's source tree. These live outside `src` so
//! they are no part of [`sources`], whose texts key the shader cache.

use larp_shader::{SWITCHES, sources};
use std::collections::BTreeSet;
use std::path::Path;

/// Every `.rs` file under `src`, by its path from there with `/` separators, with its text.
fn source_files() -> Vec<(String, String)> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("read a source directory") {
            let entry = entry.expect("a source directory entry");
            let name = entry.file_name().into_string().expect("a UTF-8 file name");
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if entry.file_type().expect("a file type").is_dir() {
                walk(&entry.path(), &rel, out);
            } else if rel.ends_with(".rs") {
                let text = std::fs::read_to_string(entry.path()).expect("read a source file");
                out.push((rel, text));
            }
        }
    }
    let mut out = Vec::new();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    walk(&src, "", &mut out);
    out.sort();
    out
}

/// The data files of the rules by hash, which [`sources`] leaves out by design.
fn is_per_program_data(path: &str) -> bool {
    path == "emit/sites/table.rs"
        || path
            .strip_prefix("emit/by_hash/")
            .is_some_and(|file| !file.contains('/'))
}

/// [`sources`] lists every source file but the per-program data files, each once: a new
/// module left out would let stale translations be reused.
#[test]
fn sources_covers_every_source_file() {
    let files = source_files();
    let expected: BTreeSet<&str> = files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| !is_per_program_data(p))
        .collect();
    let mut registered = BTreeSet::new();
    for (i, text) in sources().iter().enumerate() {
        let matching: Vec<&str> = files
            .iter()
            .filter(|(_, t)| t.as_str() == *text)
            .map(|(p, _)| p.as_str())
            .collect();
        assert_eq!(matching.len(), 1, "sources()[{i}]: {matching:?}");
        let file = matching[0];
        assert!(registered.insert(file), "{file} twice in sources()");
    }
    assert_eq!(
        registered, expected,
        "sources() must list every file under src but emit/by_hash/*.rs and \
         emit/sites/table.rs"
    );
}

/// The `LARP_...` names the crate reads that are no part of what a translation is made
/// with, each with why. A name read but in neither this nor [`SWITCHES`] fails the test
/// below until it is classified.
const NOT_SWITCHES: &[&str] = &[
    // WARP for the host checks (`emit::host`); what the host's wave size makes of a
    // translation is in its key through `emit::host_uses_wave32()`.
    "LARP_WARP",
    // The D3D12 debug layer on the host checks' device (`emit::host`): diagnostics only.
    "LARP_D3D12_DEBUG",
    // Where the DXIL validator's DLL is (`emit::validator`): validation, not translation.
    "LARP_DXIL",
    // GPU-based validation in the host GPU tests (`emit::buffer_tests`): tests only.
    "LARP_TEST_GBV",
];

/// Every `LARP_...` string literal in the crate's sources (but `lib.rs`, whose [`SWITCHES`]
/// would count itself) is a switch in [`SWITCHES`] or a name in [`NOT_SWITCHES`], and every
/// listed name is still read. Mentions in comments are not reads and are not counted.
#[test]
fn switches_covers_every_read_larp_variable() {
    let files = source_files();
    let mut read = BTreeSet::new();
    for (path, text) in &files {
        if path == "lib.rs" {
            continue;
        }
        for (at, _) in text.match_indices("\"LARP_") {
            let name = &text[at + 1..];
            let end = name
                .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
                .unwrap_or(name.len());
            read.insert(&name[..end]);
        }
    }
    let switches: BTreeSet<&str> = SWITCHES.iter().copied().collect();
    let others: BTreeSet<&str> = NOT_SWITCHES.iter().copied().collect();
    let both: Vec<&&str> = switches.intersection(&others).collect();
    assert!(both.is_empty(), "in SWITCHES and NOT_SWITCHES: {both:?}");
    let classified: BTreeSet<&str> = switches.union(&others).copied().collect();
    assert_eq!(
        read, classified,
        "every LARP_ variable read goes in SWITCHES (part of a translation's identity) or \
         in NOT_SWITCHES with why"
    );
}
