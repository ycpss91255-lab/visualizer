use std::path::Path;

const README: &str = include_str!("../../README.md");
const SECTION: &str = "## 程式說明（依模組）";
const RERUN_LOG_HEADING: &str = "### `rerun_log`";

fn module_section() -> &'static str {
    let start = README
        .find(SECTION)
        .unwrap_or_else(|| panic!("README has no {SECTION} section"));
    let body = &README[start + SECTION.len()..];
    let end = body.find("\n## ").unwrap_or(body.len());
    &body[..end]
}

fn subsection(heading: &str) -> &'static str {
    let section = module_section();
    let start = section
        .find(heading)
        .unwrap_or_else(|| panic!("README module section has no {heading} subsection"));
    let body = &section[start + heading.len()..];
    let end = body.find("\n#").unwrap_or(body.len());
    &body[..end]
}

fn is_fn_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn documented_fn_names() -> Vec<String> {
    module_section()
        .lines()
        .filter_map(|line| line.strip_prefix("- `"))
        .filter_map(|rest| rest.split('`').next())
        .map(|span| span.split('(').next().unwrap_or(span))
        .map(|span| span.rsplit("::").next().unwrap_or(span).to_string())
        .filter(|name| is_fn_name(name))
        .collect()
}

fn collect_sources(dir: &Path, out: &mut String) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push_str(&std::fs::read_to_string(&path).unwrap());
            out.push('\n');
        }
    }
}

fn defines_fn(src: &str, name: &str) -> bool {
    let needle = format!("fn {name}");
    src.match_indices(&needle).any(|(i, _)| {
        let before_ok = i == 0 || !src.as_bytes()[i - 1].is_ascii_alphanumeric();
        let after = src[i + needle.len()..].chars().next();
        before_ok && matches!(after, Some('(') | Some('<'))
    })
}

#[test]
fn readme_module_section_lists_functions() {
    assert!(
        !documented_fn_names().is_empty(),
        "README module section names no functions"
    );
}

#[test]
fn every_function_in_readme_module_section_exists_in_core() {
    let mut src = String::new();
    collect_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut src);
    let missing: Vec<String> = documented_fn_names()
        .into_iter()
        .filter(|name| !defines_fn(&src, name))
        .collect();
    assert!(
        missing.is_empty(),
        "README module section names functions not in core/src: {missing:?}"
    );
}

#[test]
fn readme_rerun_log_is_not_called_the_only_rerun_dependency() {
    let text = subsection(RERUN_LOG_HEADING);
    assert!(
        !text.contains("核心中唯一依賴"),
        "README rerun_log subsection still says it is the only part of core depending on rerun"
    );
}
