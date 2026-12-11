use std::path::{Path, PathBuf};

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn raw_string_hashes(chars: &[char], start: usize) -> Option<usize> {
    let mut j = start;
    while j < chars.len() && chars[j] == '#' {
        j += 1;
    }
    if j < chars.len() && chars[j] == '"' {
        Some(j - start)
    } else {
        None
    }
}

fn comment_lines(src: &str) -> Vec<usize> {
    let chars: Vec<char> = src.chars().collect();
    let mut found = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let mark = |found: &mut Vec<usize>, line: usize| {
        if found.last() != Some(&line) {
            found.push(line);
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let prev_ident = i > 0 && is_ident(chars[i - 1]);
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == '/' && next == Some('/') {
            mark(&mut found, line);
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            mark(&mut found, line);
            let mut depth = 1;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '\n' {
                    line += 1;
                    mark(&mut found, line);
                    i += 1;
                } else if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    i += 1;
                }
                if chars.get(i) == Some(&'\n') {
                    line += 1;
                }
                i += 1;
            }
            i += 1;
        } else if !prev_ident
            && (c == 'r' || (matches!(c, 'b' | 'c') && next == Some('r')))
            && raw_string_hashes(&chars, i + if c == 'r' { 1 } else { 2 }).is_some()
        {
            let start = i + if c == 'r' { 1 } else { 2 };
            let hashes = raw_string_hashes(&chars, start).unwrap_or(0);
            i = start + hashes + 1;
            loop {
                if i >= chars.len() {
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                }
                if chars[i] == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')) {
                    i += 1 + hashes;
                    break;
                }
                i += 1;
            }
        } else if c == '\'' {
            if next == Some('\\') {
                i += 3;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if chars.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    found
}

fn is_tool_directive(line_no: usize, line: &str) -> bool {
    let t = line.trim_start();
    (line_no == 1 && line.starts_with("#!"))
        || t.starts_with("# syntax=")
        || t.contains("SPDX-License-Identifier:")
}

fn hash_comment_lines(src: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for (idx, line) in src.lines().enumerate() {
        let line_no = idx + 1;
        if is_tool_directive(line_no, line) {
            continue;
        }
        let mut quote: Option<char> = None;
        let mut prev = ' ';
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match quote {
                Some(q) => {
                    if c == '\\' && q == '"' {
                        chars.next();
                    } else if c == q {
                        quote = None;
                    }
                }
                None => {
                    if c == '#' && prev.is_whitespace() {
                        found.push(line_no);
                        break;
                    }
                    if matches!(c, '"' | '\'' | '`') {
                        quote = Some(c);
                    }
                }
            }
            prev = c;
        }
    }
    found
}

fn is_hash_comment_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    matches!(ext, "toml" | "yaml" | "yml" | "sh" | "bash" | "just")
        || name.eq_ignore_ascii_case("justfile")
        || name == "Dockerfile"
        || name.ends_with(".Dockerfile")
}

fn hash_comment_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if !matches!(
                name.to_str(),
                Some(".git" | ".base" | ".cargo-home" | ".claude" | "target")
            ) {
                hash_comment_files(&path, out);
            }
        } else if is_hash_comment_file(&path) {
            out.push(path);
        }
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn core_sources_have_no_comments() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for sub in ["src", "tests", "examples"] {
        rust_files(&root.join(sub), &mut files);
    }
    files.sort();
    assert!(
        !files.is_empty(),
        "no .rs files found under {}",
        root.display()
    );
    let mut hits = Vec::new();
    for path in &files {
        let src = std::fs::read_to_string(path)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
        let rel = path.strip_prefix(&root).unwrap_or(path);
        for line in comment_lines(&src) {
            hits.push(format!("{}:{line}", rel.display()));
        }
    }
    assert!(
        hits.is_empty(),
        "comments found ({}):\n{}",
        hits.len(),
        hits.join("\n")
    );
}

#[test]
fn config_files_have_no_hash_comments() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let root = root.canonicalize().unwrap_or(root);
    let mut files = Vec::new();
    hash_comment_files(&root, &mut files);
    files.sort();
    for expected in [
        "justfile",
        "Cargo.toml",
        "core/Cargo.toml",
        ".github/workflows/ci.yaml",
        "docker/dev.Dockerfile",
    ] {
        assert!(
            files.contains(&root.join(expected)),
            "{expected} is not scanned"
        );
    }
    let mut hits = Vec::new();
    for path in &files {
        let src = std::fs::read_to_string(path)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
        let rel = path.strip_prefix(&root).unwrap_or(path);
        for line in hash_comment_lines(&src) {
            hits.push(format!("{}:{line}", rel.display()));
        }
    }
    assert!(
        hits.is_empty(),
        "comments found ({}):\n{}",
        hits.len(),
        hits.join("\n")
    );
}

#[test]
fn hash_comment_at_line_start_is_found() {
    assert_eq!(
        hash_comment_lines("a = 1\n# note\n  # indented\n"),
        vec![2, 3]
    );
}

#[test]
fn trailing_hash_comment_is_found() {
    assert_eq!(hash_comment_lines("a = 1 # why\nb = 2\n"), vec![1]);
}

#[test]
fn hash_inside_quotes_is_not_a_comment() {
    assert!(hash_comment_lines("a = \"x # y\"\nb: 'p # q'\nc := `echo # z`\n").is_empty());
}

#[test]
fn escaped_quote_keeps_hash_in_string() {
    assert!(hash_comment_lines("a = \"x \\\" # y\"\n").is_empty());
}

#[test]
fn hash_without_leading_space_is_not_a_comment() {
    assert!(hash_comment_lines("key: ${{ x }}#frag\necho $#\nn=${#v}\n").is_empty());
}

#[test]
fn shebang_on_first_line_is_allowed() {
    assert!(hash_comment_lines("#!/usr/bin/env bash\necho hi\n").is_empty());
}

#[test]
fn shebang_after_first_line_is_a_comment() {
    assert_eq!(hash_comment_lines("echo hi\n#!/bin/sh\n"), vec![2]);
}

#[test]
fn dockerfile_syntax_directive_is_allowed() {
    assert!(hash_comment_lines("# syntax=docker/dockerfile:1\nFROM scratch\n").is_empty());
}

#[test]
fn spdx_line_is_allowed() {
    assert!(hash_comment_lines("# SPDX-License-Identifier: Apache-2.0\nx = 1\n").is_empty());
}

#[test]
fn line_comment_is_found() {
    assert_eq!(comment_lines("let a = 1;\n// note\nlet b = 2;\n"), vec![2]);
}

#[test]
fn doc_comments_are_found() {
    assert_eq!(
        comment_lines("//! crate\n/// item\nfn f() {}\n"),
        vec![1, 2]
    );
}

#[test]
fn trailing_comment_is_found() {
    assert_eq!(comment_lines("let a = 1;\nlet b = 2; // why\n"), vec![2]);
}

#[test]
fn block_comment_reports_every_line() {
    assert_eq!(
        comment_lines("fn f() {}\n/* a\nb */\nfn g() {}\n"),
        vec![2, 3]
    );
}

#[test]
fn nested_block_comment_ends_at_outer_close() {
    assert_eq!(
        comment_lines("/* a /* b */ c */ let x = \"//\";\n"),
        vec![1]
    );
}

#[test]
fn slashes_in_string_are_not_comments() {
    assert!(comment_lines("let u = \"https://example.com\";\n").is_empty());
}

#[test]
fn escaped_quote_does_not_end_string() {
    assert!(comment_lines("let s = \"a \\\" // b\";\n").is_empty());
}

#[test]
fn slashes_in_raw_string_are_not_comments() {
    assert!(comment_lines("let s = r#\"a \" // b /* c\"#;\nlet t = r\"//\";\n").is_empty());
}

#[test]
fn slashes_in_byte_strings_are_not_comments() {
    assert!(comment_lines("let s = b\"//\";\nlet t = br#\"/*\"#;\n").is_empty());
}

#[test]
fn char_literals_are_not_comments() {
    assert!(
        comment_lines("let a = '/';\nlet b = '\"';\nlet c = '\\'';\nlet d = b'/';\n").is_empty()
    );
}

#[test]
fn lifetimes_do_not_start_char_literals() {
    assert_eq!(comment_lines("fn f<'a>(x: &'a str) {} // c\n"), vec![1]);
}

#[test]
fn division_is_not_a_comment() {
    assert!(comment_lines("let x = a / b;\n").is_empty());
}

#[test]
fn lines_after_multiline_string_are_counted() {
    assert_eq!(
        comment_lines("let s = \"a\nb\";\nlet r = r\"c\nd\";\n// e\n"),
        vec![5]
    );
}
