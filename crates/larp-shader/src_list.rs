//! The files of `larp_shader::sources()`, read from its list in `src/lib.rs`
//! (the `include_str!` paths inside `pub fn sources()`), as paths under the
//! package's root. Used by `build.rs` (the files `LARP_SHADER_SOURCES` is the
//! digest of) and by `tests/src_hash.rs`, so the digest covers exactly the
//! global list: the scoped and auxiliary sources stay out of it, as they stay
//! out of `sources()`.

use std::path::PathBuf;

/// The paths of the entries of `sources()` in `lib_rs`, in their order;
/// `None` if the function, its list or an entry's closing quote is not there.
pub fn listed(lib_rs: &str) -> Option<Vec<PathBuf>> {
    let body = lib_rs.split_once("pub fn sources()")?.1;
    let list = body.split_once("&[")?.1.split_once(']')?.0;
    let files: Option<Vec<PathBuf>> = list
        .split("include_str!(\"")
        .skip(1)
        .map(|entry| entry.split_once('"').map(|(path, _)| PathBuf::from("src").join(path)))
        .collect();
    files.filter(|files| !files.is_empty())
}
