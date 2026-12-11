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
        || is_lint_directive(t)
        || is_pinned_action_version(line)
}

fn is_lint_directive(t: &str) -> bool {
    ["disable=", "enable=", "source=", "shell="]
        .iter()
        .any(|d| t.starts_with(&format!("# shellcheck {d}")))
        || ["ignore=", "shell="]
            .iter()
            .any(|d| t.starts_with(&format!("# hadolint {d}")))
}

fn is_pinned_action_version(line: &str) -> bool {
    let Some((code, tag)) = line.split_once(" # ") else {
        return false;
    };
    let Some((_, sha)) = code.trim_end().rsplit_once('@') else {
        return false;
    };
    sha.len() == 40
        && sha.chars().all(|c| c.is_ascii_hexdigit())
        && tag.trim().starts_with('v')
        && tag.trim()[1..].starts_with(|c: char| c.is_ascii_digit())
        && !tag.trim().contains(' ')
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
    matches!(
        ext,
        "toml" | "yaml" | "yml" | "sh" | "bash" | "bats" | "just"
    ) || name.to_ascii_lowercase().starts_with("justfile")
        || name == "Dockerfile"
        || name.ends_with(".Dockerfile")
}

fn repo_files(dir: &Path, root: &Path, keep: fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            if !matches!(
                name.to_str(),
                Some(".git" | ".base" | ".cargo-home" | ".claude" | "target" | "log")
            ) {
                repo_files(&path, root, keep, out);
            }
        } else if keep(&path) && path != root.join("compose.yaml") {
            out.push(path);
        }
    }
}

fn hash_comment_files(root: &Path, out: &mut Vec<PathBuf>) {
    repo_files(root, root, is_hash_comment_file, out);
}

fn is_xml_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "xml")
}

fn xml_comment_lines(src: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut inside = false;
    for (idx, line) in src.lines().enumerate() {
        let mut rest = line;
        let mut hit = inside;
        loop {
            if inside {
                match rest.find("-->") {
                    Some(end) => {
                        inside = false;
                        rest = &rest[end + 3..];
                    }
                    None => break,
                }
            } else {
                match rest.find("<!--") {
                    Some(start) => {
                        hit = true;
                        inside = true;
                        rest = &rest[start + 4..];
                    }
                    None => break,
                }
            }
        }
        if hit {
            found.push(idx + 1);
        }
    }
    found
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
    for sub in ["src", "tests", "examples", "../ros/src", "../ros/tests"] {
        rust_files(&root.join(sub), &mut files);
    }
    files.sort();
    assert!(
        !files.is_empty(),
        "no .rs files found under {}",
        root.display()
    );
    assert!(
        files.iter().any(|f| f.starts_with(root.join("../ros/src"))),
        "ros/ sources are not scanned"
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
        "script/local/justfile.local",
        "Cargo.toml",
        "core/Cargo.toml",
        "ros/Cargo.toml",
        "setup.toml",
        ".github/workflows/main.yaml",
        "Dockerfile",
        "config/visualizer.param.yaml",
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
fn xml_files_have_no_comments() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let root = root.canonicalize().unwrap_or(root);
    let mut files = Vec::new();
    repo_files(&root, &root, is_xml_file, &mut files);
    files.sort();
    for expected in ["launch/visualizer.launch.xml", "ros/package.xml"] {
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
        for line in xml_comment_lines(&src) {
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
fn xml_comment_reports_every_line() {
    assert_eq!(
        xml_comment_lines("<a>\n  <!-- x\n  y -->\n<b/> <!-- z -->\n</a>\n"),
        vec![2, 3, 4]
    );
}

#[test]
fn xml_without_comment_is_clean() {
    assert!(xml_comment_lines("<?xml version=\"1.0\"?>\n<a href=\"x--y\"/>\n").is_empty());
}

#[test]
fn lint_directives_are_allowed() {
    assert!(hash_comment_lines(
        "# shellcheck disable=SC2016\n# shellcheck source=a.sh\n# hadolint ignore=DL3006\nx\n"
    )
    .is_empty());
}

#[test]
fn prose_naming_a_linter_is_a_comment() {
    assert_eq!(
        hash_comment_lines("# hadolint tracks SHELL\n# shellcheck publishes x\n"),
        vec![1, 2]
    );
}

#[test]
fn version_after_sha_pinned_action_is_allowed() {
    assert!(hash_comment_lines(
        "      - uses: actions/checkout@0123456789abcdef0123456789abcdef01234567 # v4\n"
    )
    .is_empty());
}

#[test]
fn comment_after_tag_pinned_action_is_found() {
    assert_eq!(
        hash_comment_lines("      - uses: actions/checkout@v4 # v4\n"),
        vec![1]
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
