//! `larp_shader::sources` (part of what identifies the translator, and so
//! of every kept translation's key) holds every source of the crate but the
//! data entries of the rules by hash, each exactly once.
//!
//! Here, not in `src/`: `lib.rs` is among the sources, and a test added to
//! it would change the key of every kept translation.

use std::path::{Path, PathBuf};

/// What a file of data entries begins with (`emit/by_hash/`, and
/// `emit/sites/table.rs`): each program's key takes its own entries, not
/// the translator's.
const DATA_ENTRIES: &str = "// The entries of ";

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn sources_holds_every_source_but_the_data_entries_once() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    files.sort();
    let sources = larp_shader::sources();
    let mut code = 0;
    let mut missing = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        let name = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let listed = sources.iter().any(|s| *s == text);
        if text.starts_with(DATA_ENTRIES) {
            assert!(
                name.starts_with("emit/by_hash/") || name == "emit/sites/table.rs",
                "{name}: data entries outside `emit/by_hash/` and `emit/sites/table.rs`"
            );
            assert!(
                !listed,
                "{name}: data entries are not the translator's sources"
            );
        } else {
            code += 1;
            if !listed {
                missing.push(name);
            }
        }
    }
    assert!(
        missing.is_empty(),
        "sources not in `larp_shader::sources`: {missing:?}"
    );
    assert_eq!(
        code,
        sources.len(),
        "`larp_shader::sources` holds an entry twice"
    );
}

/// The `LARP_...` names the crate reads that are no part of what a
/// translation is made with, each with why. A name read but in neither this
/// nor `larp_shader::SWITCHES` fails the test below until it is classified.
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

/// Every `LARP_...` string literal in the crate's sources (but `lib.rs`,
/// whose `SWITCHES` would count itself) is a switch in
/// `larp_shader::SWITCHES` or a name in [`NOT_SWITCHES`], and every listed
/// name is still read. Mentions in comments are not reads and are not
/// counted.
#[test]
fn switches_covers_every_read_larp_variable() {
    use std::collections::BTreeSet;

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let lib = src.join("lib.rs");
    let texts: Vec<String> = files
        .iter()
        .filter(|path| **path != lib)
        .map(|path| std::fs::read_to_string(path).unwrap())
        .collect();
    let mut read = BTreeSet::new();
    for text in &texts {
        for (at, _) in text.match_indices("\"LARP_") {
            let name = &text[at + 1..];
            let end = name
                .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
                .unwrap_or(name.len());
            read.insert(&name[..end]);
        }
    }
    let switches: BTreeSet<&str> = larp_shader::SWITCHES.iter().copied().collect();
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
