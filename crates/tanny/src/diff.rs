//! `tanny diff`: what a later report checks less than an earlier one.
//!
//! A specification can be weakened and still PASS: a domain with fewer
//! values, a state constraint, a symmetry, a model deleted, a line of an
//! action no state runs, an opaque function trusted, a clause dropped,
//! edited or narrowed, deadlock no longer checked. Each is named here, so
//! that a review sees it.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;
use tanny_cli::DiffArgs;

use crate::check::Checked;
use crate::clauses::Clause;

#[derive(Deserialize)]
struct Report {
    verdicts: Vec<Verdict>,
}

#[derive(Deserialize)]
struct Verdict {
    file: String,
    model: String,
    verdict: String,
    warnings: Vec<String>,
    checked: Option<Checked>,
}

pub fn diff(args: &DiffArgs) -> ExitCode {
    let (base, head) = match (read(&args.base), read(&args.head)) {
        (Ok(b), Ok(h)) => (b, h),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let found = weakened(&base, &head);
    for line in &found {
        println!("{line}");
    }
    if found.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

fn read(path: &Path) -> Result<Report, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: not a tanny check --json report: {e}", path.display()))
}

/// Each way a model that passed in `base` is checked less in `head`.
fn weakened(base: &Report, head: &Report) -> Vec<String> {
    let mut out = Vec::new();
    for b in base.verdicts.iter().filter(|b| b.verdict == "PASS") {
        let id = format!("{}::{}", b.file, b.model);
        let Some(h) = head.verdicts.iter().find(|h| h.file == b.file && h.model == b.model) else {
            out.push(format!("{id}  no longer checked"));
            continue;
        };
        if h.verdict != "PASS" {
            out.push(format!("{id}  PASS before, {} now", h.verdict));
            continue;
        }
        for w in h.warnings.iter().filter(|w| !b.warnings.contains(w)) {
            out.push(format!("{id}  warns {w}"));
        }
        let (Some(bc), Some(hc)) = (&b.checked, &h.checked) else { continue };
        let gone = match (&bc.clauses, &hc.clauses) {
            (Some(before), Some(now)) => gone(before, now),
            _ => Vec::new(),
        };
        for (param, values) in &bc.domains {
            match hc.domains.get(param) {
                // of an action no longer taken, or a function no longer called by its contract
                None if param.rsplit_once('.').is_some_and(|(of, _)| gone.iter().any(|g| g == of || g.ends_with(&format!(".{of}")))) => {}
                None => out.push(format!("{id}  {param} has no domain now")),
                Some(now) => {
                    let lost: Vec<&str> = values.iter().filter(|v| !now.contains(v)).map(String::as_str).collect();
                    if !lost.is_empty() {
                        out.push(format!("{id}  {param} lost {}", lost.join(", ")));
                    }
                }
            }
        }
        if hc.bounded && !bc.bounded {
            out.push(format!("{id}  bounded by state_constraint now"));
        }
        for s in hc.symmetry.iter().filter(|s| !bc.symmetry.contains(s)) {
            out.push(format!("{id}  symmetry of {s} now"));
        }
        for f in hc.trusted.iter().filter(|f| !bc.trusted.contains(f)) {
            out.push(format!("{id}  trusts {f} now"));
        }
        // more lines unrun: those unrun before, as numbered, are not named
        // again; an edit that only moves lines names none
        let new: Vec<&str> = hc.unreached.iter().filter(|l| !bc.unreached.contains(l)).map(String::as_str).collect();
        if hc.unreached.len() > bc.unreached.len() && !new.is_empty() {
            out.push(format!("{id}  never runs {} now", new.join(", ")));
        }
        // a constant gone from the specification: its clauses are named
        for (name, value) in &bc.constants {
            if hc.constants.get(name).is_some_and(|now| now != value) {
                out.push(format!("{id}  changes constant {name}"));
            }
        }
        if bc.check_deadlock == Some(true) && hc.check_deadlock == Some(false) {
            out.push(format!("{id}  deadlock unchecked now"));
        }
        // a report of Tanny 0.7.0 or older has no clauses: none is named
        if let (Some(before), Some(now)) = (&bc.clauses, &hc.clauses) {
            out.extend(changed(before, now, &hc.trusted).into_iter().map(|c| format!("{id}  {c}")));
        }
    }
    out
}

/// Each clause dropped or edited, and each added that narrows what is
/// checked, as a `Requires` does; one gone that narrowed it is not named.
/// Clauses are matched by kind, name and what they belong to, then by
/// digest: of two `Requires` of an action, one edited is a change. A
/// clause renamed, its digest now another name's of the same kind and
/// owner, is the same clause.
fn changed(before: &[Clause], now: &[Clause], trusted: &[String]) -> Vec<String> {
    type Key<'a> = (&'a str, Option<&'a str>, Option<&'a str>);
    let mut groups: BTreeMap<Key, (Vec<&str>, Vec<&str>, &Clause)> = BTreeMap::new();
    for (i, cs) in [before, now].into_iter().enumerate() {
        for c in cs {
            let g = groups.entry((&c.kind, c.of.as_deref(), c.name.as_deref())).or_insert((Vec::new(), Vec::new(), c));
            if i == 0 { &mut g.0 } else { &mut g.1 }.push(&c.digest);
        }
    }
    // a digest gone from one name and new under another of the same kind and
    // owner: a rename, which checks no less, taken out of both
    let renamed: Vec<(Key, &str)> = groups
        .iter()
        .filter(|(k, _)| k.2.is_some())
        .flat_map(|(k, (b, h, _))| b.iter().filter(|d| !h.contains(d)).map(|d| (*k, *d)))
        .collect();
    for (from, d) in renamed {
        let to = groups
            .iter()
            .find(|(k, (b, h, _))| k.0 == from.0 && k.1 == from.1 && k.2.is_some() && k.2 != from.2 && h.contains(&d) && !b.contains(&d));
        if let Some((&to, _)) = to {
            groups.get_mut(&from).expect("grouped").0.retain(|x| *x != d);
            groups.get_mut(&to).expect("grouped").1.retain(|x| *x != d);
        }
    }
    let gone = gone(before, now);
    let mut out = Vec::new();
    for (b, h, c) in groups.values() {
        if c.of.as_ref().is_some_and(|of| gone.contains(of)) {
            continue;
        }
        match (more(b, h), more(h, b)) {
            (true, true) => out.push(format!("changes {}", c.shown("of"))),
            (true, false) if !c.narrows(trusted) => out.push(format!("drops {}", c.shown("of"))),
            // a new state_constraint is named as the search bounded
            (false, true) if c.narrows(trusted) && c.kind != "state_constraint" => out.push(format!("adds {}", c.shown("to"))),
            _ => {}
        }
    }
    out
}

/// What is gone, and its clauses with it, not each named: an action no
/// longer taken (`drops action` names it), and a function none of whose
/// clauses is left, whose calls are gone or taken by its body: neither
/// checks less.
fn gone(before: &[Clause], now: &[Clause]) -> Vec<String> {
    let taken = |cs: &[Clause], a: &str| cs.iter().any(|c| c.kind == "action" && c.name.as_deref() == Some(a));
    let owns = |cs: &[Clause], f: &str| cs.iter().any(|c| c.of.as_deref() == Some(f));
    let actions = before.iter().filter(|c| c.kind == "action").filter_map(|c| c.name.clone()).filter(|a| !taken(now, a));
    let functions = before.iter().filter_map(|c| c.of.clone()).filter(|f| !taken(before, f) && !owns(now, f));
    let mut out: Vec<String> = actions.chain(functions).collect();
    out.sort();
    out.dedup();
    out
}

/// Whether `a` has a digest `b` has not.
fn more(a: &[&str], b: &[&str]) -> bool {
    a.iter().any(|d| !b.contains(d))
}
