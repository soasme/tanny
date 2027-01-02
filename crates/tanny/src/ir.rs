//! `tanny check` of a Temporal IR document: the models a front-end of any
//! language wrote (temporal-typing's docs/ir.md). A TypeScript file is the
//! document temporal-typing's TypeScript front-end writes of it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use manyan::Value as Tla;
use tanny_ir::ir::{Document, Language, Model, Severity, Tagged, Type, Value};

use std::process::ExitCode;

use tanny_cli::TranslateArgs;

use crate::check::{CheckReport, Job, SCHEMA_VERSION, Search, Show, TranslateError, TranslateReport, TranslatedModel, Verdict, judged};

/// The reader of plain TypeScript, which node runs.
const PLAIN_TYPESCRIPT: &str = include_str!("plain_typescript.mjs");

/// Whether a path is a Temporal IR document, or a TypeScript file or a Blood package read as one: not Python.
pub(crate) fn is_document(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json") || is_typescript(path) || crate::blood::is_blood(path)
}

/// The TypeScript specifications under a directory, in order: each `.ts`
/// file that imports temporal-typing, as a directory of Python is each
/// `.py` file. Hidden directories and node_modules are not read.
pub(crate) fn typescript_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            typescript_files(&p, out);
        } else if is_typescript(&p) && std::fs::read_to_string(&p).is_ok_and(|t| imports_temporal_typing(&t)) {
            out.push(p);
        }
    }
}

/// Whether TypeScript source imports from temporal-typing.
fn imports_temporal_typing(text: &str) -> bool {
    ["from \"temporal-typing\"", "from 'temporal-typing'"].iter().any(|i| text.contains(i))
}

pub(crate) fn is_typescript(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    [".ts", ".mts", ".cts", ".tsx"].iter().any(|e| name.ends_with(e)) && ![".d.ts", ".d.mts", ".d.cts"].iter().any(|e| name.ends_with(e))
}

/// The document at `path`, or what keeps it from being read: a code and a detail.
fn read(path: &Path, plain: bool) -> Result<Document, String> {
    tanny_ir::parse(&text(path, plain)?).map_err(|e| format!("syntax-error {e}"))
}

/// The document's text: of a TypeScript file, what its front-end writes, or,
/// where `plain`, what `check --plain` reads of it.
pub(crate) fn text(path: &Path, plain: bool) -> Result<String, String> {
    if crate::blood::is_blood(path) {
        crate::blood::document(path)
    } else if is_typescript(path) && plain {
        plain_typescript(path, false)
    } else if is_typescript(path) {
        typescript(path)
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("syntax-error {}: {e}", path.display()))
    }
}

/// temporal-typing's TypeScript front-end: TANNY_TYPESCRIPT, the package's
/// own in a node_modules/.bin above the file, or the one on PATH.
pub(crate) fn front_end(path: &Path) -> PathBuf {
    if let Some(p) = std::env::var_os("TANNY_TYPESCRIPT") {
        return PathBuf::from(p);
    }
    let start = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    for dir in start.ancestors().skip(1) {
        let bin = dir.join("node_modules").join(".bin").join("temporal-typing");
        if bin.is_file() {
            return bin;
        }
    }
    PathBuf::from("temporal-typing")
}

/// The IR document the TypeScript front-end writes of a file: it type-checks
/// the file with TypeScript's compiler, which tanny cannot do itself.
fn typescript(path: &Path) -> Result<String, String> {
    let program = front_end(path);
    let out = std::process::Command::new(&program).arg("--ir").arg(path).output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "no-front-end tanny reads TypeScript with temporal-typing's front-end, and finds none: \
             npm install temporal-typing, or name its command in TANNY_TYPESCRIPT"
                .to_string()
        } else {
            format!("no-front-end {}: {e}", program.display())
        }
    })?;
    // Its status is 1 when the document has errors: the document says which.
    if out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("no-front-end {} --ir {} wrote no document: {}", program.display(), path.display(), err.trim()));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("no-front-end {} wrote no UTF-8: {e}", program.display()))
}

/// The document, or with `inferred` what was read of each model, that `plain_typescript.mjs`
/// writes of a TypeScript module: it reads the module with the TypeScript
/// compiler of the front-end, and runs nothing of it.
fn plain_typescript(path: &Path, inferred: bool) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    let program = front_end(path);
    let mut command = std::process::Command::new("node");
    command.args(["--input-type=module", "-"]).arg(&program).arg(path);
    if inferred {
        command.arg("--inferred");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("no-front-end tanny reads plain TypeScript with node: {e}"))?;
    child.stdin.take().expect("piped").write_all(PLAIN_TYPESCRIPT.as_bytes()).map_err(|e| format!("no-front-end node: {e}"))?;
    let out = child.wait_with_output().map_err(|e| format!("no-front-end node: {e}"))?;
    if out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        // the script says itself that it found no front-end
        return Err(if err.starts_with("no-front-end") {
            err.trim().to_string()
        } else {
            format!("internal node wrote no document of {}: {}", path.display(), err.trim())
        });
    }
    String::from_utf8(out.stdout).map_err(|e| format!("no-front-end node wrote no UTF-8: {e}"))
}

/// What `check --plain --inferred` shows of each model of a TypeScript module, by model name.
fn inferred(path: &Path) -> std::collections::HashMap<String, String> {
    plain_typescript(path, true).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// The errors no model of the document lists: outside every model.
fn unread(doc: &Document) -> Vec<String> {
    let listed: Vec<usize> = doc.models.iter().flat_map(|m| m.diagnostics.iter().copied()).collect();
    doc.diagnostics
        .iter()
        .enumerate()
        .filter(|(i, d)| d.severity == Severity::Error && !listed.contains(i))
        .map(|(_, d)| diagnostic(doc, d))
        .collect()
}

fn diagnostic(doc: &Document, d: &tanny_ir::ir::Diagnostic) -> String {
    format!("{}: {} {}", doc.place(&d.at), d.code, d.message)
}

/// The model's translation, or what refuses it: a code and a detail.
fn translated(doc: &Document, model: &Model) -> Result<tanny_ir::Translation, (String, String)> {
    if let Some(d) = model.diagnostics.iter().filter_map(|&i| doc.diagnostics.get(i)).find(|d| d.severity == Severity::Error) {
        return Err((d.code.clone(), format!("{}: {}", doc.place(&d.at), d.message)));
    }
    tanny_ir::translate(doc, model).map_err(|e| match e.strip_prefix(tanny_ir::UNSUPPORTED) {
        Some(why) => ("unsupported".into(), format!("{}: {why}", doc.place(&model.at))),
        None => ("internal".into(), format!("tanny cannot translate the IR: {e}; this is the front-end's bug or tanny's")),
    })
}

/// `tanny translate --json` of a document.
pub(crate) fn translate_report(path: &Path, only: Option<&str>) -> TranslateReport {
    let doc = match read(path, false) {
        Ok(doc) => doc,
        Err(e) => {
            return TranslateReport {
                schema_version: SCHEMA_VERSION,
                prelude: tanny_ir::PRELUDE,
                models: Vec::new(),
                unread: vec![format!("{}: {e}", path.display())],
            };
        }
    };
    let models = doc
        .models
        .iter()
        .filter(|m| only.is_none_or(|n| m.name == n))
        .map(|m| match translated(&doc, m) {
            Ok(t) => TranslatedModel { model: m.name.clone(), error: None, modules: Some(t.modules), cfg: Some(t.cfg) },
            Err((code, detail)) => {
                TranslatedModel { model: m.name.clone(), error: Some(TranslateError { code, detail }), modules: None, cfg: None }
            }
        })
        .collect();
    TranslateReport { schema_version: SCHEMA_VERSION, prelude: tanny_ir::PRELUDE, models, unread: unread(&doc) }
}

/// `tanny translate` of a document.
pub(crate) fn translate(args: &TranslateArgs) -> ExitCode {
    let report = translate_report(&args.path, args.model.as_deref());
    let refused = report.models.iter().any(|m| m.error.is_some()) || !report.unread.is_empty();
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report).expect("json"));
    } else {
        let name = args.model.as_deref().expect("a model, without --json");
        let Some(m) = report.models.first() else {
            eprintln!("no model {name} in {}", args.path.display());
            return ExitCode::from(2);
        };
        match (&m.error, &m.modules, &m.cfg) {
            (Some(e), _, _) => eprintln!("{}: {}", e.code, e.detail),
            (None, Some(modules), Some(cfg)) => {
                for (name, text) in modules {
                    println!("\\* {name}.tla\n{text}\n");
                }
                println!("\\* Main.cfg\n{cfg}");
            }
            _ => {}
        }
        for u in &report.unread {
            eprintln!("{u}");
        }
    }
    if refused { ExitCode::from(2) } else { ExitCode::SUCCESS }
}

/// A verdict for each model of the document at `path`.
pub(crate) fn check(path: &Path, models: &[String], search: &Search, report: &mut CheckReport, each: &mut impl FnMut(&Verdict)) {
    let doc = match read(path, search.plain) {
        Ok(doc) => doc,
        Err(e) => {
            report.unread.push(format!("{}: {e}", path.display()));
            return;
        }
    };
    report.diagnostics.extend(doc.diagnostics.iter().map(|d| diagnostic(&doc, d)));
    report.unread.extend(unread(&doc));
    let shown = if search.plain && search.inferred { inferred(path) } else { Default::default() };
    for model in doc.models.iter().filter(|m| models.is_empty() || models.contains(&m.name)) {
        let mut v = verdict(&doc, model, search);
        v.extracted = crate::blood::is_blood(path);
        v.inferred = shown.get(&model.name).cloned().unwrap_or_default();
        each(&v);
        report.verdicts.push(v);
    }
}

pub(crate) fn verdict(doc: &Document, model: &Model, search: &Search) -> Verdict {
    let mut v = Verdict {
        file: doc.files.get(model.at.0).cloned().unwrap_or_default(),
        model: model.name.clone(),
        verdict: "ERROR",
        kind: None,
        name: None,
        detail: String::new(),
        at: None,
        warnings: Vec::new(),
        trace: Vec::new(),
        shown: Vec::new(),
        temporal_trace: None,
        steps: Vec::new(),
        loop_to: None,
        params: Vec::new(),
        checked: None,
        inferred: String::new(),
        failing: None,
        calls: Vec::new(),
        variables: Vec::new(),
        extracted: false,
    };
    let diagnostics: Vec<_> = model.diagnostics.iter().filter_map(|&i| doc.diagnostics.get(i)).collect();
    v.warnings = diagnostics.iter().filter(|d| d.severity == Severity::Warning).map(|d| d.code.clone()).collect();
    v.warnings.dedup();
    // each contract its calls are taken by, checked first, as its own model:
    // an opaque one's is trusted
    for c in &model.by_contract {
        let Some(f) = doc.function(&c.function).filter(|f| !f.opaque) else { continue };
        let domains = c.domains.iter().filter(|(k, _)| k != "return").map(|(k, vs)| (format!("{}.{k}", f.name), vs.clone())).collect();
        let contract = Model { spec: None, contract: Some(f.qualname.clone()), domains, by_contract: Vec::new(), ..model.clone() };
        match translated(doc, &contract) {
            Ok(t) => judged(&mut v, &job(doc, &contract, t, &search.options), &search.every()),
            Err((code, detail)) => (v.kind, v.detail) = (Some(code), detail),
        }
        if v.verdict != "PASS" {
            return v;
        }
        (v.verdict, v.detail, v.checked) = ("ERROR", String::new(), None);
    }
    let t = match translated(doc, model) {
        Ok(t) => t,
        Err((code, detail)) => {
            v.kind = Some(code);
            v.detail = detail;
            return v;
        }
    };
    let mut job = job(doc, model, t, &search.options);
    job.by_contract =
        model.by_contract.iter().filter(|c| doc.function(&c.function).is_some_and(|f| !f.opaque)).map(|c| c.function.clone()).collect();
    judged(&mut v, &job, search);
    v
}

/// What a check of the model runs, and how it shows what it finds.
fn job(doc: &Document, model: &Model, t: tanny_ir::Translation, options: &manyan::Options) -> Job {
    let show = IrShow {
        language: doc.language,
        types: t.variables.iter().map(|(_, _, ty)| ty.clone()).collect(),
        model_values: t.model_values.clone(),
        params: model
            .spec
            .as_ref()
            .and_then(|q| doc.spec(q))
            .map(|s| {
                s.actions.iter().map(|a| (a.name.clone(), a.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect())).collect()
            })
            .unwrap_or_default(),
    };
    let clauses = crate::clauses::ir(doc, model, &t.trusted);
    let types = model.spec.as_ref().and_then(|q| doc.spec(q)).map(|s| s.constants.as_slice()).unwrap_or_default();
    let constants =
        model.constants.iter().map(|(k, v)| (k.clone(), show.value(v, types.iter().find(|c| &c.name == k).map(|c| &c.ty)))).collect();
    Job {
        modules: t.modules,
        cfg: t.cfg,
        check_deadlock: t.check_deadlock,
        options: options.clone(),
        obligations: t.obligations,
        actions: t.actions,
        prelude: ("Ir", tanny_ir::PRELUDE),
        variables: t.variables.iter().map(|(n, tla, _)| (n.clone(), tla.clone())).collect(),
        domains: t.domains.iter().map(|(k, vs, ty)| (k.clone(), vs.iter().map(|v| show.value(v, Some(ty))).collect())).collect(),
        tla_domains: t.domains.iter().map(|(k, vs, _)| (k.clone(), vs.iter().map(|v| crate::check::tla(&show.to_tla(v))).collect())).collect(),
        bounded: model.state_constraint.is_some(),
        symmetry: model.symmetry.clone(),
        show: Rc::new(show),
        marked: None,
        covers: t.covers,
        triggers: t.triggers,
        by_contract: Vec::new(),
        trusted: t.trusted,
        clauses,
        constants,
        places: crate::places::ir(doc, model),
        typed: Err((
            "unsupported".into(),
            "an inductive check ranges each variable over its type's domain, and a Temporal IR document gives domains by parameter, not by type".into(),
        )),
        first: "init",
        hidden: if doc.language == Language::Blood { crate::blood::internal } else { |_| false },
    }
}

struct IrShow {
    language: Language,
    types: Vec<Type>,
    model_values: Vec<(String, Value)>,
    /// Each action's parameters, by the action's source name.
    params: Vec<(String, Vec<(String, Type)>)>,
}

impl Show for IrShow {
    fn var(&self, index: usize, v: &Tla) -> String {
        self.tla(v, self.types.get(index))
    }
    fn any(&self, v: &Tla) -> String {
        self.tla(v, None)
    }
    fn ir_var(&self, index: usize, v: &Tla) -> Option<serde_json::Value> {
        serde_json::to_value(self.decode(v, self.types.get(index))).ok()
    }
    fn ir_arg(&self, action: &str, param: &str, v: &Tla) -> Option<serde_json::Value> {
        let ty = self.params.iter().find(|(a, _)| a == action).and_then(|(_, ps)| ps.iter().find(|(p, _)| p == param)).map(|(_, t)| t);
        serde_json::to_value(self.decode(v, ty)).ok()
    }
    fn tla_of(&self, v: &Value) -> Option<Tla> {
        Some(self.to_tla(v))
    }
    fn fits(&self, index: usize, v: &Value) -> bool {
        self.types.get(index).is_none_or(|t| fits(t, v))
    }
}

/// Whether an IR value is one of type `ty` (docs/ir.md §2).
fn fits(ty: &Type, v: &Value) -> bool {
    let all = |xs: &[Value], t: &Type| xs.iter().all(|x| fits(t, x));
    match (ty, v) {
        (Type::Union { of, .. }, v) => of.iter().any(|t| fits(t, v)),
        (Type::Var { .. }, _) => true,
        (Type::Literal { of, .. }, v) => of.contains(v),
        (Type::Int { .. }, Value::Int(_)) | (Type::Bool { .. }, Value::Bool(_)) | (Type::Str { .. }, Value::Str(_)) => true,
        (Type::None { .. }, Value::None(())) => true,
        (Type::Seq { of, .. }, Value::Tagged(Tagged::Seq(xs))) => all(xs, of),
        (Type::Tuple { of, .. }, Value::Tagged(Tagged::Tuple(xs))) => of.len() == xs.len() && of.iter().zip(xs).all(|(t, x)| fits(t, x)),
        (Type::Set { of, .. }, Value::Tagged(Tagged::Set(xs))) => all(xs, of),
        (Type::Map { key, value, .. }, Value::Tagged(Tagged::Map(kvs))) => kvs.iter().all(|(k, x)| fits(key, k) && fits(value, x)),
        (Type::Sort { name }, Value::Tagged(Tagged::Model(s, _))) => s == name,
        (Type::Variants { cases, .. }, Value::Tagged(Tagged::Variant(tag, xs))) => {
            cases.iter().any(|c| &c.tag == tag && c.of.len() == xs.len() && c.of.iter().zip(xs).all(|(t, x)| fits(t, x)))
        }
        _ => false,
    }
}

impl IrShow {
    /// The IR value a TLA⁺ value of type `ty` stands for (docs/ir.md §2).
    fn decode(&self, v: &Tla, ty: Option<&Type>) -> Value {
        // a union of none and one other type is that type, or none
        let ty = match ty {
            Some(Type::Union { of, .. }) => of.iter().find(|t| !matches!(t, Type::None { .. })),
            t => t,
        };
        let elem = match ty {
            Some(Type::Seq { of, .. } | Type::Set { of, .. }) => Some(&**of),
            _ => None,
        };
        let seq = |xs: Vec<&Tla>| -> Value {
            match ty {
                Some(Type::Tuple { of, .. }) => {
                    Value::Tagged(Tagged::Tuple(xs.iter().enumerate().map(|(i, x)| self.decode(x, of.get(i))).collect()))
                }
                _ => Value::Tagged(Tagged::Seq(xs.iter().map(|x| self.decode(x, elem)).collect())),
            }
        };
        match v {
            Tla::Bool(b) => Value::Bool(*b),
            Tla::Int(i) => Value::Int(*i),
            Tla::Str(s) => Value::Str(s.clone()),
            Tla::Model(m) if m == "None" => Value::None(()),
            Tla::Model(m) => self.model_values.iter().find(|(n, _)| n == m).map(|(_, v)| v.clone()).unwrap_or(Value::Str(m.clone())),
            Tla::Other(s) => Value::Str(s.clone()),
            Tla::Tuple(xs) => seq(xs.iter().collect()),
            Tla::Set(xs) => Value::Tagged(Tagged::Set(xs.iter().map(|x| self.decode(x, elem)).collect())),
            Tla::Function(kvs) => {
                if let (Some(Tla::Str(tag)), Some(Tla::Tuple(of))) = (v.field("tag"), v.field("of"))
                    && kvs.len() == 2
                {
                    let fields = match ty {
                        Some(Type::Variants { cases, .. }) => cases.iter().find(|c| &c.tag == tag).map(|c| c.of.clone()),
                        _ => None,
                    };
                    let of = of.iter().enumerate().map(|(i, x)| self.decode(x, fields.as_ref().and_then(|f| f.get(i)))).collect();
                    return Value::Tagged(Tagged::Variant(tag.clone(), of));
                }
                // a sequence a step built as a function of 1..n
                if matches!(ty, Some(Type::Seq { .. } | Type::Tuple { .. }))
                    && kvs.iter().enumerate().all(|(i, (k, _))| *k == Tla::Int(i as i64 + 1))
                {
                    return seq(kvs.iter().map(|(_, x)| x).collect());
                }
                let (kt, vt) = match ty {
                    Some(Type::Map { key, value, .. }) => (Some(&**key), Some(&**value)),
                    _ => (None, None),
                };
                Value::Tagged(Tagged::Map(kvs.iter().map(|(k, x)| (self.decode(k, kt), self.decode(x, vt))).collect()))
            }
        }
    }

    /// A domain as the verdict shows it: a run of integers as `lo..hi`.
    fn value(&self, v: &Value, ty: Option<&Type>) -> String {
        self.tla(&self.to_tla(v), ty)
    }

    /// An IR value as TLA⁺ holds it (docs/ir.md §2). A model value the
    /// model has none of is the one it would be.
    fn to_tla(&self, v: &Value) -> Tla {
        let all = |xs: &[Value]| xs.iter().map(|x| self.to_tla(x)).collect();
        match v {
            Value::None(()) => Tla::Model("None".into()),
            Value::Bool(b) => Tla::Bool(*b),
            Value::Int(i) => Tla::Int(*i),
            Value::Str(s) => Tla::Str(s.clone()),
            Value::Tagged(Tagged::Tuple(xs) | Tagged::Seq(xs)) => Tla::Tuple(all(xs)),
            Value::Tagged(Tagged::Set(xs)) => Tla::Set(all(xs)),
            Value::Tagged(Tagged::Map(kvs)) => Tla::Function(kvs.iter().map(|(k, x)| (self.to_tla(k), self.to_tla(x))).collect()),
            Value::Tagged(Tagged::Model(sort, name)) => {
                Tla::Model(self.model_values.iter().find(|(_, m)| m == v).map_or_else(|| format!("{sort}_{name}"), |(n, _)| n.clone()))
            }
            Value::Tagged(Tagged::Variant(tag, xs)) => {
                Tla::Function(vec![(Tla::Str("of".into()), Tla::Tuple(all(xs))), (Tla::Str("tag".into()), Tla::Str(tag.clone()))])
            }
        }
    }

    /// A TLA⁺ value as the source language prints the value it stands for.
    fn tla(&self, v: &Tla, ty: Option<&Type>) -> String {
        use Language::*;
        let lang = self.language;
        let elem = |ty: Option<&Type>| -> Option<Type> {
            match ty {
                Some(Type::Seq { of, .. } | Type::Set { of, .. }) => Some((**of).clone()),
                _ => None,
            }
        };
        let items = |xs: &[Tla], ty: Option<Type>| xs.iter().map(|x| self.tla(x, ty.as_ref())).collect::<Vec<_>>().join(", ");
        let tuple_items = |xs: &[Tla], ty: Option<&Type>| match ty {
            Some(Type::Tuple { of, .. }) => xs.iter().enumerate().map(|(i, x)| self.tla(x, of.get(i))).collect::<Vec<_>>().join(", "),
            _ => items(xs, None),
        };
        match v {
            Tla::Bool(b) => match (lang, b) {
                (Python, true) => "True".into(),
                (Python, false) => "False".into(),
                (_, b) => b.to_string(),
            },
            Tla::Int(i) => match (lang, ty) {
                (Typescript, Some(Type::Int { name: Some(n) })) if n == "bigint" => format!("{i}n"),
                _ => i.to_string(),
            },
            Tla::Str(s) => match lang {
                Python => format!("'{s}'"),
                _ => format!("{s:?}"),
            },
            Tla::Model(m) if m == "None" => match lang {
                Python => "None".into(),
                Typescript => "undefined".into(),
                Rust | Blood => "()".into(),
            },
            Tla::Model(m) => match self.model_values.iter().find(|(n, _)| n == m).map(|(_, v)| v) {
                Some(Value::Tagged(Tagged::Model(sort, name))) => match lang {
                    Python => format!("{sort}('{name}')"),
                    Typescript => format!("{name:?}"),
                    Rust | Blood => format!("{sort}({name:?})"),
                },
                _ => m.clone(),
            },
            Tla::Tuple(xs) => {
                let is_tuple = matches!(ty, Some(Type::Tuple { .. }));
                match lang {
                    Python if is_tuple && xs.len() == 1 => format!("({},)", tuple_items(xs, ty)),
                    Python if is_tuple => format!("({})", tuple_items(xs, ty)),
                    Python if ty.and_then(Type::name) == Some("list") => format!("[{}]", items(xs, elem(ty))),
                    Python if xs.len() == 1 => format!("({},)", items(xs, elem(ty))),
                    Python => format!("({})", items(xs, elem(ty))),
                    Rust | Blood if is_tuple && xs.len() == 1 => format!("({},)", tuple_items(xs, ty)),
                    Rust | Blood if is_tuple => format!("({})", tuple_items(xs, ty)),
                    Typescript if is_tuple => format!("[{}]", tuple_items(xs, ty)),
                    _ => format!("[{}]", items(xs, elem(ty))),
                }
            }
            Tla::Set(xs) => match lang {
                Python if xs.is_empty() => "frozenset()".into(),
                Python => format!("frozenset({{{}}})", items(xs, elem(ty))),
                Typescript => format!("Set {{{}}}", items(xs, elem(ty))),
                Rust | Blood => format!("{{{}}}", items(xs, elem(ty))),
            },
            Tla::Function(kvs) => {
                // a variant is a record of its tag and fields
                if let (Some(tag), Some(Tla::Tuple(of))) = (v.field("tag"), v.field("of"))
                    && kvs.len() == 2
                    && let Tla::Str(tag) = tag
                {
                    let fields = match ty {
                        Some(Type::Variants { cases, .. }) => cases.iter().find(|c| &c.tag == tag).map(|c| c.of.clone()),
                        _ => None,
                    };
                    let shown: Vec<String> =
                        of.iter().enumerate().map(|(i, x)| self.tla(x, fields.as_ref().and_then(|f| f.get(i)))).collect();
                    return if shown.is_empty() { tag.clone() } else { format!("{tag}({})", shown.join(", ")) };
                }
                if kvs.is_empty() && matches!(ty, Some(Type::Seq { .. } | Type::Tuple { .. })) {
                    return match (lang, ty) {
                        (Python, Some(t)) if t.name() == Some("list") => "[]".into(),
                        (Python, _) => "()".into(),
                        _ => "[]".into(),
                    };
                }
                let (kt, vt) = match ty {
                    Some(Type::Map { key, value, .. }) => (Some((**key).clone()), Some((**value).clone())),
                    _ => (None, None),
                };
                let entries: Vec<(String, String)> =
                    kvs.iter().map(|(k, v)| (self.tla(k, kt.as_ref()), self.tla(v, vt.as_ref()))).collect();
                match lang {
                    Typescript => {
                        format!("Map {{{}}}", entries.iter().map(|(k, v)| format!("{k} => {v}")).collect::<Vec<_>>().join(", "))
                    }
                    _ => format!("{{{}}}", entries.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ")),
                }
            }
            Tla::Other(s) => s.clone(),
        }
    }
}
