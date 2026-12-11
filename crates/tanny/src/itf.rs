//! A FAIL's trace in ITF, the Informal Trace Format of Apalache and Quint
//! (Apalache's ADR-015): each state its variables, and, as Quint's `--mbt`
//! writes them, the action taken into it and the arguments it was taken
//! with, for a model-based test to drive the implementation by.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::check::Verdict;

/// Write each FAIL whose steps are IR values to `dir`, made if missing.
pub fn write_all(dir: &Path, verdicts: &[Verdict]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for v in verdicts.iter().filter(|v| v.verdict == "FAIL" && !v.steps.is_empty()) {
        let stem = Path::new(&v.file).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
        let text = serde_json::to_string_pretty(&trace(v)).expect("json");
        std::fs::write(dir.join(format!("{stem}.{}.itf.json", v.model)), text + "\n")?;
    }
    Ok(())
}

/// The verdict's steps as an ITF trace.
pub fn trace(v: &Verdict) -> Value {
    let mut vars: Vec<String> = v.steps.first().map(|s| s.state.keys().cloned().collect()).unwrap_or_default();
    vars.extend(["mbt::actionTaken".into(), "mbt::nondetPicks".into()]);
    let states: Vec<Value> = v
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut state = Map::new();
            state.insert("#meta".into(), json!({ "index": i }));
            for (k, x) in &s.state {
                state.insert(k.clone(), value(x));
            }
            state.insert("mbt::actionTaken".into(), json!(s.action.as_deref().unwrap_or("init")));
            // as Quint: every parameter, None where this step picked none
            let picks: Map<String, Value> = v
                .params
                .iter()
                .map(|p| {
                    let pick = s.args.get(p).map_or(json!({ "tag": "None", "value": {} }), |x| json!({ "tag": "Some", "value": value(x) }));
                    (p.clone(), pick)
                })
                .collect();
            state.insert("mbt::nondetPicks".into(), Value::Object(picks));
            Value::Object(state)
        })
        .collect();
    let failed = [v.kind.as_deref(), v.name.as_deref()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let mut out = json!({
        "#meta": {
            "format": "ITF",
            "format-description": "https://apalache-mc.org/docs/adr/015adr-trace.html",
            "source": v.file,
            "description": format!("tanny check: {}::{} FAIL {failed}", v.file, v.model),
        },
        "vars": vars,
        "states": states,
    });
    if let Some(l) = v.loop_to {
        out["loop"] = json!(l - 1);
    }
    out
}

/// An IR value (temporal-typing docs/ir.md §2) as an ITF value: an integer
/// a `#bigint`, a tuple, set and map `#tup`, `#set` and `#map`, a sequence a
/// list, a model value its name, and None and a variant as Quint writes a
/// sum type, `{"tag": ..., "value": ...}`, the value `{}` where it has none.
fn value(v: &Value) -> Value {
    let all = |xs: &Value| Value::Array(xs.as_array().map_or(Vec::new(), |xs| xs.iter().map(value).collect()));
    match v {
        Value::Null => json!({ "tag": "None", "value": {} }),
        Value::Number(n) => json!({ "#bigint": n.to_string() }),
        Value::Object(o) if o.len() == 1 => {
            let (kind, x) = o.iter().next().expect("one");
            match kind.as_str() {
                "tuple" => json!({ "#tup": all(x) }),
                "seq" => all(x),
                "set" => json!({ "#set": all(x) }),
                "map" => {
                    let pairs = x.as_array().map_or(Vec::new(), |ps| ps.iter().map(all).collect());
                    json!({ "#map": pairs })
                }
                "model" => x.get(1).cloned().unwrap_or(Value::Null),
                "variant" => {
                    let args = x.get(1).and_then(Value::as_array).cloned().unwrap_or_default();
                    let inner = match args.len() {
                        0 => json!({}),
                        1 => value(&args[0]),
                        _ => json!({ "#tup": all(&Value::Array(args)) }),
                    };
                    json!({ "tag": x.get(0).cloned().unwrap_or(Value::Null), "value": inner })
                }
                _ => v.clone(),
            }
        }
        _ => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::value;

    #[test]
    fn each_ir_value_as_itf_writes_it() {
        let cases = [
            (json!(3), json!({ "#bigint": "3" })),
            (json!(true), json!(true)),
            (json!("a"), json!("a")),
            (json!(null), json!({ "tag": "None", "value": {} })),
            (json!({ "tuple": [1, "a"] }), json!({ "#tup": [{ "#bigint": "1" }, "a"] })),
            (json!({ "seq": [1] }), json!([{ "#bigint": "1" }])),
            (json!({ "set": [] }), json!({ "#set": [] })),
            (json!({ "map": [[1, { "seq": [] }]] }), json!({ "#map": [[{ "#bigint": "1" }, []]] })),
            (json!({ "model": ["specs.Proc", "p1"] }), json!("p1")),
            (json!({ "variant": ["Idle", []] }), json!({ "tag": "Idle", "value": {} })),
            (json!({ "variant": ["Busy", [2]] }), json!({ "tag": "Busy", "value": { "#bigint": "2" } })),
            (
                json!({ "variant": ["Pair", [1, 2]] }),
                json!({ "tag": "Pair", "value": { "#tup": [{ "#bigint": "1" }, { "#bigint": "2" }] } }),
            ),
        ];
        for (ir, itf) in cases {
            assert_eq!(value(&ir), itf, "{ir}");
        }
    }
}
