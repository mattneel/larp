//! `LARP_SHADER_SOURCES`: the digest of the translator's sources as the
//! shader cache keys on them (`src_hash.rs`, `larp_shader::SOURCES_DIGEST`):
//! the files of `larp_shader::sources()`, read from its list in `src/lib.rs`
//! (`src_list.rs`), without comments, doc comments and `#[cfg(test)]` items.
//! The rules' data files and the scoped subsystems are not in that list: each
//! program's key takes what applies to it of them (`emit::rules_for`).
//! `tests/src_hash.rs` holds the files read here to the texts `sources()`
//! compiled in.

#[path = "src_hash.rs"]
mod src_hash;
#[path = "src_list.rs"]
mod src_list;

use std::path::PathBuf;

fn main() {
    // The folder is watched with every file under it; the script's own
    // files (`src_hash.rs`, `src_list.rs` too) are watched as its sources.
    println!("cargo:rerun-if-changed=src");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let lib = std::fs::read_to_string(root.join("src/lib.rs")).expect("larp-shader src/lib.rs");
    let files = src_list::listed(&lib).expect("`pub fn sources()` and its list in src/lib.rs");
    let digest = src_hash::digest(&root, &files).expect("larp-shader sources read");
    println!("cargo:rustc-env=LARP_SHADER_SOURCES={digest}");
}
