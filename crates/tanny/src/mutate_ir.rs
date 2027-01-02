//! `tanny mutate` of a Temporal IR document, or a TypeScript file read as
//! one: the bugs planted in a Python body, planted in the document's.
//!
//! A mutant is the document with one node of an action's body, or of a
//! function it calls, replaced or deleted. It is checked by `tanny check`
//! of the mutated document, in a process of its own. IR statements have no
//! line of their own: a mutant is placed at the nearest line the document
//! gives, the action's or the statement's.

use std::path::Path;
use std::process::Command;
use std::time::Instant;

use serde_json::{Value, json};
use tanny_ir::ir::{Document, Language, Model};

use crate::check::{SCHEMA_VERSION, relative};
use crate::mutate::{GRACE, ModelReport, MutateReport, SLOWER, planted, run_all, sample};

/// A node of the document replaced, or a statement deleted.
struct Mutant {
    /// The JSON pointer of the node.
    pointer: String,
    /// What replaces it; none for a statement deleted from its body.
    with: Option<Value>,
    file: String,
    line: usize,
    action: String,
    operator: &'static str,
    before: String,
    after: String,
}

impl Mutant {
    /// The document with this mutant planted.
    fn planted(&self, doc: &Value) -> Value {
        let mut doc = doc.clone();
        match &self.with {
            Some(v) => {
                if let Some(at) = doc.pointer_mut(&self.pointer) {
                    *at = v.clone();
                }
            }
            None => {
                let (body, index) = self.pointer.rsplit_once('/').expect("a statement's pointer");
                if let (Some(Value::Array(stmts)), Ok(i)) = (doc.pointer_mut(body), index.parse::<usize>())
                    && i < stmts.len()
                {
                    stmts.remove(i);
                }
            }
        }
        doc
    }
}

pub fn report(path: &Path, only: Option<&str>, max: Option<usize>, jobs: usize) -> MutateReport {
    let mut report = MutateReport { schema_version: SCHEMA_VERSION, models: Vec::new(), unread: Vec::new() };
    let read = crate::ir::text(path, false)
        .and_then(|text| Ok((tanny_ir::parse(&text).map_err(|e| format!("syntax-error {e}"))?, text)))
        .and_then(|(doc, text)| Ok((doc, serde_json::from_str::<Value>(&text).map_err(|e| format!("syntax-error {e}"))?)));
    let (doc, value) = match read {
        Ok(r) => r,
        Err(e) => {
            report.unread.push(format!("{}: {e}", path.display()));
            return report;
        }
    };
    let dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            report.unread.push(format!("{}: no directory for its mutants: {e}", path.display()));
            return report;
        }
    };
    for model in doc.models.iter().filter(|m| only.is_none_or(|n| m.name == n)) {
        let started = Instant::now();
        let v = crate::ir::verdict(&doc, model, &crate::check::Search::default());
        let limit = started.elapsed() * SLOWER + GRACE;
        let mut m = ModelReport {
            file: v.file.clone(),
            model: v.model.clone(),
            verdict: v.verdict,
            check: v.line(),
            killed: 0,
            survived: 0,
            invalid: 0,
            timeout: 0,
            never_run: 0,
            unsampled: 0,
            mutants: Vec::new(),
        };
        if v.verdict == "PASS" {
            let mutants = mutants(&doc, &value, model);
            let idle_actions: Vec<&str> =
                v.detail.split("; ").find_map(|p| p.strip_prefix("never taken: ")).map(|a| a.split(", ").collect()).unwrap_or_default();
            let (idle, run): (Vec<usize>, Vec<usize>) =
                (0..mutants.len()).partition(|&i| idle_actions.contains(&mutants[i].action.as_str()));
            let sampled = sample(&run, max);
            m.unsampled = run.len() - sampled.len();
            let exe = std::env::current_exe().expect("tanny's own path");
            let found = run_all(&sampled, jobs, limit, |i| {
                let file = dir.path().join(format!("{}-{i}.json", m.model));
                std::fs::write(&file, mutants[i].planted(&value).to_string()).ok()?;
                let mut cmd = Command::new(&exe);
                cmd.arg("check").arg("--json").arg("--model").arg(&model.name).arg(file);
                Some(cmd)
            });
            let mut outcomes: Vec<(usize, Option<crate::mutate::Found>)> =
                idle.iter().map(|&i| (i, None)).chain(found.into_iter().map(|(i, f)| (i, Some(f)))).collect();
            outcomes.sort_by_key(|(i, _)| *i);
            for (i, found) in outcomes {
                let x = &mutants[i];
                let o = planted(x.file.clone(), x.line, &x.action, x.operator, &x.before, &x.after, found, &v.detail);
                match o.outcome {
                    "killed" => m.killed += 1,
                    "survived" => m.survived += 1,
                    "invalid" => m.invalid += 1,
                    "timeout" => m.timeout += 1,
                    _ => m.never_run += 1,
                }
                m.mutants.push(o);
            }
        }
        report.models.push(m);
    }
    report
}

/// The mutants of the bodies the model checks: of the actions of its
/// specification it takes, or of its contract's function; of each function
/// they apply, transitively, and each its calls are taken by the contract
/// of. Not of an opaque function, whose body is not read.
fn mutants(doc: &Document, value: &Value, model: &Model) -> Vec<Mutant> {
    let mut bodies: Vec<(String, String, Value, usize, usize)> = Vec::new();
    let at = |v: &Value| (v["at"][0].as_u64().unwrap_or(0) as usize, v["at"][1].as_u64().unwrap_or(0) as usize);
    if let Some(q) = &model.spec
        && let Some(s) = doc.specs.iter().position(|s| &s.qualname == q)
    {
        for (a, action) in doc.specs[s].actions.iter().enumerate() {
            let v = &value["specs"][s]["actions"][a];
            if action.body.is_some() && model.actions.contains(&action.name) {
                let (file, line) = at(v);
                bodies.push((action.name.clone(), format!("/specs/{s}/actions/{a}/body"), v["returns"].clone(), file, line));
            }
        }
    }
    let mut functions: Vec<String> = model.contract.iter().cloned().collect();
    functions.extend(model.by_contract.iter().map(|c| c.function.clone()));
    let mut k = 0;
    let mut pointers: Vec<(String, String)> = bodies.iter().map(|b| (b.0.clone(), b.1.clone())).collect();
    while k < functions.len() || !pointers.is_empty() {
        // what each body applies, a function of its own in turn
        for (_, p) in std::mem::take(&mut pointers) {
            let mut applied = Vec::new();
            applies(value.pointer(&p).unwrap_or(&Value::Null), &mut applied);
            for q in applied {
                if !functions.contains(&q) {
                    functions.push(q);
                }
            }
        }
        while k < functions.len() {
            let q = &functions[k];
            k += 1;
            let Some(f) = doc.functions.iter().position(|f| &f.qualname == q) else { continue };
            if doc.functions[f].opaque || doc.functions[f].body.is_none() {
                continue;
            }
            let v = &value["functions"][f];
            let (file, line) = at(v);
            let pointer = format!("/functions/{f}/body");
            bodies.push((doc.functions[f].name.clone(), pointer.clone(), v["returns"].clone(), file, line));
            pointers.push((doc.functions[f].name.clone(), pointer));
        }
    }
    let mut out = Vec::new();
    for (action, pointer, returns, file, line) in bodies {
        let mut planter = Planter { doc, action: &action, returns: &returns, file, out: &mut out };
        if let Some(Value::Array(stmts)) = value.pointer(&pointer) {
            planter.stmts(&pointer, stmts, line);
        }
    }
    out
}

/// The functions an IR node applies, by qualified name.
fn applies(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if m.get("k").and_then(Value::as_str) == Some("apply")
                && let Some(f) = m.get("function").and_then(Value::as_str)
            {
                out.push(f.into());
            }
            m.values().for_each(|x| applies(x, out));
        }
        Value::Array(xs) => xs.iter().for_each(|x| applies(x, out)),
        _ => {}
    }
}

struct Planter<'a> {
    doc: &'a Document,
    action: &'a str,
    returns: &'a Value,
    file: usize,
    out: &'a mut Vec<Mutant>,
}

impl Planter<'_> {
    fn plant(&mut self, operator: &'static str, pointer: String, with: Option<Value>, line: usize, before: String, after: String) {
        let file = self.doc.files.get(self.file).map(|f| relative(Path::new(f))).unwrap_or_default();
        self.out.push(Mutant { pointer, with, file, line, action: self.action.into(), operator, before, after });
    }

    fn stmts(&mut self, pointer: &str, stmts: &[Value], line: usize) {
        for (i, s) in stmts.iter().enumerate() {
            self.stmt(&format!("{pointer}/{i}"), s, line);
        }
    }

    fn stmt(&mut self, p: &str, s: &Value, line: usize) {
        let line = s["at"][1].as_u64().map_or(line, |l| l as usize);
        let k = s["k"].as_str().unwrap_or("");
        let shown = self.show_stmt(s);
        if !matches!(k, "break" | "continue") {
            self.plant("delete", p.into(), None, line, shown.clone(), "(deleted)".into());
        }
        match k {
            "if" | "while" | "assert" => {
                let cond = &s["cond"];
                if k == "if" {
                    let not = json!({"k": "op", "op": "not", "args": [cond.clone()]});
                    let (before, after) = (self.show(cond), self.show(&not));
                    self.plant("condition", format!("{p}/cond"), Some(not), line, before, after);
                }
                self.expr(&format!("{p}/cond"), cond, line);
            }
            "return" => {
                let v = &s["value"];
                if !v.is_null() {
                    let zero = v["k"] == "lit" && v["v"] == 0;
                    let other = match self.returns["t"].as_str() {
                        Some("bool") => Some(json!({"k": "op", "op": "not", "args": [v.clone()]})),
                        Some("int") => Some(json!({"k": "lit", "v": if zero { 1 } else { 0 }})),
                        _ => None,
                    };
                    if let Some(other) = other {
                        let (before, after) = (shown.clone(), format!("return {}", self.show(&other)));
                        self.plant("return", format!("{p}/value"), Some(other), line, before, after);
                    }
                    self.expr(&format!("{p}/value"), v, line);
                }
            }
            "assign" => self.expr(&format!("{p}/value"), &s["value"], line),
            "case" => self.expr(&format!("{p}/of"), &s["of"], line),
            "for" => self.expr(&format!("{p}/over"), &s["over"], line),
            _ => {}
        }
        for key in ["then", "else", "body", "otherwise"] {
            if let Value::Array(body) = &s[key] {
                self.stmts(&format!("{p}/{key}"), body, line);
            }
        }
        if let Value::Array(arms) = &s["arms"] {
            for (i, arm) in arms.iter().enumerate() {
                if let Value::Array(body) = &arm["body"] {
                    self.stmts(&format!("{p}/arms/{i}/body"), body, line);
                }
            }
        }
    }

    fn expr(&mut self, p: &str, e: &Value, line: usize) {
        let Value::Object(m) = e else {
            if let Value::Array(xs) = e {
                for (i, x) in xs.iter().enumerate() {
                    self.expr(&format!("{p}/{i}"), x, line);
                }
            }
            return;
        };
        match m.get("k").and_then(Value::as_str) {
            Some("lit") => {
                if let Some(i) = m.get("v").and_then(Value::as_i64) {
                    let mut planted = |n: i64| {
                        let with = json!({"k": "lit", "v": n});
                        self.plant("integer", p.into(), Some(with), line, i.to_string(), n.to_string());
                    };
                    planted(i + 1);
                    if i > 0 {
                        planted(i - 1);
                    }
                }
            }
            Some("op") => {
                let op = m.get("op").and_then(Value::as_str).unwrap_or("");
                let swap = match op {
                    "int.add" => Some(("arithmetic", "int.sub")),
                    "int.sub" => Some(("arithmetic", "int.add")),
                    "int.lt" => Some(("comparison", "int.le")),
                    "int.le" => Some(("comparison", "int.lt")),
                    "int.gt" => Some(("comparison", "int.ge")),
                    "int.ge" => Some(("comparison", "int.gt")),
                    "eq" => Some(("comparison", "ne")),
                    "ne" => Some(("comparison", "eq")),
                    "and" => Some(("boolean", "or")),
                    "or" => Some(("boolean", "and")),
                    _ => None,
                };
                if let Some((operator, new)) = swap {
                    let mut with = e.clone();
                    with["op"] = json!(new);
                    let (before, after) = (self.show(e), self.show(&with));
                    self.plant(operator, p.into(), Some(with), line, before, after);
                }
            }
            _ => {}
        }
        for (key, x) in m {
            if key != "at" && matches!(x, Value::Object(_) | Value::Array(_)) {
                self.expr(&format!("{p}/{key}"), x, line);
            }
        }
    }

    /// An IR statement, as its source language would write it, about.
    fn show_stmt(&self, s: &Value) -> String {
        let e = |k: &str| self.show(&s[k]);
        match s["k"].as_str().unwrap_or("") {
            "assign" => match s["var"].as_str() {
                Some(v) => format!("{} = {}", self.show(&json!({"k": "var", "name": v})), e("value")),
                None => format!("{} = {}", s["local"].as_str().unwrap_or("?"), e("value")),
            },
            "if" => format!("if {} …", e("cond")),
            "while" => format!("while {} …", e("cond")),
            "for" => format!("for {} in {} …", s["var"].as_str().unwrap_or("?"), e("over")),
            "case" => format!("match {} …", e("of")),
            "return" if s["value"].is_null() => "return".into(),
            "return" => format!("return {}", e("value")),
            "assert" => format!("assert {}", e("cond")),
            k => k.into(),
        }
    }

    /// An IR expression, as its source language would write it, about.
    fn show(&self, e: &Value) -> String {
        let python = matches!(self.doc.language, Language::Python);
        let args: Vec<String> = e["args"].as_array().map(|a| a.iter().map(|x| self.show(x)).collect()).unwrap_or_default();
        let infix = |op: &str| args.join(&format!(" {op} "));
        match e["k"].as_str().unwrap_or("") {
            "lit" => match &e["v"] {
                Value::Null => if python { "None" } else { "null" }.into(),
                Value::Bool(b) if python => if *b { "True" } else { "False" }.into(),
                v => v.to_string(),
            },
            "var" => {
                let at = if matches!(self.doc.language, Language::Typescript) { "this." } else { "self." };
                format!("{at}{}{}", e["name"].as_str().unwrap_or("?"), if e["primed"] == true { "'" } else { "" })
            }
            "const" | "param" | "local" => e["name"].as_str().unwrap_or("?").into(),
            "result" => "result".into(),
            "op" => match e["op"].as_str().unwrap_or("") {
                "not" if python => format!("not {}", args.join("")),
                "not" => format!("!{}", args.join("")),
                "and" => infix(if python { "and" } else { "&&" }),
                "or" => infix(if python { "or" } else { "||" }),
                "eq" => infix(if python { "==" } else { "===" }),
                "ne" => infix(if python { "!=" } else { "!==" }),
                "int.add" => infix("+"),
                "int.sub" => infix("-"),
                "int.mul" => infix("*"),
                "int.lt" => infix("<"),
                "int.le" => infix("<="),
                "int.gt" => infix(">"),
                "int.ge" => infix(">="),
                op => format!("{op}({})", args.join(", ")),
            },
            "apply" => {
                let name = e["operator"].as_str().or(e["function"].as_str()).unwrap_or("?");
                format!("{}({})", name.rsplit('.').next().unwrap_or(name), args.join(", "))
            }
            "let" => format!("let {} = {}; {}", e["name"].as_str().unwrap_or("?"), self.show(&e["value"]), self.show(&e["body"])),
            "if" if python => format!("{} if {} else {}", self.show(&e["then"]), self.show(&e["cond"]), self.show(&e["else"])),
            "if" => format!("{} ? {} : {}", self.show(&e["cond"]), self.show(&e["then"]), self.show(&e["else"])),
            k => format!("{k} …"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(language: &str) -> Document {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/ir/door.json")).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        v["language"] = json!(language);
        tanny_ir::parse(&v.to_string()).unwrap()
    }

    fn planted(language: &str, returns: Value, body: Value) -> Vec<Mutant> {
        let doc = doc(language);
        let mut out = Vec::new();
        let mut p = Planter { doc: &doc, action: "act", returns: &returns, file: 0, out: &mut out };
        p.stmts("/body", body.as_array().unwrap(), 7);
        out
    }

    #[test]
    fn each_operator_is_planted() {
        let x = json!({"k": "var", "name": "x"});
        let lt = json!({"k": "op", "op": "int.lt", "args": [x, {"k": "lit", "v": 3}]});
        let both = json!({"k": "op", "op": "and", "args": [lt, {"k": "param", "name": "ok"}]});
        let body = json!([
            {"k": "if", "cond": both, "then": [{"k": "assign", "var": "x", "value": {"k": "lit", "v": 0}}], "else": [{"k": "break"}]},
            {"k": "while", "cond": {"k": "lit", "v": true}, "body": [{"k": "continue"}], "at": [0, 9, 1]},
            {"k": "for", "var": "i", "over": {"k": "local", "name": "xs"}, "body": []},
            {"k": "case", "of": {"k": "local", "name": "v"}, "arms": [{"tag": "A", "binds": [], "body": [{"k": "refuse", "at": null}]}]},
            {"k": "assert", "cond": {"k": "op", "op": "eq", "args": [x, x]}, "at": [0, 11, 1]},
            {"k": "return", "value": {"k": "op", "op": "or", "args": [{"k": "lit", "v": false}, {"k": "result"}]}}
        ]);
        let out = planted("python", json!({"t": "bool"}), body);
        let shown: Vec<String> = out.iter().map(|m| format!("{} {}: {} → {}", m.line, m.operator, m.before, m.after)).collect();
        for want in [
            "7 condition: self.x < 3 and ok → not self.x < 3 and ok",
            "7 boolean: self.x < 3 and ok → self.x < 3 or ok",
            "7 comparison: self.x < 3 → self.x <= 3",
            "7 integer: 3 → 2",
            "7 delete: self.x = 0 → (deleted)",
            "9 delete: while True … → (deleted)",
            "11 comparison: self.x == self.x → self.x != self.x",
            "7 return: return False or result → return not False or result",
            "7 boolean: False or result → False and result",
        ] {
            assert!(shown.iter().any(|s| s == want), "{want} not in {shown:#?}");
        }
        // break and continue are not deleted
        assert!(!shown.iter().any(|s| s.contains("break") || s.contains("continue")), "{shown:#?}");
        // each mutant planted where it says
        let doc: Value = json!({"body": [{"k": "if", "cond": {"k": "lit", "v": 1}, "then": [], "else": []}, {"k": "break"}]});
        let delete = Mutant {
            pointer: "/body/0".into(),
            with: None,
            file: String::new(),
            line: 0,
            action: String::new(),
            operator: "delete",
            before: String::new(),
            after: String::new(),
        };
        assert_eq!(delete.planted(&doc)["body"], json!([{"k": "break"}]));
        let one = Mutant { pointer: "/body/0/cond/v".into(), with: Some(json!(2)), ..delete };
        assert_eq!(one.planted(&doc)["body"][0]["cond"]["v"], 2);
    }

    #[test]
    fn an_int_return_becomes_zero_or_one() {
        let out = planted("typescript", json!({"t": "int"}), json!([{"k": "return", "value": {"k": "lit", "v": 0}}]));
        assert!(out.iter().any(|m| m.operator == "return" && m.after == "return 1"));
        let out = planted("typescript", json!({"t": "int"}), json!([{"k": "return", "value": {"k": "param", "name": "n"}}]));
        assert!(out.iter().any(|m| m.operator == "return" && m.after == "return 0"));
        let out = planted("typescript", json!({"t": "none"}), json!([{"k": "return", "value": null}]));
        assert_eq!(out.iter().map(|m| m.before.as_str()).collect::<Vec<_>>(), ["return"]);
    }

    #[test]
    fn expressions_are_shown_as_their_language_writes_them() {
        let e = |k: &str, rest: Value| {
            let mut v = rest;
            v["k"] = json!(k);
            v
        };
        let a = json!({"k": "param", "name": "a"});
        let b = json!({"k": "const", "name": "B"});
        let op = |o: &str, args: Value| e("op", json!({"op": o, "args": args}));
        for (language, cases) in [
            (
                "python",
                vec![
                    (e("lit", json!({"v": null})), "None"),
                    (e("lit", json!({"v": true})), "True"),
                    (op("not", json!([a])), "not a"),
                    (op("ne", json!([a, b])), "a != B"),
                    (e("var", json!({"name": "n", "primed": true})), "self.n'"),
                    (e("if", json!({"cond": a, "then": b, "else": a})), "B if a else a"),
                ],
            ),
            (
                "typescript",
                vec![
                    (e("lit", json!({"v": null})), "null"),
                    (e("lit", json!({"v": false})), "false"),
                    (op("not", json!([a])), "!a"),
                    (op("and", json!([a, b])), "a && B"),
                    (op("or", json!([a, b])), "a || B"),
                    (op("eq", json!([a, b])), "a === B"),
                    (op("ne", json!([a, b])), "a !== B"),
                    (e("var", json!({"name": "n"})), "this.n"),
                    (e("if", json!({"cond": a, "then": b, "else": a})), "a ? B : a"),
                ],
            ),
            (
                "rust",
                vec![
                    (e("var", json!({"name": "n"})), "self.n"),
                    (op("int.mul", json!([a, b])), "a * B"),
                    (op("int.le", json!([a, b])), "a <= B"),
                    (op("int.gt", json!([a, b])), "a > B"),
                    (op("int.ge", json!([a, b])), "a >= B"),
                    (op("seq.len", json!([a])), "seq.len(a)"),
                    (e("apply", json!({"function": "m.bump", "args": [a]})), "bump(a)"),
                    (e("let", json!({"name": "x", "value": a, "body": b})), "let x = a; B"),
                    (e("result", json!({})), "result"),
                    (e("tuple", json!({"items": []})), "tuple …"),
                ],
            ),
        ] {
            let d = doc(language);
            let p = Planter { doc: &d, action: "", returns: &Value::Null, file: 0, out: &mut Vec::new() };
            for (expr, want) in cases {
                assert_eq!(p.show(&expr), want, "{language}");
            }
            let stmts = [
                (json!({"k": "assign", "local": "t", "value": a}), "t = a"),
                (json!({"k": "for", "var": "i", "over": a, "body": []}), "for i in a …"),
                (json!({"k": "case", "of": a, "arms": []}), "match a …"),
                (json!({"k": "assert", "cond": a, "at": [0, 1, 1]}), "assert a"),
                (json!({"k": "refuse", "at": null}), "refuse"),
            ];
            for (s, want) in stmts {
                assert_eq!(p.show_stmt(&s), want, "{language}");
            }
        }
    }
}
