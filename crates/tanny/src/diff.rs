//! `tanny diff`: what a later report checks less than an earlier one.
//!
//! A specification can be weakened and still PASS: a domain with fewer
//! values, a state constraint, a symmetry, a model deleted, a line of an
//! action no state runs, an opaque function trusted. Each is named here,
//! so that a review sees it.

use std::path::Path;
use std::process::ExitCode;

use serde::Deserialize;
use tanny_cli::DiffArgs;

use crate::check::Checked;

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
        for (param, values) in &bc.domains {
            match hc.domains.get(param) {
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
    }
    out
}
