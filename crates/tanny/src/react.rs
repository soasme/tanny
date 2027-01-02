//! `tanny check --plain` of a TSX component: the button it returns, and
//! what one click commits, as React.tla (`../react`) says, which Manyan runs.

use std::collections::BTreeSet;
use std::path::Path;

use manyan::Options;
use serde::Deserialize;

use crate::check::{CheckReport, Checked, Search, Step, Verdict};

/// The reader of a component, which node runs.
const READER: &str = include_str!("react_button.mjs");

/// React.tla's modules, copies of `tests/react-tla/modules` at the release
/// `VERSIONS` come from, which a test holds equal.
const MODULES: [(&str, &str); 5] = [
    ("React", include_str!("../react/React.tla")),
    ("ReactCommit", include_str!("../react/ReactCommit.tla")),
    ("ReactElements", include_str!("../react/ReactElements.tla")),
    ("ReactQueue", include_str!("../react/ReactQueue.tla")),
    ("ReactRender", include_str!("../react/ReactRender.tla")),
];

/// The React releases that React.tla is tested against, each with its major.
const VERSIONS: [(&str, u32); 2] = [("18.3.1", 18), ("19.3.1", 19)];

#[derive(Deserialize)]
struct Read {
    errors: Vec<Error>,
    imported: Option<u32>,
    components: Vec<Component>,
}

#[derive(Deserialize)]
struct Error {
    line: u32,
    message: String,
}

#[derive(Deserialize)]
struct Component {
    name: String,
    refusal: Option<Refusal>,
    state: Option<State>,
    handler: Option<Handler>,
}

#[derive(Deserialize)]
struct Refusal {
    line: u32,
    message: String,
}

#[derive(Deserialize)]
struct State {
    name: String,
    initial: i64,
}

#[derive(Deserialize)]
struct Handler {
    line: u32,
    updates: Vec<Call>,
}

/// A call of the setter: with a value of the render, or with an updater.
#[derive(Deserialize)]
struct Call {
    line: u32,
    text: String,
    set: Option<Expr>,
    update: Option<Expr>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Expr {
    Int { int: i64 },
    Var { var: String },
    Op { op: String, left: Box<Expr>, right: Box<Expr> },
}

impl Expr {
    /// As TLA⁺, with `value` for the updater's argument, `ctx.state.value` for the state.
    fn tla(&self) -> String {
        match self {
            Expr::Int { int } => format!("({int})"),
            Expr::Var { var } if var == "state" => "ctx.state.value".into(),
            Expr::Var { .. } => "value".into(),
            Expr::Op { op, left, right } => format!("({} {op} {})", left.tla(), right.tla()),
        }
    }
}

/// Whether the file is a TSX module that imports React.
pub(crate) fn is_component(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "tsx")
        && std::fs::read_to_string(path).is_ok_and(|t| ["from \"react\"", "from 'react'"].iter().any(|i| t.contains(i)))
}

/// The version of React that `path` imports: the installed package's.
fn installed(path: &Path) -> Result<String, String> {
    let start = std::path::absolute(path).map_err(|e| e.to_string())?;
    let package = start.ancestors().skip(1).map(|d| d.join("node_modules/react/package.json")).find(|p| p.is_file());
    let package = package.ok_or("unresolved-import react is not installed: no node_modules/react above the file")?;
    let text = std::fs::read_to_string(&package).map_err(|e| format!("unresolved-import {}: {e}", package.display()))?;
    let version = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|p| p["version"].as_str().map(str::to_string));
    version.ok_or_else(|| format!("unresolved-import {} has no version", package.display()))
}

/// The module and configuration of the click of a component.
fn model(component: &Component, major: u32) -> (String, String) {
    let state = component.state.as_ref().expect("a component that is read");
    let calls = &component.handler.as_ref().expect("a component that is read").updates;
    let mut updaters = String::new();
    let updates: Vec<String> = calls
        .iter()
        .enumerate()
        .map(|(i, c)| match (&c.set, &c.update) {
            (Some(e), _) => format!("Set(ctx.self, \"value\", {})", e.tla()),
            (_, Some(e)) => {
                updaters.push_str(&format!("      [] fn = \"u{i}\" -> {}\n", e.tla()));
                format!("Update(ctx.self, \"value\", \"u{i}\", 0)")
            }
            _ => unreachable!("a call sets or updates"),
        })
        .collect();
    let name = &component.name;
    let main = format!(
        r#"---- MODULE Main ----
EXTENDS React, TLC

App == Element("{name}", NoProps)
World == [clicked |-> FALSE]

View(type, props, state, w) == Output(<<>>, <<>>, IF w.clicked THEN {{}} ELSE {{"click"}})

Hooks(type, props) == [value |-> {initial}]

Act(type, action, ctx, w) == Result([w EXCEPT !.clicked = TRUE], <<{updates}>>, <<>>)

Updaters(fn, value, arg) ==
    CASE FALSE -> value
{updaters}      [] OTHER -> value

Committed ==
    (Quiescent /\ world.clicked) =>
        Print(<<"committed", StateOf(CHOOSE p \in Instances("{name}") : TRUE).value>>, TRUE)
====
"#,
        initial = state.initial,
        updates = updates.join(", "),
    );
    let cfg = format!(
        "SPECIFICATION Spec\nINVARIANT Committed\nCHECK_DEADLOCK FALSE\nCONSTANTS\n  ReactMajor = {major}\n  StrictMode = FALSE\n  Trace = FALSE\n  \
         RootElement <- App\n  InitialWorld <- World\n  Render <- View\n  InitState <- Hooks\n  Do <- Act\n  Apply <- Updaters\n  Env <- NoEnv\n"
    );
    (main, cfg)
}

/// The counts one click commits, and the states Manyan searched.
fn committed(component: &Component, major: u32, options: &Options) -> Result<(i64, u64), String> {
    let (main, cfg) = model(component, major);
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).map_err(|e| e.to_string());
    for (name, text) in MODULES {
        write(&format!("{name}.tla"), text)?;
    }
    write("Main.tla", &main)?;
    write("Main.cfg", &cfg)?;
    let o = manyan::check(&dir.path().join("Main"), options).map_err(|e| e.to_string())?;
    let counts: BTreeSet<i64> =
        o.output.lines().filter_map(|l| l.strip_prefix("<<\"committed\", ")?.split_once(">>")?.0.parse().ok()).collect();
    let counts: Vec<i64> = counts.into_iter().collect();
    match (o.status, &counts[..]) {
        (manyan::Status::Ok, &[n]) => Ok((n, o.distinct.unwrap_or(0))),
        _ => Err(format!("manyan did not commit one count of a click: {}", o.error.unwrap_or(o.output))),
    }
}

/// What the reading of a component shows, as `--inferred` does.
fn reads(file: &str, c: &Component, version: &str) -> String {
    let (state, handler) = (c.state.as_ref().expect("read"), c.handler.as_ref().expect("read"));
    let mut text = format!(
        "{file}::{} reads\n  react {version}\n  state {} = {}\n  event click at line {}\n",
        c.name, state.name, state.initial, handler.line
    );
    for call in &handler.updates {
        let how = if call.update.is_some() { "an update applied to the queue" } else { "a value of the render" };
        text.push_str(&format!("    update line {}: {}, {how}\n", call.line, call.text));
    }
    text
}

/// A verdict for each component of the file at `path`.
pub(crate) fn check(path: &Path, models: &[String], search: &Search, report: &mut CheckReport, each: &mut impl FnMut(&Verdict)) {
    let file = path.display().to_string();
    let read = crate::ir::node(READER, path, &[]).and_then(|t| serde_json::from_str::<Read>(&t).map_err(|e| format!("internal {e}")));
    let read = match read {
        Ok(read) => read,
        Err(e) => return report.unread.push(format!("{file}: {e}")),
    };
    report.unread.extend(read.errors.iter().map(|e| format!("{file}:{}: syntax-error {}", e.line, e.message)));
    if read.components.is_empty() && read.errors.is_empty() {
        report.unread.push(format!("{file}: no-component the file has no function component that returns JSX"));
    }
    let version = installed(path);
    for c in read.components.iter().filter(|c| models.is_empty() || models.contains(&c.name)) {
        let mut v = Verdict::new(file.clone(), c.name.clone());
        if let Some(r) = &c.refusal {
            (v.kind, v.detail) = (Some("unsupported".into()), format!("{file}:{}: {}", r.line, r.message));
        } else {
            let options = Options { workers: search.workers, ..search.options.clone() };
            judge(&mut v, c, &read, &version, &options, search.inferred);
        }
        each(&v);
        report.verdicts.push(v);
    }
}

fn judge(v: &mut Verdict, c: &Component, read: &Read, version: &Result<String, String>, options: &Options, inferred: bool) {
    let file = v.file.clone();
    let at = read.imported.unwrap_or(1);
    let version = match version {
        Ok(version) => version,
        Err(e) => {
            let (code, detail) = e.split_once(' ').expect("a code and a detail");
            (v.kind, v.detail) = (Some(code.into()), format!("{file}:{at}: {detail}"));
            return;
        }
    };
    let Some(&(_, major)) = VERSIONS.iter().find(|(v, _)| v == version) else {
        let modelled: Vec<&str> = VERSIONS.iter().map(|(v, _)| *v).collect();
        v.kind = Some("unsupported-react".into());
        v.detail = format!("{file}:{at}: react {version} is not modelled: React.tla is tested against {}", modelled.join(" and "));
        return;
    };
    let (state, handler) = (c.state.as_ref().expect("read"), c.handler.as_ref().expect("read"));
    if inferred {
        v.inferred = reads(&file, c, version);
    }
    match committed(c, major, options) {
        Ok((count, states)) => {
            v.verdict = "PASS";
            v.detail = format!("react {version}; {states} states; click commits {} = {count}", state.name);
            let step = |action: Option<&str>, n: i64, at: Option<String>| Step {
                action: action.map(str::to_string),
                args: Default::default(),
                state: [(state.name.clone(), n.into())].into_iter().collect(),
                at,
            };
            v.set_steps(vec![step(None, state.initial, None), step(Some("click"), count, Some(format!("{file}:{}", handler.line)))]);
            v.checked = Some(Checked {
                states,
                domains: Default::default(),
                bounded: false,
                symmetry: Vec::new(),
                unreached: Vec::new(),
                trusted: Vec::new(),
                check_deadlock: Some(false),
                clauses: None,
                digests: crate::clauses::DIGESTS,
                constants: Default::default(),
            });
        }
        Err(e) => (v.kind, v.detail) = (Some("internal".into()), e),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn the_modules_are_the_pinned_react_tla_s() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/react-tla/modules");
        for (name, text) in super::MODULES {
            let pinned = std::fs::read_to_string(source.join(format!("{name}.tla"))).expect("the react-tla submodule");
            assert!(pinned == text, "crates/tanny/react/{name}.tla differs from the pinned React.tla's: copy it over");
        }
        assert_eq!(std::fs::read_dir(&source).unwrap().count(), super::MODULES.len(), "the modules are the pinned React.tla's");
    }

    #[test]
    fn the_versions_are_the_pinned_react_tla_s() {
        let text =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/react-tla/tests/conformance/versions.json"))
                .unwrap();
        let pinned: serde_json::Value = serde_json::from_str(&text).unwrap();
        let ours: Vec<&str> = super::VERSIONS.iter().map(|(v, _)| *v).collect();
        assert_eq!(pinned["react"], serde_json::json!(ours));
    }
}
