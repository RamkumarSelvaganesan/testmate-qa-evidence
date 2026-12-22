//! The shipped code of a crate's `src/`, for source guards: comments and
//! string or char literals are blanked, and every `#[cfg(test)]` item (a
//! `mod tests { … }`, a test-only `fn`, `use` or `mod x;`) is cut out.
//! Everything else in every file is kept, so a guard sees code that sits after
//! a file's first test-only item too.
//!
//! Shared by the core and desktop `size_guard` tests (`#[path]`).

use std::path::{Path, PathBuf};

/// `(path, shipped code)` for every `.rs` file under `src`, except files and
/// folders whose name contains `tests` (they are test-only modules).
pub fn shipped_sources(src: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    walk(src, &mut out);
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.contains("tests") {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else if name.ends_with(".rs") {
            if let Ok(text) = std::fs::read_to_string(&p) {
                out.push((p, shipped(&text)));
            }
        }
    }
}

/// The text with comments and literals blanked and `#[cfg(test)]` items cut.
/// Line breaks are kept, so line numbers still match the file.
pub fn shipped(text: &str) -> String {
    let code = blank_literals(text);
    if code.contains("#![cfg(test)]") {
        // The whole file is test-only.
        return code.chars().map(|c| if c == '\n' { c } else { ' ' }).collect();
    }
    let b = code.as_bytes();
    let mut keep = vec![true; b.len()];
    let attr = b"#[cfg(test)]";
    let mut i = 0;
    while let Some(at) = find(b, attr, i) {
        let end = item_end(b, at + attr.len());
        for k in keep.iter_mut().take(end).skip(at) {
            *k = false;
        }
        i = end.max(at + 1);
    }
    code.bytes()
        .zip(keep)
        .map(|(c, k)| if k || c == b'\n' { c as char } else { ' ' })
        .collect()
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    (from..hay.len().saturating_sub(needle.len() - 1)).find(|&i| hay[i..].starts_with(needle))
}

/// End (exclusive) of the item that starts after an attribute at `from`:
/// up to its `;` when that comes before any `{`, else to its matching `}`.
fn item_end(b: &[u8], from: usize) -> usize {
    let mut i = from;
    // Skip further attributes on the same item, e.g. `#[cfg(test)] #[allow(..)]`.
    loop {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b[i..].starts_with(b"#[") {
            let mut depth = 0usize;
            while i < b.len() {
                match b[i] {
                    b'[' => depth += 1,
                    b']' => {
                        depth -= 1;
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        } else {
            break;
        }
    }
    let mut depth = 0usize;
    while i < b.len() {
        match b[i] {
            b';' if depth == 0 => return i + 1,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    b.len()
}

/// Comments, string literals (plain, byte, raw) and char literals become
/// spaces; line breaks stay. Lifetimes (`'a`) are left as code.
fn blank_literals(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = b.to_vec();
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for c in out.iter_mut().take(to.min(b.len())).skip(from) {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"//") {
            let end = rest.iter().position(|&c| c == b'\n').map_or(b.len(), |n| i + n);
            blank(&mut out, i, end);
            i = end;
        } else if rest.starts_with(b"/*") {
            let mut depth = 0usize;
            let mut j = i;
            while j < b.len() {
                if b[j..].starts_with(b"/*") {
                    depth += 1;
                    j += 2;
                } else if b[j..].starts_with(b"*/") {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            blank(&mut out, i, j);
            i = j;
        } else if let Some(hashes) = raw_string_start(rest) {
            // r"…", r#"…"#, br#"…"#: ends at a quote followed by the same hashes.
            let open = rest.iter().position(|&c| c == b'"').unwrap_or(0) + 1;
            let mut j = i + open;
            let close: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat_n(b'#', hashes)).collect();
            while j < b.len() && !b[j..].starts_with(&close) {
                j += 1;
            }
            let end = (j + close.len()).min(b.len());
            blank(&mut out, i, end);
            i = end;
        } else if b[i] == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let end = (j + 1).min(b.len());
            blank(&mut out, i, end);
            i = end;
        } else if b[i] == b'\'' {
            // A char literal closes within a few bytes ('x', '\n', '\u{1F600}', 'é');
            // anything else is a lifetime or a label.
            let close = if rest.get(1) == Some(&b'\\') {
                rest.iter().skip(2).take(10).position(|&c| c == b'\'').map(|n| n + 2)
            } else {
                // Exactly one char between the quotes: `'a, 'b` is two lifetimes.
                rest.iter()
                    .skip(1)
                    .take(5)
                    .position(|&c| c == b'\'')
                    .map(|n| n + 1)
                    .filter(|&n| std::str::from_utf8(&rest[1..n]).is_ok_and(|s| s.chars().count() == 1))
            };
            match close {
                Some(n) if !rest[1..n].contains(&b'\n') => {
                    blank(&mut out, i, i + n + 1);
                    i += n + 1;
                }
                _ => i += 1,
            }
        } else {
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `Some(hash count)` when `rest` starts a raw string (`r"`, `r#"`, `br#"`),
/// and the `r` is not the end of a longer name (`for"` cannot happen; `bar#`
/// is not code).
fn raw_string_start(rest: &[u8]) -> Option<usize> {
    let r = if rest.starts_with(b"br") {
        2
    } else if rest.starts_with(b"r") {
        1
    } else {
        return None;
    };
    let hashes = rest[r..].iter().take_while(|&&c| c == b'#').count();
    (rest.get(r + hashes) == Some(&b'"')).then_some(hashes)
}

/// Every `(file:line, trap)` where shipped code contains one of `traps`.
pub fn trap_hits(files: &[(PathBuf, String)], traps: &[&str]) -> Vec<String> {
    let mut hits = Vec::new();
    for (path, code) in files {
        for (n, line) in code.lines().enumerate() {
            for trap in traps {
                if line.contains(trap) {
                    hits.push(format!("{}:{}: {trap}", path.display(), n + 1));
                }
            }
        }
    }
    hits
}
