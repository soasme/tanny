//! The GitHub Action's script, scripts/action.sh, with this tanny and a
//! `gh` that records what it is asked.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/action.sh")
}

fn action(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let path = format!("{}:{}", dir.join("bin").display(), std::env::var("PATH").unwrap());
    Command::new("bash")
        .arg(script())
        .args(args)
        .current_dir(dir)
        .env("TANNY", env!("CARGO_BIN_EXE_tanny"))
        .env("PATH", path)
        .envs(env.iter().copied())
        .output()
        .unwrap()
}

/// A report of one PASS that checked `values` of `add.k`.
fn report(values: &[&str]) -> String {
    serde_json::json!({
        "schema_version": 1, "diagnostics": [], "unread": [],
        "verdicts": [{
            "file": "specs/counter.py", "model": "model", "verdict": "PASS", "kind": null, "name": null,
            "detail": "", "warnings": [], "trace": [],
            "checked": {"states": 10, "domains": {"add.k": values}, "bounded": false, "symmetry": []}
        }]
    })
    .to_string()
}

#[test]
fn the_comment_names_what_tanny_diff_names() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("base.json"), report(&["1", "2", "3"])).unwrap();
    std::fs::write(dir.path().join("head.json"), report(&["1"])).unwrap();
    let out = action(dir.path(), &["comment", "base.json", "head.json"], &[]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert_eq!(
        text,
        "<!-- tanny-diff -->\n**Tanny** checks less in this pull request than in its base:\n\n```text\n\
         specs/counter.py::model  add.k lost 2, 3\n```\n\n\
         Each is a model that passed in the base and is checked less now: no longer checked or passing, a domain with fewer \
         values, a new state constraint, symmetry or warning, lines of an action no reachable state runs, deadlock unchecked, \
         or a clause dropped, edited or narrowed. Where it is meant, say why in the pull request.\n"
    );
}

#[test]
fn the_comment_of_a_pull_request_that_checks_no_less_says_so() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("base.json"), report(&["1", "2"])).unwrap();
    std::fs::write(dir.path().join("head.json"), report(&["1", "2", "3"])).unwrap();
    let out = action(dir.path(), &["comment", "base.json", "head.json"], &[]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert_eq!(text, "<!-- tanny-diff -->\n**Tanny** checks no less in this pull request than in its base.\n");
}

#[test]
fn a_report_that_cannot_be_read_is_no_comment() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("base.json"), "").unwrap();
    std::fs::write(dir.path().join("head.json"), report(&["1"])).unwrap();
    let out = action(dir.path(), &["comment", "base.json", "head.json"], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

const SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, State, spec


@spec()
@dataclass
class Counter:
    n: State[int] = 0

    def add(self, k: int) -> Annotated[None, Action()]:
        if self.n + k > 9:
            raise ValueError("full")
        self.n += k


model = Model(Counter, domains={int: range(1, 4)}, check_deadlock=False)
"#;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// A repository whose base commit checks `add.k` in 1..3 and whose head in
/// 1..1, and a `gh` that logs each call, and lists the comment `posted`.
fn pull_request(posted: Option<&str>) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::create_dir_all(d.join("specs")).unwrap();
    std::fs::create_dir_all(d.join("bin")).unwrap();
    std::fs::write(d.join(".gitignore"), "bin/\ngh.log\n").unwrap();
    std::fs::write(d.join("specs/counter.py"), SPEC).unwrap();
    git(d, &["init", "-q"]);
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "base"]);
    let base = git(d, &["rev-parse", "HEAD"]);
    std::fs::write(d.join("specs/counter.py"), SPEC.replace("range(1, 4)", "range(1, 2)")).unwrap();
    git(d, &["commit", "-qam", "head"]);
    let list = posted.map(|id| format!("echo {id}")).unwrap_or_default();
    let gh = format!(
        "#!/bin/sh\necho \"gh $*\" >> gh.log\nfor a in \"$@\"; do case \"$a\" in body=@*) cat \"${{a#body=@}}\" >> gh.log;; esac; done\n\
         case \"$*\" in *--jq*) {list};; *\"-X PATCH\"*) [ -z \"$GH_FAIL$GH_FAIL_PATCH\" ] || exit 1;; *-X*) [ -z \"$GH_FAIL\" ] || exit 1;; esac\n"
    );
    std::fs::write(d.join("bin/gh"), gh).unwrap();
    Command::new("chmod").arg("+x").arg(d.join("bin/gh")).status().unwrap();
    (dir, base)
}

fn env<'a>(base: &'a str, fail: &'a str) -> [(&'a str, &'a str); 5] {
    [("BASE_SHA", base), ("PR_NUMBER", "7"), ("GITHUB_REPOSITORY", "o/r"), ("INPUT_PATHS", "specs"), ("INPUT_FAIL_ON_DIFF", fail)]
}

#[test]
fn a_pull_request_that_checks_less_is_commented_on() {
    let (dir, base) = pull_request(None);
    let out = action(dir.path(), &["diff"], &env(&base, "false"));
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let log = std::fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert!(log.contains("gh api -X POST repos/o/r/issues/7/comments -F body=@"), "{log}");
    assert!(log.contains("specs/counter.py::model  add.k lost 2, 3"), "{log}");
    // the base's worktree is gone
    assert!(!git(dir.path(), &["worktree", "list"]).contains('\n'));
}

#[test]
fn a_comment_posted_before_is_updated_and_the_step_fails_where_asked() {
    let (dir, base) = pull_request(Some("42"));
    let out = action(dir.path(), &["diff"], &env(&base, "true"));
    assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
    let log = std::fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert!(log.contains("gh api -X PATCH repos/o/r/issues/comments/42 -F body=@"), "{log}");
    assert!(!log.contains("POST"), "{log}");
}

#[test]
fn a_pull_request_that_checks_no_less_is_not_commented_on() {
    let (dir, _) = pull_request(None);
    let head = git(dir.path(), &["rev-parse", "HEAD"]);
    let out = action(dir.path(), &["diff"], &env(&head, "true"));
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let log = std::fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert!(!log.contains("POST") && !log.contains("PATCH"), "{log}");
}

#[test]
fn check_exits_as_tanny_check() {
    let (dir, _) = pull_request(None);
    let out = action(dir.path(), &["check"], &[("INPUT_PATHS", "specs"), ("INPUT_ARGS", "--quiet")]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    std::fs::write(dir.path().join("specs/counter.py"), SPEC.replace("self.n += k", "self.n += k / 1")).unwrap();
    let out = action(dir.path(), &["check"], &[("INPUT_PATHS", "specs")]);
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn a_token_that_cannot_comment_is_a_warning() {
    let (dir, base) = pull_request(None);
    let mut env = env(&base, "false").to_vec();
    env.push(("GH_FAIL", "1"));
    let out = action(dir.path(), &["diff"], &env);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("::warning::tanny could not comment on the pull request"), "{text}");
}

#[test]
fn a_marked_comment_that_cannot_be_updated_does_not_keep_one_from_being_posted() {
    // as a comment another user posted with the marker
    let (dir, base) = pull_request(Some("42"));
    let mut env = env(&base, "false").to_vec();
    env.push(("GH_FAIL_PATCH", "1"));
    let out = action(dir.path(), &["diff"], &env);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    let log = std::fs::read_to_string(dir.path().join("gh.log")).unwrap();
    assert!(log.contains("gh api -X PATCH repos/o/r/issues/comments/42"), "{log}");
    assert!(log.contains("gh api -X POST repos/o/r/issues/7/comments -F body=@"), "{log}");
}

#[test]
fn backticks_in_what_is_named_stay_in_the_comment_s_block() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::create_dir_all(d.join("bin")).unwrap();
    // a tanny whose diff names a path that holds a fence
    std::fs::write(
        d.join("bin/tanny"),
        "#!/bin/sh\necho 'a```b.py::model  add.k lost 2'\necho 'c````d.py::model  no longer checked'\nexit 1\n",
    )
    .unwrap();
    Command::new("chmod").arg("+x").arg(d.join("bin/tanny")).status().unwrap();
    let fake = d.join("bin/tanny");
    let out = action(d, &["comment", "base.json", "head.json"], &[("TANNY", fake.to_str().unwrap())]);
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let open = lines.iter().position(|l| l.ends_with("text")).unwrap();
    assert_eq!(lines[open], "`````text", "{text}");
    assert_eq!(lines[open + 3], "`````", "{text}");
}
