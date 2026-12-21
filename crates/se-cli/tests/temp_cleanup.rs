//! DR-007: tests remove every temporary project they create.
//!
//! Tests build projects only through the shared guard in `tests/common`
//! (integration tests) or a Drop guard of their own inside the crate (unit
//! tests cannot reach `tests/common`); either guard removes its directory
//! when the test ends, pass or fail. The scan below walks every `.rs` file
//! under `crates/*/src` and `crates/*/tests`, so a direct call to the
//! environment's temporary-directory helper anywhere in test code fails,
//! naming the file and the line.
#![allow(non_snake_case)]

mod common;

use std::fs;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

use common::TempProject;

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read directory").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// 1-based line number of the byte at `pos`.
fn line_of(source: &str, pos: usize) -> usize {
    source[..pos].matches('\n').count() + 1
}

/// Whether `pos` lies strictly inside any of the `ranges`.
fn inside_any(ranges: &[(usize, usize)], pos: usize) -> bool {
    ranges.iter().any(|&(open, close)| open < pos && pos < close)
}

/// Whether a raw string literal starts at `i` (`r"..."`, `r#"..."#`), and how
/// many `#` it uses.
fn raw_string_hashes(source: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    let mut hashes = 0;
    while j < source.len() && source[j] == b'#' {
        hashes += 1;
        j += 1;
    }
    (source.get(j) == Some(&b'"')).then_some(hashes)
}

/// Index just past the raw string that starts at `i` and uses `hashes` `#`.
fn skip_raw_string(source: &[u8], i: usize, hashes: usize) -> usize {
    let mut j = i + 2 + hashes;
    while j < source.len() {
        if source[j] == b'"' {
            let mut k = j + 1;
            let mut seen = 0;
            while k < source.len() && source[k] == b'#' && seen < hashes {
                k += 1;
                seen += 1;
            }
            if seen == hashes {
                return k;
            }
        }
        j += 1;
    }
    j
}

/// Length in bytes of the character literal starting at `i`, or None when the
/// quote opens a lifetime or a loop label instead.
fn char_literal_len(source: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    if j < source.len() && source[j] == b'\\' {
        j += 2;
        if j < source.len() && source[j - 1] == b'u' && source[j] == b'{' {
            while j < source.len() && source[j] != b'}' {
                j += 1;
            }
            j += 1;
        }
    } else if j < source.len() && source[j] != b'\\' && source[j] != b'\'' {
        j += 1;
    } else {
        return None;
    }
    (j < source.len() && source[j] == b'\'').then_some(j + 1 - i)
}

/// A copy of `source` with comments, strings and character literals blanked
/// out, one byte for one byte. Positions in the copy line up with positions
/// in the original, so brace counting and keyword searches on the copy cannot
/// be fooled by braces inside strings such as `format!("se-{}", id)`.
fn code_only(source: &str) -> String {
    let original = source.as_bytes();
    let mut blanked = original.to_vec();
    let mut i = 0;
    while i < original.len() {
        let byte = original[i];
        if byte == b'/' && original.get(i + 1) == Some(&b'/') {
            while i < original.len() && original[i] != b'\n' {
                blanked[i] = b' ';
                i += 1;
            }
        } else if byte == b'/' && original.get(i + 1) == Some(&b'*') {
            blanked[i] = b' ';
            blanked[i + 1] = b' ';
            i += 2;
            let mut depth = 1;
            while i < original.len() && depth > 0 {
                if original[i] == b'/' && original.get(i + 1) == Some(&b'*') {
                    blanked[i] = b' ';
                    blanked[i + 1] = b' ';
                    depth += 1;
                    i += 2;
                } else if original[i] == b'*' && original.get(i + 1) == Some(&b'/') {
                    blanked[i] = b' ';
                    blanked[i + 1] = b' ';
                    depth -= 1;
                    i += 2;
                } else {
                    blanked[i] = b' ';
                    i += 1;
                }
            }
        } else if byte == b'"' {
            blanked[i] = b' ';
            i += 1;
            while i < original.len() {
                let c = original[i];
                blanked[i] = b' ';
                i += 1;
                if c == b'\\' && i < original.len() {
                    blanked[i] = b' ';
                    i += 1;
                } else if c == b'"' {
                    break;
                }
            }
        } else if byte == b'r' {
            if let Some(hashes) = raw_string_hashes(original, i) {
                blanked[i..i + 2 + hashes].fill(b' ');
                i = skip_raw_string(original, i, hashes);
            } else {
                i += 1;
            }
        } else if byte == b'\'' {
            if let Some(len) = char_literal_len(original, i) {
                blanked[i..i + len].fill(b' ');
                i += len;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    String::from_utf8(blanked).expect("blanking keeps the source valid UTF-8")
}

/// Index of the `}` matching the brace at `open` in `blanked`, where every
/// remaining brace is real code.
fn matching_brace(blanked: &str, open: usize) -> Option<usize> {
    let bytes = blanked.as_bytes();
    let mut depth = 0usize;
    for (i, &byte) in bytes.iter().enumerate().skip(open) {
        if byte == b'{' {
            depth += 1;
        } else if byte == b'}' && depth > 0 {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// One `impl ... { ... }` block of a source file.
struct ImplBlock {
    /// Byte offset of the block's opening brace.
    open: usize,
    /// Byte offset of the block's closing brace.
    close: usize,
    /// The type the impl is written for: the inherent type, or the type after `for`.
    type_name: String,
    /// Whether the implemented trait is `Drop`.
    for_drop: bool,
}

/// Splits an impl header into the type it is written for and whether the
/// implemented trait is `Drop`.
fn split_impl_header(header: &str) -> (String, bool) {
    match header.rfind(" for ") {
        Some(split) => {
            let trait_path = header[..split].trim();
            let type_name = header[split + 5..].trim();
            let for_drop = trait_path == "Drop" || trait_path.ends_with("::Drop");
            (type_name.to_owned(), for_drop)
        }
        None => (header.to_owned(), false),
    }
}

/// Every `impl` block of `blanked`, in source order.
fn impl_blocks(blanked: &str) -> Vec<ImplBlock> {
    let bytes = blanked.as_bytes();
    let not_ident = |c: char| !(c.is_ascii_alphanumeric() || c == '_');
    let mut blocks = Vec::new();
    let mut search = 0;
    while let Some(rel) = blanked[search..].find("impl") {
        let at = search + rel;
        search = at + "impl".len();
        let boundary_before = at == 0 || not_ident(char::from(bytes[at - 1]));
        let boundary_after = blanked[search..].chars().next().is_none_or(not_ident);
        if !boundary_before || !boundary_after {
            continue;
        }
        let Some(brace) = blanked[search..].find('{') else { continue };
        let open = search + brace;
        let Some(close) = matching_brace(blanked, open) else { continue };
        let header = blanked[search..open].split_whitespace().collect::<String>();
        let (type_name, for_drop) = split_impl_header(&header);
        blocks.push(ImplBlock { open, close, type_name, for_drop });
    }
    blocks
}

/// Byte ranges (opening brace to closing brace) of the `#[cfg(test)]` blocks
/// of a source file: the unit-test code.
fn test_regions(blanked: &str) -> Vec<(usize, usize)> {
    let attr = "#[cfg(test)]";
    let mut regions = Vec::new();
    let mut search = 0;
    while let Some(rel) = blanked[search..].find(attr) {
        search += rel + attr.len();
        let Some(brace) = blanked[search..].find('{') else { break };
        let open = search + brace;
        if let Some(close) = matching_brace(blanked, open) {
            regions.push((open, close));
        }
    }
    regions
}

/// Every `.rs` file under `crates/*/tests` and every `#[cfg(test)]` module
/// under `crates/*/src`: a call to the environment's temporary-directory
/// helper is allowed only in a guard definition, so unit tests converted to
/// a guard cannot regress to calling it directly either.
#[test]
fn test_DR_007_no_test_file_calls_the_temporary_directory_helper_directly() {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace crates directory");
    assert!(crates_dir.is_dir(), "missing {}", crates_dir.display());
    let mut crate_dirs: Vec<PathBuf> = fs::read_dir(crates_dir).expect("read").flatten().map(|e| e.path()).collect();
    crate_dirs.sort();

    // The needle is assembled at runtime so this file does not contain the
    // literal it scans for and does not flag itself.
    let needle = ["temp", "dir"].join("_");

    let mut offenders = Vec::new();
    for crate_dir in &crate_dirs {
        if !crate_dir.is_dir() {
            continue;
        }

        // Integration tests: the shared guard in tests/common is the only
        // definition allowed to call the helper.
        let tests_dir = crate_dir.join("tests");
        if tests_dir.is_dir() {
            let mut files = Vec::new();
            collect_rs_files(&tests_dir, &mut files);
            files.sort();
            for file in files {
                let relative = file.strip_prefix(&tests_dir).expect("under tests");
                if relative.starts_with("common") {
                    continue; // the shared guard module may use the helper.
                }
                let source = fs::read_to_string(&file).expect("read test source");
                for (pos, _) in source.match_indices(needle.as_str()) {
                    offenders.push(format!("{}:{}", file.display(), line_of(&source, pos)));
                }
            }
        }

        // Unit tests live in #[cfg(test)] modules under src, where they cannot
        // reach tests/common, so the crate gives them a Drop guard of their
        // own. Only the guard's own definition may call the helper: an impl
        // block of a type whose Drop impl removes the directory. A direct
        // call anywhere else in test code fails. Production code is not a
        // test creating a temporary project (the throwaway git index is
        // production code), so only the #[cfg(test)] modules are scanned.
        let src_dir = crate_dir.join("src");
        if src_dir.is_dir() {
            let mut files = Vec::new();
            collect_rs_files(&src_dir, &mut files);
            files.sort();
            for file in files {
                let source = fs::read_to_string(&file).expect("read source");
                let blanked = code_only(&source);
                let regions = test_regions(&blanked);
                if regions.is_empty() {
                    continue;
                }
                // A guard is a type whose Drop impl removes the directory.
                let blocks = impl_blocks(&blanked);
                let mut guards: Vec<&str> = Vec::new();
                for b in &blocks {
                    if b.for_drop && blanked[b.open + 1..b.close].contains("remove_dir_all") {
                        guards.push(b.type_name.as_str());
                    }
                }
                // The impl blocks of those types are the guard definitions:
                // only they may call the helper.
                let mut guard_impls: Vec<(usize, usize)> = Vec::new();
                for b in &blocks {
                    if !b.for_drop && guards.contains(&b.type_name.as_str()) {
                        guard_impls.push((b.open, b.close));
                    }
                }
                for (pos, _) in source.match_indices(needle.as_str()) {
                    if inside_any(&regions, pos) && !inside_any(&guard_impls, pos) {
                        offenders.push(format!("{}:{}", file.display(), line_of(&source, pos)));
                    }
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "DR-007: tests must build temporary projects through a guard that removes the directory when the test ends, pass or fail: the shared guard in tests/common for integration tests, a Drop guard inside the crate for unit tests. Only a guard's own definition may call the environment's temporary-directory helper; these call it directly:\n  {}",
        offenders.join("\n  ")
    );
}

#[test]
fn test_DR_007_guard_removes_its_directory_on_drop() {
    let first = TempProject::new();
    let second = TempProject::new();
    assert_ne!(first.path(), second.path(), "each guard must own a fresh unique directory");
    let path = first.path().to_path_buf();
    assert!(path.is_dir(), "guard must create its directory at {}", path.display());
    drop(first);
    assert!(!path.exists(), "guard must remove its directory when dropped: {}", path.display());
}

#[test]
fn test_DR_007_guard_removes_its_directory_when_the_test_panics() {
    let mut captured: Option<PathBuf> = None;
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let guard = TempProject::new();
        captured = Some(guard.path().to_path_buf());
        panic!("simulated failing test");
    }));
    assert!(result.is_err(), "the inner test must panic");
    let path = captured.expect("captured the panicking test's directory");
    assert!(!path.exists(), "guard must remove its directory even when the test panics: {}", path.display());
}

/// The other guard tests drop an empty directory; the unit tests the guard
/// covers build whole project trees, so the guard must remove nested
/// directories and files too, not only the directory it created.
#[test]
fn test_DR_007_guard_removes_a_non_empty_project_tree_on_drop() {
    let guard = TempProject::new();
    let root = guard.path().to_path_buf();
    for dir in ["se", "se/items", "src", "engine/se/nodes/render"] {
        fs::create_dir_all(root.join(dir)).expect("create project directory");
    }
    fs::write(root.join("se/items/SYR-017.md"), "# Needs\n\n## SYR-017 Run headless\n").expect("write item file");
    fs::write(root.join("se/records.csv"), "item,method\n").expect("write record file");
    fs::write(root.join("src/main.rs"), "fn main() {}\n").expect("write source file");
    fs::write(root.join("engine/se/nodes/render/design.md"), "# Design\n").expect("write node file");
    assert!(root.join("se/items/SYR-017.md").is_file(), "the project tree must exist before the guard is dropped");
    drop(guard);
    assert!(!root.exists(), "guard must remove the whole project tree, files and all: {}", root.display());
}
