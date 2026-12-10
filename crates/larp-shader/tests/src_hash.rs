//! `src_hash.rs`: what of the translator's sources the kept translations
//! key on (`larp_shader::SOURCES_DIGEST`, made by `build.rs`). An edit to a
//! comment, a doc comment, the layout, the line ends or a test keeps the
//! key; an edit to the code makes a new one.

#[path = "../src_hash.rs"]
mod src_hash;
#[path = "../src_list.rs"]
mod src_list;

use std::path::{Path, PathBuf};

use src_hash::canonical;

fn form(text: &str) -> String {
    canonical(text).unwrap_or_else(|e| panic!("does not parse ({e}):\n{text}"))
}

#[test]
fn comments_doc_comments_layout_and_line_ends_do_not_count() {
    let plain = "fn f(x: u32) -> u32 { x + 1 }\nconst S: &str = \"a\nb\";\n";
    // No comma after the last parameter: that one is a token, and counts.
    let dressed = "//! The module.\r\n\r\n/// What `f` does.\r\n#[doc = \"More.\"]\r\n// A note.\r\nfn f(\r\n    x: u32 /* in line */\r\n) -> u32 {\r\n    x + 1 // at the end\r\n}\r\n\r\nconst S: &str = \"a\r\nb\";\r\n";
    assert_eq!(form(plain), form(dressed));
}

#[test]
fn items_under_cfg_test_do_not_count() {
    let plain = "struct S;\nimpl S { fn a(&self) {} }\ntrait T { fn b(&self); }\nmod m { pub fn c() {} }\n";
    let tested = "\
        #[cfg(test)]\nuse std::fmt;\n\
        struct S;\n\
        impl S {\n    fn a(&self) {}\n    #[cfg(test)]\n    fn only_tests(&self) {}\n}\n\
        trait T {\n    fn b(&self);\n    #[cfg(test)]\n    fn only_tests(&self) {}\n}\n\
        mod m {\n    pub fn c() {}\n    #[cfg(test)]\n    mod tests {\n        #[test]\n        fn c_runs() { super::c() }\n    }\n}\n\
        #[cfg(test)]\nmod tests {\n    #[test]\n    fn it() { assert_eq!(1 + 1, 2); }\n}\n";
    assert_eq!(form(plain), form(tested));
}

#[test]
fn code_strings_and_other_conditions_count() {
    let base = form("fn f() -> u32 { g(\"a\") + 1 }\n");
    for changed in [
        // A value, a string's contents, an operator, a name.
        "fn f() -> u32 { g(\"a\") + 2 }\n",
        "fn f() -> u32 { g(\"b\") + 1 }\n",
        "fn f() -> u32 { g(\"a\") - 1 }\n",
        "fn f() -> u32 { h(\"a\") + 1 }\n",
        // An attribute that is no doc comment.
        "#[inline]\nfn f() -> u32 { g(\"a\") + 1 }\n",
        // Items under a condition that is not `test` alone are code.
        "fn f() -> u32 { g(\"a\") + 1 }\n#[cfg(not(test))]\nfn k() {}\n",
        "fn f() -> u32 { g(\"a\") + 1 }\n#[cfg(all(test, windows))]\nfn k() {}\n",
        "fn f() -> u32 { g(\"a\") + 1 }\n#[cfg(feature = \"diagnostics\")]\nfn k() {}\n",
    ] {
        assert_ne!(base, form(changed), "kept the key:\n{changed}");
    }
}

/// The files `build.rs` digests: those of `sources()`'s list in `src/lib.rs`.
fn keyed_sources(root: &Path) -> Vec<PathBuf> {
    let lib = std::fs::read_to_string(root.join("src/lib.rs")).unwrap();
    src_list::listed(&lib).expect("`pub fn sources()` and its list in src/lib.rs")
}

/// A source that does not parse would go into the digest as its text, and
/// its comments and tests would count again without a word.
#[test]
fn every_keyed_source_parses() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let unparsed: Vec<String> = keyed_sources(root)
        .iter()
        .filter_map(|file| {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            canonical(&text).err().map(|e| format!("{}: {e}", file.display()))
        })
        .collect();
    assert!(unparsed.is_empty(), "sources that do not parse: {unparsed:#?}");
}

/// The digest `build.rs` made is the one of exactly the texts `sources()`
/// compiled in, in its order: a list read wrong shows here.
#[test]
fn the_digest_is_of_exactly_the_files_of_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let files = keyed_sources(root);
    let texts: Vec<String> = files.iter().map(|file| std::fs::read_to_string(root.join(file)).unwrap()).collect();
    let compiled: Vec<&str> = larp_shader::sources().to_vec();
    assert_eq!(texts, compiled, "the files read from the list are not the texts `sources()` holds");
    assert_eq!(src_hash::digest(root, &files).unwrap(), larp_shader::SOURCES_DIGEST);
}

/// The same over the translator's own files: each keeps its form with its
/// line ends turned over, a comment and a test module added, and loses it
/// to one added constant.
#[test]
fn every_keyed_source_keeps_its_form_through_comments_tests_and_line_ends() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in keyed_sources(root) {
        let text = std::fs::read_to_string(root.join(&file)).unwrap();
        let name = file.display();
        let base = form(&text);
        let turned = if text.contains("\r\n") {
            text.replace("\r\n", "\n")
        } else {
            text.replace('\n', "\r\n")
        };
        assert_eq!(base, form(&turned), "{name}: its line ends count");
        let dressed =
            format!("{text}\n// A note.\n#[cfg(test)]\nmod src_hash_probe {{\n    #[test]\n    fn runs() {{}}\n}}\n");
        assert_eq!(base, form(&dressed), "{name}: a comment and a test count");
        let changed = format!("{text}\nconst SRC_HASH_PROBE: u32 = 1;\n");
        assert_ne!(base, form(&changed), "{name}: a constant added does not count");
    }
}
