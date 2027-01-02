//! `tanny check` of Blood code. The Blood compiler reads the program, not
//! tanny: `blood map` and `blood show` give its signatures and types, and
//! `blood build --emit ir` gives the LLVM IR of the function bodies as the
//! compiler lowers them, with its overflow checks and traps. This module writes
//! the Temporal IR document of what they say, and the rest is the pipeline of
//! any IR document.
//!
//! What it does not read it refuses by name: collections, strings, `fails`,
//! effects (`needs`, `provide`) and the concurrency of `fork`, `Mutex` and
//! channels. The functions of a state with atomics are two tasks that
//! interleave at each atomic operation; any other function runs to its end as
//! one step, so a race inside one would be missed: no verdict is better than
//! a `PASS` that holds only for callers one at a time.
//!
//! The state is the struct `S` that the public functions take as `mut s: S`
//! first, its fields with their defaults the initial state; each of those
//! functions is an action. Blood has no mutable globals, so this is where its
//! programs keep state. Calls between functions are inlined.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value as Json, json};

mod ir;
mod lower;

use ir::*;
use lower::*;

/// What keeps the reader from a construct: a code, and what to say of it.
struct Refusal {
    code: &'static str,
    message: String,
    file: String,
    line: usize,
}

type Result<T> = std::result::Result<T, Refusal>;

fn refuse<T>(code: &'static str, message: impl Into<String>) -> Result<T> {
    Err(Refusal { code, message: message.into(), file: String::new(), line: 1 })
}

const CONCURRENCY: &str = "Blood's concurrency (tasks, `fork`, `scope`, channels, `Mutex`, `Shared`) is not read yet: \
tanny reads the atomics of a state, and runs a function that has none to its end as one step, so it would miss a race inside it";
const EFFECTS: &str = "Blood's effects (`needs`, `provide`, `std.sys`) are not read yet: tanny does not model a service";

fn unsupported<T>(what: impl std::fmt::Display) -> Result<T> {
    refuse("unsupported", what.to_string())
}

/// The package a path is in: a directory with a `package.blood`, or a `.blood` file below one.
pub(crate) fn package_root(path: &Path) -> Option<PathBuf> {
    let start = std::path::absolute(path).ok()?;
    let mut dirs = start.ancestors().skip(usize::from(!path.is_dir()));
    let root = dirs.find(|d| d.join("package.blood").is_file())?;
    // the path as given, so that a report names the file as its user wrote it
    let up = start.ancestors().position(|d| d == root)?;
    let mut given = path.to_path_buf();
    for _ in 0..up {
        given = given.parent().map(Path::to_path_buf).unwrap_or_default();
    }
    Some(if given.as_os_str().is_empty() { PathBuf::from(".") } else { given })
}

/// Whether a path is Blood code: a `.blood` file, or a directory that is a package.
pub(crate) fn is_blood(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "blood") || path.join("package.blood").is_file()
}

/// The Blood packages under a directory, each once; hidden directories are not read.
pub(crate) fn packages(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("package.blood").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() && !name.starts_with('.') && name != "node_modules" && name != "target" {
            packages(&p, out);
        }
    }
}

/// The Temporal IR document of the package at `path`, or what keeps tanny from reading it.
pub(crate) fn document(path: &Path) -> std::result::Result<String, String> {
    let Some(root) = package_root(path) else {
        return Err(format!("syntax-error {} is in no Blood package: a package.blood is above it", path.display()));
    };
    // the IR and the printed types of another release may mean something else: tanny reads one
    let version = run(&root, &["--version"])?;
    if !version.starts_with(&format!("blood {RELEASE} ")) {
        return Err(format!("no-front-end tanny reads Blood release {RELEASE}, and `{} --version` says {}", compiler(), version.trim()));
    }
    let reader = Reader::new(&root)?;
    match reader.read() {
        Ok(doc) => Ok(doc.to_string()),
        Err(r) => Ok(refused(&reader, &r).to_string()),
    }
}

/// A document of one model that the reader refuses, as its diagnostic.
fn refused(reader: &Reader, r: &Refusal) -> Json {
    let file = if r.file.is_empty() { reader.display("package.blood") } else { r.file.clone() };
    json!({
        "temporal_ir": 0, "language": "blood", "files": [file],
        "specs": [], "functions": [],
        "models": [{
            "name": reader.package, "at": [0, 1, 0], "spec": null, "contract": null, "constants": [], "domains": [],
            "actions": [], "invariants": [], "properties": [], "symmetry": [], "state_constraint": null,
            "action_constraint": null, "check_deadlock": false, "diagnostics": [0]
        }],
        "diagnostics": [{"code": r.code, "severity": "error", "at": [0, r.line, 0], "message": r.message}]
    })
}

// ---- the compiler

fn compiler() -> String {
    std::env::var("TANNY_BLOOD").unwrap_or_else(|_| "blood".into())
}

fn run(dir: &Path, args: &[&str]) -> std::result::Result<String, String> {
    let out = Command::new(compiler()).args(args).current_dir(dir).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "no-front-end tanny reads Blood with its compiler, and finds none: install it from blood-lang.org, or name its command in TANNY_BLOOD"
                .to_string()
        } else {
            format!("no-front-end {}: {e}", compiler())
        }
    })?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        Ok(text)
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let said = if err.trim().is_empty() { text } else { err.into_owned() };
        Err(format!("compile-error blood {} failed: {}", args.join(" "), said.trim()))
    }
}

/// A `blood --json` answer.
fn ask(dir: &Path, args: &[&str]) -> std::result::Result<Json, String> {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    let text = run(dir, &all)?;
    // the last line is the answer: a build may print progress before it
    let line = text.lines().rev().find(|l| l.starts_with('{') || l.starts_with('[')).unwrap_or("");
    serde_json::from_str(line).map_err(|e| format!("internal blood {} wrote no JSON: {e}", args.join(" ")))
}

// ---- signatures and types

#[derive(Clone, Debug)]
struct Param {
    name: String,
    ty: String,
    is_mut: bool,
}

#[derive(Clone, Debug)]
struct Sig {
    /// `ns.name`
    name: String,
    file: String,
    public: bool,
    params: Vec<Param>,
    ret: Option<String>,
    /// `needs` or `fails`, as written
    clause: Option<&'static str>,
    /// whether it `needs` tasks
    tasks: bool,
    generic: bool,
}

impl Sig {
    fn namespace(&self) -> &str {
        self.name.rsplit_once('.').map_or("", |(ns, _)| ns)
    }

    fn short(&self) -> &str {
        self.name.rsplit_once('.').map_or(&self.name, |(_, n)| n)
    }
}

/// Splits at the commas outside brackets.
fn top_level(text: &str) -> Vec<&str> {
    let (mut depth, mut start, mut out) = (0i32, 0, Vec::new());
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if !text[start..].trim().is_empty() {
        out.push(text[start..].trim());
    }
    out
}

/// `pub fn ns.f(mut s: S, n: u64) -> u8 fails { E }`, as `blood map --sig` prints it.
fn parse_sig(sig: &str, file: &str) -> Option<Sig> {
    let (public, rest) = match sig.strip_prefix("pub ") {
        Some(r) => (true, r),
        None => (false, sig),
    };
    let rest = rest.strip_prefix("fn ")?;
    let open = rest.find('(')?;
    let mut depth = 0;
    let mut close = None;
    for (i, c) in rest.char_indices().skip(open) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let name = &rest[..open];
    let params = top_level(&rest[open + 1..close])
        .into_iter()
        .filter_map(|p| {
            let (head, ty) = p.split_once(':')?;
            let head = head.trim();
            let (is_mut, name) = match head.strip_prefix("mut ") {
                Some(n) => (true, n.trim()),
                None => (false, head.strip_prefix("move ").unwrap_or(head)),
            };
            Some(Param { name: name.to_string(), ty: ty.trim().to_string(), is_mut })
        })
        .collect();
    let after = rest[close + 1..].trim();
    let clause_at = |w: &str| after.find(w);
    let cut = [" needs", " fails", " requires", " ensures"].iter().filter_map(|w| clause_at(w)).min().unwrap_or(after.len());
    let ret = after[..cut].trim().strip_prefix("->").map(|t| t.trim().to_string());
    let clause = if after.contains("needs {") {
        Some("needs")
    } else if after.contains("fails {") {
        Some("fails")
    } else {
        None
    };
    Some(Sig {
        name: name.to_string(),
        file: file.to_string(),
        public,
        params,
        ret,
        clause,
        tasks: after.contains("Tasks"),
        generic: name.contains('<'),
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Scalar {
    Bool,
    Uint(u32),
}

impl Scalar {
    fn of(ty: &str) -> Option<Scalar> {
        match ty {
            "bool" => Some(Scalar::Bool),
            "u8" => Some(Scalar::Uint(8)),
            "u16" => Some(Scalar::Uint(16)),
            "u32" => Some(Scalar::Uint(32)),
            "u64" => Some(Scalar::Uint(64)),
            _ => None,
        }
    }

    /// The bytes it takes in memory.
    fn size(self) -> i64 {
        match self {
            Scalar::Bool => 1,
            Scalar::Uint(b) => i64::from(b) / 8,
        }
    }
}

/// A parameter of an action, its type, and the values the checker calls it with.
struct Domain {
    param: Param,
    ty: Json,
    values: Vec<Json>,
}

/// The model of the functions of a state with atomics, as tasks.
struct Tasks {
    variables: Vec<Json>,
    init: Vec<Json>,
    actions: Vec<Json>,
    domains: Vec<Json>,
}

struct Field {
    name: String,
    kind: Scalar,
    ty: String,
    /// whether it is an `Atomic`, which tasks share
    atomic: bool,
    /// the variants of an enum, in the order of their tags
    variants: Option<Vec<String>>,
    offset: i64,
    /// the expression of its default
    init: Json,
}

/// Whether a variable is a local of a task, which a trace leaves out: `t1_i0_r_5`, `t1_a_reserve_n`.
pub(crate) fn internal(name: &str) -> bool {
    let rest = name.strip_prefix('t').unwrap_or("").trim_start_matches(|c: char| c.is_ascii_digit());
    name.len() > 1
        && name.as_bytes()[1].is_ascii_digit()
        && (rest.starts_with("_a_")
            || rest.starts_with("_i") && rest[2..].starts_with(|c: char| c.is_ascii_digit())
            || rest.starts_with("_phi_"))
}

/// The release of the Blood compiler that tanny reads.
const RELEASE: &str = "0.0.26";

/// How many tasks share a state with atomics.
const TASKS: usize = 2;

// ---- the reader

struct Reader {
    root: PathBuf,
    /// how a report names a path below the package
    shown: PathBuf,
    package: String,
}

impl Reader {
    fn new(root: &Path) -> std::result::Result<Reader, String> {
        let manifest = std::fs::read_to_string(root.join("package.blood")).map_err(|e| format!("syntax-error {}: {e}", root.display()))?;
        let package = manifest
            .lines()
            .find_map(|l| l.trim().strip_prefix("name:"))
            .and_then(|v| v.split('"').nth(1))
            .ok_or_else(|| format!("syntax-error {}/package.blood names no package", root.display()))?
            .to_string();
        Ok(Reader { root: root.to_path_buf(), shown: root.to_path_buf(), package })
    }

    fn display(&self, file: &str) -> String {
        let p = self.shown.join(file);
        p.strip_prefix(".").map(Path::to_path_buf).unwrap_or(p).display().to_string()
    }

    fn read(&self) -> Result<Json> {
        let sigs = self.signatures()?;
        let source = Source::new(&self.root, &sigs);
        let (state_name, candidates) = self.candidates(&sigs)?;
        let state_sig = sigs.iter().find(|s| s.name == state_name).unwrap_or(&candidates[0]);
        let state_path = state_sig.file.clone();
        let mut fields = self.fields(&state_name, &state_path, &source)?;
        // where the state has atomics, its functions are tasks that share it
        let tasks = fields.iter().any(|f| f.atomic);
        let actions = self.select(candidates, tasks, &source)?;
        let mut params: Vec<Vec<Domain>> = Vec::new();
        for a in &actions {
            let mut list = Vec::new();
            for p in a.params.iter().skip(1) {
                let (ty, values) = self.domain(a, p, &source)?;
                list.push(Domain { param: p.clone(), ty, values });
            }
            params.push(list);
        }
        let mut files: Vec<String> = Vec::new();
        let mut file = |f: &str| -> usize {
            let shown = self.display(f);
            files.iter().position(|x| *x == shown).unwrap_or_else(|| {
                files.push(shown);
                files.len() - 1
            })
        };
        let state_file = file(&state_path);
        let field_line = source.line_of(&state_path, &format!("struct {}", state_name.rsplit('.').next().unwrap_or("")));
        let mut variables: Vec<Json> = fields
            .iter()
            .map(
                |f| json!({"name": f.name, "type": type_of(&f.ty, f.variants.as_deref()), "wheres": [], "at": [state_file, field_line, 0]}),
            )
            .collect();
        let mut init: Vec<Json> = fields.iter().map(|f| op("eq", vec![json!({"k": "var", "name": f.name}), f.init.clone()])).collect();
        let at = |a: &Sig, file: usize| [file, source.line_of(&a.file, &format!("fn {}(", a.short())), 0];
        let mut action_docs = Vec::new();
        let mut domains = Vec::new();
        if tasks {
            let first = file(&actions[0].file);
            let built = self
                .lower(&sigs, &state_name, &actions, &mut fields, |l| self.tasks(l, &actions, &params, [first, 1, 0]))
                .map_err(|r| self.explained(r, &sigs, &source))?;
            variables.extend(built.variables);
            init.extend(built.init);
            action_docs = built.actions;
            domains = built.domains;
        } else {
            let lowered = self
                .lower(&sigs, &state_name, &actions, &mut fields, |l| actions.iter().map(|a| l.action(a)).collect::<Result<Vec<_>>>())
                .map_err(|r| self.explained(r, &sigs, &source))?;
            for ((a, list), body) in actions.iter().zip(&params).zip(lowered) {
                for d in list {
                    domains.push(json!([format!("{}.{}.{}", self.package, action_name(a), d.param.name), d.values]));
                }
                let returns = match &a.ret {
                    None => json!({"t": "none", "name": "()"}),
                    Some(t) => type_of(t, None),
                };
                action_docs.push(json!({
                    "name": action_name(a),
                    "params": list.iter().map(|d| json!({"name": d.param.name, "type": d.ty, "wheres": []})).collect::<Vec<_>>(),
                    "returns": returns, "return_wheres": [], "requires": [], "pred": null, "ensures": [],
                    "frame": body.frame, "body": body.stmts, "at": at(a, file(&a.file))
                }));
            }
        }
        let init_expr = init.into_iter().reduce(|a, b| op("and", vec![a, b])).unwrap_or_else(|| lit(json!(true)));
        let names: Vec<&str> = action_docs.iter().filter_map(|a| a["name"].as_str()).collect();
        Ok(json!({
            "temporal_ir": 0, "language": "blood", "files": files,
            "specs": [{
                "name": self.package, "qualname": self.package, "at": [state_file, 1, 0],
                "constants": [], "variables": variables,
                "init": [{"expr": init_expr, "at": [state_file, field_line, 0]}],
                "clauses": [], "operators": [], "actions": action_docs, "refinements": []
            }],
            "functions": [],
            "models": [{
                "name": self.package, "at": [state_file, 1, 0], "spec": self.package, "contract": null, "constants": [],
                "domains": domains, "actions": names, "invariants": [], "properties": [], "symmetry": [],
                "state_constraint": null, "action_constraint": null, "check_deadlock": false, "diagnostics": []
            }],
            "diagnostics": []
        }))
    }

    /// The functions of a state with atomics as `TASKS` tasks. Each task is idle, or in a call, at a block
    /// of its machine, with the locals of its instructions as variables; `start_f_t` calls `f` in task `t`,
    /// and `step_t` runs it to the end of its next atomic operation. The tasks interleave there, and
    /// only there: what a task does between two atomic operations, no other task can see.
    fn tasks(&self, l: &mut Lowering<'_>, actions: &[Sig], params: &[Vec<Domain>], at: [usize; 3]) -> Result<Tasks> {
        let mut out = Tasks { variables: Vec::new(), init: Vec::new(), actions: Vec::new(), domains: Vec::new() };
        for t in 1..=TASKS {
            let prefix = format!("t{t}_");
            let arg = |a: &Sig, p: &Param| json!({"k": "var", "name": format!("{prefix}a_{}_{}", a.short(), p.name)});
            let (entries, mut blocks) = l.task(actions, &arg)?;
            let mut names = BTreeSet::new();
            blocks.iter().for_each(|b| b.iter().for_each(|s| locals(s, &mut names)));
            let all: Vec<String> = names.iter().cloned().collect();
            for b in &mut blocks {
                *b = to_vars(Json::Array(std::mem::take(b)), &prefix, &all, &l.bools).as_array().cloned().unwrap_or_default();
            }
            for n in &names {
                let is_bool = l.bools.contains(n);
                out.variables.push(json!({"name": format!("{prefix}{n}"), "type": if is_bool { json!({"t": "bool"}) } else { json!({"t": "int", "name": "i64"}) }, "wheres": [], "at": at}));
                out.init.push(op(
                    "eq",
                    vec![json!({"k": "var", "name": format!("{prefix}{n}")}), lit(json!(if is_bool { json!(false) } else { json!(0) }))],
                ));
            }
            let pc = json!({"k": "var", "name": format!("{prefix}pc")});
            let mut chain: Vec<Json> = Vec::new();
            for (id, b) in blocks.into_iter().enumerate().rev() {
                chain = vec![json!({"k": "if", "cond": op("eq", vec![pc.clone(), lit(json!(id))]), "then": b, "else": chain})];
            }
            let step = vec![json!({"k": "while", "cond": lit(json!(true)), "body": chain, "at": at})];
            for ((a, list), entry) in actions.iter().zip(params).zip(entries) {
                let mut body = Vec::new();
                for d in list {
                    let name = format!("{prefix}a_{}_{}", a.short(), d.param.name);
                    let zero = match d.ty["t"].as_str() {
                        Some("bool") => lit(json!(false)),
                        Some("variants") => variant(d.ty["cases"][0]["tag"].as_str().unwrap_or("")),
                        _ => lit(json!(0)),
                    };
                    out.variables.push(json!({"name": name, "type": d.ty, "wheres": [], "at": at}));
                    out.init.push(op("eq", vec![json!({"k": "var", "name": name}), zero]));
                    body.push(json!({"k": "assign", "var": name, "value": {"k": "param", "name": d.param.name}}));
                    out.domains.push(json!([format!("{}.start_{}_{t}.{}", self.package, a.short(), d.param.name), d.values]));
                }
                body.push(json!({"k": "assign", "var": format!("{prefix}pc"), "value": lit(json!(entry))}));
                let here = [at[0], l.declared(&a.name).1, 0];
                out.actions.push(action_doc(
                    &format!("start_{}_{t}", a.short()),
                    list,
                    vec![json!({"expr": op("eq", vec![pc.clone(), lit(json!(0))]), "at": here})],
                    body,
                    here,
                ));
            }
            let here = [at[0], l.declared(&actions[0].name).1, 0];
            out.actions.push(action_doc(
                &format!("step_{t}"),
                &[],
                vec![json!({"expr": op("ne", vec![pc.clone(), lit(json!(0))]), "at": here})],
                step,
                here,
            ));
        }
        Ok(out)
    }

    /// A refusal that names the construct of the source that caused it, where the source says which.
    fn explained(&self, mut r: Refusal, sigs: &[Sig], source: &Source) -> Refusal {
        if r.code != "unsupported" {
            return r;
        }
        let Some(f) = sigs.iter().filter(|s| r.message.starts_with(&s.name)).max_by_key(|s| s.name.len()) else { return r };
        let constructs = [
            (CONCURRENCY, ["fork", "scope", "race", "race_ok", "with_timeout", "Tasks", "Mutex", "Atomic", "Channel", "Shared"].as_slice()),
            (EFFECTS, ["provide", "needs", "std.sys"].as_slice()),
        ];
        let body = source.body(&f.file, source.line_of(&f.file, &format!("fn {}(", f.short())));
        for (why, words) in constructs {
            for (line, text) in &body {
                let code = text.split("//").next().unwrap_or("");
                if let Some(w) = words.iter().find(|w| code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|t| t == **w)) {
                    r.message = format!("{} uses `{w}`: {why}", f.name);
                    r.file = self.display(&f.file);
                    r.line = *line;
                    return r;
                }
            }
        }
        r
    }

    /// Every function of the package, as the compiler describes it.
    fn signatures(&self) -> Result<Vec<Sig>> {
        let answer = ask(&self.root, &["map", "--sig"]).or_else(|e| refuse("compile-error", e))?;
        let mut out = Vec::new();
        for s in answer["sigs"].as_array().into_iter().flatten() {
            let text = s["sig"].as_str().unwrap_or("");
            let mut sig = if s["kind"] == "fn" { parse_sig(text, s["file"].as_str().unwrap_or("")) } else { None };
            if let Some(sig) = &mut sig {
                sig.public &= s["visibility"] == "pub";
                out.push(sig.clone());
            } else if s["kind"] != "fn" {
                out.push(Sig {
                    name: s["name"].as_str().unwrap_or("").to_string(),
                    file: s["file"].as_str().unwrap_or("").to_string(),
                    public: false,
                    params: vec![],
                    ret: Some(format!("{}:{}", s["kind"].as_str().unwrap_or(""), s["name"].as_str().unwrap_or(""))),
                    clause: None,
                    tasks: false,
                    generic: false,
                });
            }
        }
        Ok(out)
    }

    /// The state struct's name, and the public functions that take it first.
    fn candidates(&self, sigs: &[Sig]) -> Result<(String, Vec<Sig>)> {
        let is_struct = |ns: &str, ty: &str| {
            sigs.iter()
                .find(|s| s.ret.as_deref() == Some(&format!("struct:{ns}.{ty}")) || s.ret.as_deref() == Some(&format!("struct:{ty}")))
        };
        let all: Vec<&Sig> = sigs
            .iter()
            .filter(|s| s.ret.as_ref().is_none_or(|r| !r.contains(':') || r.contains("->")))
            .filter(|s| s.public && s.short() != "main" && !s.params.is_empty())
            .filter(|s| s.params[0].ty.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.'))
            .filter(|s| is_struct(s.namespace(), &s.params[0].ty).is_some())
            .collect();
        let state = |s: &Sig| is_struct(s.namespace(), &s.params[0].ty).and_then(|t| t.ret.clone()).unwrap_or_default();
        // the state is the struct of the first function that takes it as `mut`, else of the first that reads it
        let Some(first) = all.iter().find(|s| s.params[0].is_mut).or(all.first()) else {
            return refuse(
                "no-actions",
                "no public function takes a state struct first as `mut`: write `pub fn take(mut s: State, ..)`, Blood has no mutable globals",
            );
        };
        let name = state(first).trim_start_matches("struct:").to_string();
        let mut out = Vec::new();
        for s in &all {
            let other = state(s).trim_start_matches("struct:").to_string();
            if other == name {
                out.push((*s).clone());
            } else if s.params[0].is_mut {
                return unsupported(format!(
                    "{} takes state {other}, and {} takes {name}: tanny checks one state struct for each package",
                    s.name, first.name
                ));
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok((name, out))
    }

    /// The actions among the functions that take the state: those that take it as `mut`, or, where the
    /// state has atomics, all of them, as tasks that the checker interleaves.
    fn select(&self, candidates: Vec<Sig>, tasks: bool, source: &Source) -> Result<Vec<Sig>> {
        let actions: Vec<Sig> = candidates.into_iter().filter(|s| tasks || s.params[0].is_mut).collect();
        if let Some(shared) = actions.iter().find(|s| tasks && s.params[0].is_mut) {
            return Err(Refusal {
                code: "unsupported",
                message: format!(
                    "{} takes the state as `mut`, and the state has atomics: tanny reads the functions of a state with atomics as tasks that share it, which take it as a shared borrow",
                    shared.name
                ),
                file: self.display(&shared.file),
                line: source.line_of(&shared.file, &format!("fn {}(", shared.short())),
            });
        }
        if actions.is_empty() {
            return refuse(
                "no-actions",
                "no public function takes a state struct first as `mut`: write `pub fn take(mut s: State, ..)`, Blood has no mutable globals",
            );
        }
        for s in &actions {
            if s.generic {
                return unsupported(format!("{} is generic: tanny reads only functions of concrete types", s.name));
            }
            if let Some(c) = s.clause {
                let what = if c == "fails" {
                    "`fails`: a failure is a value the caller handles, which tanny does not read yet".to_string()
                } else {
                    format!("`needs`: {}", if s.tasks { CONCURRENCY } else { EFFECTS })
                };
                return Err(Refusal {
                    code: "unsupported",
                    message: format!("{} has {what}", s.name),
                    file: self.display(&s.file),
                    line: source.line_of(&s.file, &format!("fn {}(", s.short())),
                });
            }
        }
        Ok(actions)
    }

    /// The fields of the state struct, with their defaults. Where each is in memory is the compiler's: `lower` finds it.
    fn fields(&self, state: &str, file: &str, source: &Source) -> Result<Vec<Field>> {
        let (namespace, short) = state.rsplit_once('.').unwrap_or(("", state));
        let fail = |message: String| Refusal {
            code: "unsupported",
            message,
            file: self.display(file),
            line: source.line_of(file, &format!("struct {short}")),
        };
        let text = self.show(state).map_err(&fail)?;
        let (Some(open), Some(close)) = (text.find('{'), text.rfind('}')) else {
            return Err(fail(format!("{state} is not a struct of named fields")));
        };
        let mut out = Vec::new();
        for f in top_level(&text[open + 1..close]) {
            let f = f.trim_start_matches("pub ").trim_start_matches("priv ");
            let (name, rest) = f.split_once(':').ok_or_else(|| fail(format!("field `{f}` of {state} has no type")))?;
            let (ty, default) = match rest.split_once('=') {
                Some((t, d)) => (t.trim(), Some(d.trim())),
                None => (rest.trim(), None),
            };
            // an atomic is read as the number or the boolean it holds; the functions that share it are tasks
            let inner = ty.strip_prefix("std.sync.Atomic<").or(ty.strip_prefix("Atomic<")).and_then(|t| t.strip_suffix('>')).map(str::trim);
            let atomic = inner.is_some();
            let (ty, default) = match (inner, default) {
                (Some(inner), Some(d)) => {
                    let value = d.strip_prefix("std.sync.Atomic.new(").or(d.strip_prefix("Atomic.new(")).and_then(|v| v.strip_suffix(')'));
                    (inner, value.map(str::trim).or(Some(d)))
                }
                (Some(inner), None) => (inner, None),
                (None, d) => (ty, d),
            };
            if !atomic && ["Atomic", "Mutex", "Shared", "Channel"].iter().any(|w| ty.contains(w)) || atomic && Scalar::of(ty).is_none() {
                return Err(fail(format!(
                    "field {} of {state} has type {}: {CONCURRENCY}",
                    name.trim(),
                    rest.split('=').next().unwrap_or(ty).trim()
                )));
            }
            let variants = if Scalar::of(ty).is_none() { self.enum_variants(namespace, ty) } else { None };
            let Some(kind) = Scalar::of(ty).or(variants.as_ref().map(|_| Scalar::Uint(8))) else {
                return Err(fail(format!(
                    "field {} of {state} has type {ty}: tanny reads bool, u8, u16, u32, u64 and enums of variants without data",
                    name.trim()
                )));
            };
            let Some(default) = default else {
                return Err(fail(format!(
                    "field {} of {state} has no default: write `{}: {ty} = 0`, as the initial state is the defaults",
                    name.trim(),
                    name.trim()
                )));
            };
            let init = match (kind, default, &variants) {
                (_, d, Some(vs)) if vs.iter().any(|v| Some(v.as_str()) == d.rsplit('.').next()) => {
                    variant(d.rsplit('.').next().unwrap_or(""))
                }
                (Scalar::Bool, "true", None) => lit(json!(true)),
                (Scalar::Bool, "false", None) => lit(json!(false)),
                (Scalar::Uint(_), d, None) if int_literal(d).is_some() => lit(json!(int_literal(d))),
                _ => {
                    return Err(fail(format!(
                        "the default of {} is `{default}`: tanny reads a number, true or false, or a variant",
                        name.trim()
                    )));
                }
            };
            out.push(Field { name: name.trim().to_string(), kind, ty: ty.to_string(), atomic, variants, offset: 0, init });
        }
        if out.is_empty() {
            return Err(fail(format!("{state} has no fields")));
        }
        Ok(out)
    }

    /// The variants of an enum without data, in the order of their tags.
    fn enum_variants(&self, namespace: &str, ty: &str) -> Option<Vec<String>> {
        let text = self.show(&format!("{namespace}.{ty}")).ok()?;
        let line = text.lines().find(|l| l.contains("enum "))?;
        let body = &line[line.find('{')? + 1..line.rfind('}')?];
        let names: Vec<String> = top_level(body).into_iter().map(str::to_string).collect();
        let plain = |n: &String| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_');
        (!names.is_empty() && names.iter().all(plain)).then_some(names)
    }

    /// `blood show` of a name: the compiler's own text of its declaration.
    fn show(&self, name: &str) -> std::result::Result<String, String> {
        let answer = ask(&self.root, &["show", name])?;
        if answer["ok"] != true {
            return Err(format!("{name} is not declared in the package"));
        }
        Ok(answer["text"].as_str().unwrap_or("").to_string())
    }

    /// The type of a parameter, and the values the checker calls it with.
    fn domain(&self, a: &Sig, p: &Param, source: &Source) -> Result<(Json, Vec<Json>)> {
        let fail = |code: &'static str, message: String| Refusal {
            code,
            message,
            file: self.display(&a.file),
            line: source.line_of(&a.file, &format!("fn {}(", a.short())),
        };
        if p.ty == "bool" {
            return Ok((json!({"t": "bool"}), vec![json!(false), json!(true)]));
        }
        if let Some(vs) = self.enum_variants(a.namespace(), &p.ty) {
            return Ok((type_of(&p.ty, Some(&vs)), vs.iter().map(|v| json!({"variant": [v, []]})).collect()));
        }
        let Some(kind) = Scalar::of(&p.ty) else {
            let qualified = format!("{}.{}", a.namespace(), p.ty);
            let text = self.show(&qualified).map_err(|_| {
                fail(
                    "unsupported",
                    format!("{}.{} has type {}: tanny reads bool, integers and their refinement types", action_name(a), p.name, p.ty),
                )
            })?;
            return self.refined(a, p, &text).map_err(|m| fail("unsupported", m));
        };
        let Scalar::Uint(_) = kind else { unreachable!() };
        Err(fail(
            "missing-domain",
            format!(
                "{}.{} has no domain: {} has no values to call with. Give it a refined type, as `type Small = {} where self <= 2`",
                action_name(a),
                p.name,
                p.ty,
                p.ty
            ),
        ))
    }

    /// The values of `type T = u8 where self <= 2`.
    fn refined(&self, a: &Sig, p: &Param, text: &str) -> std::result::Result<(Json, Vec<Json>), String> {
        let decl = text.lines().rev().find(|l| l.contains(" = ")).unwrap_or("");
        let (_, def) = decl.split_once(" = ").unwrap_or(("", ""));
        let (base, pred) = def
            .split_once(" where ")
            .ok_or_else(|| format!("{}.{} has type {}, which is not a refinement of an integer", action_name(a), p.name, p.ty))?;
        let Some(Scalar::Uint(bits)) = Scalar::of(base.trim()) else {
            return Err(format!("{} refines {}: tanny reads refinements of u8, u16, u32 and u64", p.ty, base.trim()));
        };
        let (mut lo, mut hi) = (0i64, if bits >= 63 { i64::MAX } else { (1i64 << bits) - 1 });
        for clause in pred.split("&&") {
            let t: Vec<&str> = clause.split_whitespace().collect();
            let bound = t.get(2).and_then(|n| int_literal(n));
            match (t.as_slice(), bound) {
                (["self", "<=", _], Some(n)) => hi = hi.min(n),
                (["self", "<", _], Some(n)) => hi = hi.min(n - 1),
                (["self", ">=", _], Some(n)) => lo = lo.max(n),
                (["self", ">", _], Some(n)) => lo = lo.max(n + 1),
                (["self", "==", _], Some(n)) => (lo, hi) = (lo.max(n), hi.min(n)),
                _ => return Err(format!("{} is `where {}`: tanny reads self <=, <, >=, > and == against a number", p.ty, pred.trim())),
            }
        }
        if hi < lo || hi - lo >= 1000 {
            return Err(format!("{} has {} values: tanny calls a function with at most 1000", p.ty, (hi - lo + 1).max(0)));
        }
        Ok((json!({"t": "int", "name": base.trim()}), (lo..=hi).map(|n| json!(n)).collect()))
    }

    /// The bodies of the actions, read from the IR the compiler lowers them to.
    fn lower<T>(
        &self,
        sigs: &[Sig],
        state: &str,
        actions: &[Sig],
        fields: &mut [Field],
        then: impl FnOnce(&mut Lowering<'_>) -> Result<T>,
    ) -> Result<T> {
        let dir = tempfile::tempdir().map_err(|e| Refusal { code: "internal", message: e.to_string(), file: String::new(), line: 1 })?;
        let copy = dir.path().join("package");
        copy_dir(&self.root, &copy).map_err(|e| Refusal {
            code: "internal",
            message: format!("copying the package: {e}"),
            file: String::new(),
            line: 1,
        })?;
        // the compiler keeps only what its entry reaches: an entry that calls each action keeps them all
        std::fs::write(copy.join("tanny_driver.blood"), self.driver(state, actions, fields)?).map_err(|e| Refusal {
            code: "internal",
            message: e.to_string(),
            file: String::new(),
            line: 1,
        })?;
        let manifest = std::fs::read_to_string(copy.join("package.blood")).unwrap_or_default();
        let namespace = state.rsplit_once('.').map_or("", |(ns, _)| ns);
        let entry = format!("entry: \"{namespace}.tanny_run\"");
        let manifest = if manifest.lines().any(|l| l.trim().starts_with("entry:")) {
            manifest
                .lines()
                .map(|l| if l.trim().starts_with("entry:") { format!("    {entry}") } else { l.to_string() })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            manifest.replacen('{', &format!("{{\n    {entry}"), 1)
        };
        std::fs::write(copy.join("package.blood"), manifest).ok();
        let out = dir.path().join("ir");
        run(&copy, &["build", "--emit", "ir", "--offline", "-o", &out.display().to_string()]).or_else(|e| refuse("compile-error", e))?;
        let mut shards: Vec<PathBuf> = std::fs::read_dir(&out)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "ll"))
            .collect();
        shards.sort();
        let prefix = format!("blood${}_", self.package);
        let mut funcs = HashMap::new();
        for shard in shards {
            let text = std::fs::read_to_string(&shard).unwrap_or_default();
            parse_functions(&text, &prefix, &mut funcs)?;
        }
        // where the compiler puts each field: the store of the function that sets only it
        for (i, f) in fields.iter_mut().enumerate() {
            let probe = funcs.values().find(|p| p.name == format!("{namespace}.tanny_probe_{i}"));
            f.offset = probe.and_then(probe_offset).ok_or_else(|| Refusal {
                code: "internal",
                message: format!("the compiler's IR does not show where it keeps the field {}", f.name),
                file: String::new(),
                line: 1,
            })?;
        }
        let source = Source::new(&self.root, sigs);
        let fields: &[Field] = fields;
        let tasks = fields.iter().any(|f| f.atomic);
        let mut lowering = Lowering {
            funcs: &funcs,
            sigs,
            fields,
            source: &source,
            shown: self,
            blocks: Vec::new(),
            frame: BTreeMap::new(),
            stack: Vec::new(),
            instances: 0,
            tasks,
            bools: HashSet::new(),
        };
        then(&mut lowering)
    }

    /// A Blood program, in the namespace of the state, that calls each action once, so that the compiler
    /// keeps them, and one function for each field that sets it alone, whose IR shows where the compiler
    /// keeps the field.
    fn driver(&self, state: &str, actions: &[Sig], fields: &[Field]) -> Result<String> {
        let (namespace, state) = state.rsplit_once('.').unwrap_or(("", state));
        let mut text = format!("namespace {namespace}\n");
        for (i, f) in fields.iter().enumerate() {
            let value = match &f.variants {
                Some(vs) => format!("{}.{}", f.ty, vs[0]),
                None if f.kind == Scalar::Bool => "true".to_string(),
                None => format!("1{}", f.ty),
            };
            let set =
                if f.atomic { format!("s.{}.store({value}, std.sync.Ordering.SeqCst)", f.name) } else { format!("s.{} = {value}", f.name) };
            text += &format!("\nfn tanny_probe_{i}(mut s: {state}) {{\n    {set}\n}}\n");
        }
        text += &format!("\npub fn tanny_run() {{\n    let s = {state} {{}}\n");
        for i in 0..fields.len() {
            text += &format!("    tanny_probe_{i}(mut s)\n");
        }
        for (i, a) in actions.iter().enumerate() {
            let mut args = vec![if a.params[0].is_mut { "mut s" } else { "s" }.to_string()];
            for (j, p) in a.params.iter().enumerate().skip(1) {
                let name = format!("a{i}_{j}");
                match Scalar::of(&p.ty) {
                    None if self.enum_variants(a.namespace(), &p.ty).is_some() => {
                        args.push(format!(
                            "{}.{}.{}",
                            a.namespace(),
                            p.ty,
                            self.enum_variants(a.namespace(), &p.ty).unwrap_or_default()[0]
                        ));
                    }
                    Some(Scalar::Bool) => args.push("false".into()),
                    Some(Scalar::Uint(b)) => args.push(format!("0u{b}")),
                    None => {
                        // a refinement of an integer: its check gives a value
                        let base = self.show(&format!("{}.{}", a.namespace(), p.ty)).ok().and_then(|t| {
                            let def = t.lines().rev().find(|l| l.contains(" = "))?.split_once(" = ")?.1.to_string();
                            Some(def.split(" where ").next()?.trim().to_string())
                        });
                        let Some(base) = base.filter(|b| matches!(Scalar::of(b), Some(Scalar::Uint(_)))) else {
                            return unsupported(format!(
                                "{}.{} has type {}: tanny reads bool, integers and their refinement types",
                                action_name(a),
                                p.name,
                                p.ty
                            ));
                        };
                        text += &format!("    let .Some({name}) = {}.{}.check(0{base}) else {{ return }}\n", a.namespace(), p.ty);
                        args.push(name);
                    }
                }
            }
            text += &format!("    let r{i} = {}({})\n", a.name, args.join(", "));
        }
        text += "}\n";
        Ok(text)
    }
}

fn action_name(a: &Sig) -> &str {
    a.short()
}

fn type_of(ty: &str, variants: Option<&[String]>) -> Json {
    match (Scalar::of(ty), variants) {
        (_, Some(vs)) => json!({"t": "variants", "name": ty, "cases": vs.iter().map(|v| json!({"tag": v, "of": []})).collect::<Vec<_>>()}),
        (Some(Scalar::Bool), _) => json!({"t": "bool"}),
        _ => json!({"t": "int", "name": ty}),
    }
}

fn variant(tag: &str) -> Json {
    json!({"k": "variant", "tag": tag, "of": []})
}

/// `12`, `12u64`.
fn int_literal(text: &str) -> Option<i64> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    let suffix = &text[digits.len()..];
    if digits.is_empty() || !(suffix.is_empty() || Scalar::of(suffix).is_some()) {
        return None;
    }
    digits.parse().ok()
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_text = name.to_string_lossy();
        if name_text.starts_with('.') || name_text == "target" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            copy_dir(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name))?;
        }
    }
    Ok(())
}

/// The lines of the package's source files: where a function is declared, and its assertions.
struct Source {
    lines: HashMap<String, Vec<String>>,
}

impl Source {
    fn new(root: &Path, sigs: &[Sig]) -> Source {
        let mut lines = HashMap::new();
        for s in sigs {
            if !s.file.is_empty() && !lines.contains_key(&s.file) {
                let text = std::fs::read_to_string(root.join(&s.file)).unwrap_or_default();
                lines.insert(s.file.clone(), text.lines().map(str::to_string).collect());
            }
        }
        Source { lines }
    }

    /// The first line that holds `needle`, counting from 1, else 1.
    fn line_of(&self, file: &str, needle: &str) -> usize {
        self.lines.get(file).and_then(|ls| ls.iter().position(|l| l.contains(needle))).map_or(1, |i| i + 1)
    }

    /// The lines of the function declared at `from`, with their numbers.
    fn body(&self, file: &str, from: usize) -> Vec<(usize, &str)> {
        let Some(ls) = self.lines.get(file) else { return vec![] };
        let (mut depth, mut opened, mut out) = (0i32, false, Vec::new());
        for (i, l) in ls.iter().enumerate().skip(from.saturating_sub(1)) {
            out.push((i + 1, l.as_str()));
            for c in l.split("//").next().unwrap_or("").chars() {
                match c {
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if opened && depth <= 0 {
                break;
            }
        }
        out
    }

    /// The lines of the `assert`s of the function declared at `from`, in order.
    fn asserts(&self, file: &str, from: usize) -> Vec<usize> {
        let has = |code: &str| code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "assert");
        self.body(file, from).into_iter().filter(|(_, l)| has(l.split("//").next().unwrap_or(""))).map(|(n, _)| n).collect()
    }
}
