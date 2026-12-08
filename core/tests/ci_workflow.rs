//! CI workflow contract (API contract: "Cycle 12: CI gate"): `.github/workflows/ci.yaml` must trigger on
//! pull_request, merge_group and push to main, and have a job `gate` that runs `just test` and `just lint`
//! with a timeout. Plain-text parsing with std only (no YAML dependency): block-style YAML, keys by indentation.

use std::path::PathBuf;

fn workflow_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/ci.yaml")
}

fn workflow_text() -> String {
    let path = workflow_path();
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()))
}

// ---------- minimal indentation-based reader ----------

#[derive(Debug, Clone)]
struct Line {
    indent: usize,
    text: String,
}

/// Non-blank, non-comment lines with trailing ` #` comments removed.
fn lines(src: &str) -> Vec<Line> {
    src.lines()
        .filter_map(|raw| {
            let trimmed = raw.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let text = match trimmed.find(" #") {
                Some(pos) => &trimmed[..pos],
                None => trimmed,
            };
            Some(Line {
                indent: raw.len() - trimmed.len(),
                text: text.trim_end().to_string(),
            })
        })
        .collect()
}

fn unquote(s: &str) -> &str {
    s.trim().trim_matches('"').trim_matches('\'')
}

/// `key: value` -> (key, value); a list item `- x` is not a key.
fn split_key(text: &str) -> Option<(&str, &str)> {
    if text.starts_with("- ") || text == "-" {
        return None;
    }
    let (key, value) = text.split_once(':')?;
    Some((unquote(key), value.trim()))
}

/// The lines nested under `lines[at]` (strictly deeper indentation).
fn children(lines: &[Line], at: usize) -> &[Line] {
    let base = lines[at].indent;
    let end = lines[at + 1..]
        .iter()
        .position(|l| l.indent <= base)
        .map_or(lines.len(), |p| at + 1 + p);
    &lines[at + 1..end]
}

/// Direct keys of a block: (index in block, key, inline value).
fn keys(block: &[Line]) -> Vec<(usize, String, String)> {
    let Some(min) = block.iter().map(|l| l.indent).min() else {
        return vec![];
    };
    block
        .iter()
        .enumerate()
        .filter(|(_, l)| l.indent == min)
        .filter_map(|(i, l)| split_key(&l.text).map(|(k, v)| (i, k.to_string(), v.to_string())))
        .collect()
}

/// (inline value, nested block) of `key` among the direct keys of `block`.
fn get<'a>(block: &'a [Line], key: &str) -> Option<(String, &'a [Line])> {
    keys(block)
        .into_iter()
        .find(|(_, k, _)| k == key)
        .map(|(i, _, v)| (v, children(block, i)))
}

/// A YAML list given inline (`[a, b]`, `a`) or as `- a` items.
fn list(value: &str, block: &[Line]) -> Vec<String> {
    let value = value.trim();
    if !value.is_empty() {
        let inner = value.trim_start_matches('[').trim_end_matches(']');
        return inner
            .split(',')
            .map(unquote)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
    }
    block
        .iter()
        .filter_map(|l| l.text.strip_prefix("- "))
        .map(|s| unquote(s).to_string())
        .collect()
}

fn triggers(src: &[Line]) -> &[Line] {
    get(src, "on")
        .map(|(_, b)| b)
        .expect("workflow has a block-style `on:` section")
}

fn jobs(src: &[Line]) -> &[Line] {
    get(src, "jobs")
        .map(|(_, b)| b)
        .expect("workflow has a `jobs:` section")
}

fn gate(src: &[Line]) -> &[Line] {
    get(jobs(src), "gate")
        .map(|(_, b)| b)
        .expect("jobs has a `gate` job")
}

// ---------- self-test of the reader (independent of the real file) ----------

const SAMPLE: &str = r#"
name: ci
"on":
  pull_request:
  merge_group: {}
  push:
    branches: [main]
jobs:
  other:
    name: build # comment
  gate:
    name: gate
    runs-on: ubuntu-latest
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@v4
      - run: just test
"#;

#[test]
fn reader_finds_keys_blocks_and_lists() {
    let src = lines(SAMPLE);
    let on: Vec<String> = keys(triggers(&src))
        .into_iter()
        .map(|(_, k, _)| k)
        .collect();
    assert_eq!(on, ["pull_request", "merge_group", "push"]);
    let (value, block) = get(get(triggers(&src), "push").unwrap().1, "branches").unwrap();
    assert_eq!(list(&value, block), ["main"]);
    assert_eq!(list("", &lines("- main\n- dev")), ["main", "dev"]);
    let job_keys: Vec<String> = keys(jobs(&src)).into_iter().map(|(_, k, _)| k).collect();
    assert_eq!(job_keys, ["other", "gate"]);
    assert_eq!(
        get(jobs(&src), "other").unwrap().1.len(),
        1,
        "other job stops before gate"
    );
    assert_eq!(get(gate(&src), "timeout-minutes").unwrap().0, "30");
    assert_eq!(
        get(get(jobs(&src), "other").unwrap().1, "name").unwrap().0,
        "build"
    );
}

// ---------- the real workflow ----------

#[test]
fn workflow_file_exists() {
    assert!(
        workflow_path().is_file(),
        "{} missing",
        workflow_path().display()
    );
}

#[test]
fn triggers_on_pull_request_merge_group_and_push() {
    let src = lines(&workflow_text());
    let on: Vec<String> = keys(triggers(&src))
        .into_iter()
        .map(|(_, k, _)| k)
        .collect();
    for trigger in ["pull_request", "merge_group", "push"] {
        assert!(
            on.iter().any(|k| k == trigger),
            "`on:` lacks {trigger}: {on:?}"
        );
    }
}

#[test]
fn push_is_limited_to_main() {
    let src = lines(&workflow_text());
    let (_, push) = get(triggers(&src), "push").expect("on.push");
    let (value, block) = get(push, "branches").expect("on.push.branches");
    assert_eq!(
        list(&value, block),
        ["main"],
        "push must be limited to main"
    );
}

#[test]
fn has_a_gate_job_named_gate_on_ubuntu_latest() {
    let src = lines(&workflow_text());
    let gate = gate(&src);
    assert_eq!(
        get(gate, "name")
            .map(|(v, _)| unquote(&v).to_string())
            .as_deref(),
        Some("gate")
    );
    assert_eq!(
        get(gate, "runs-on")
            .map(|(v, _)| unquote(&v).to_string())
            .as_deref(),
        Some("ubuntu-latest")
    );
}

#[test]
fn gate_runs_just_test_and_just_lint() {
    let src = lines(&workflow_text());
    let gate = gate(&src);
    for command in ["just test", "just lint"] {
        assert!(
            gate.iter().any(|l| l.text.contains(command)),
            "gate does not run `{command}`"
        );
    }
}

#[test]
fn gate_has_a_positive_timeout() {
    let src = lines(&workflow_text());
    let (value, _) = get(gate(&src), "timeout-minutes").expect("gate.timeout-minutes");
    let minutes: u32 = value
        .parse()
        .unwrap_or_else(|_| panic!("timeout-minutes is not a number: {value}"));
    assert!(minutes > 0);
}

#[test]
fn no_other_job_is_named_gate() {
    let src = lines(&workflow_text());
    let jobs = jobs(&src);
    for (i, key, _) in keys(jobs) {
        if key == "gate" {
            continue;
        }
        let name = get(children(jobs, i), "name").map(|(v, _)| unquote(&v).to_string());
        assert_ne!(
            name.as_deref(),
            Some("gate"),
            "job `{key}` is also named gate"
        );
    }
}
