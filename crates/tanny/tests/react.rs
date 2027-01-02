//! `tanny check --plain` of a TSX button: the count one click commits, as
//! React.tla says, and what it refuses to read (docs/react.md).

use std::path::Path;
use std::process::Command;

/// `tanny check --plain` of `source`, in a directory where React of `version` is installed.
fn check(version: &str, source: &str) -> (i32, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let front_end = root.join("tests/temporal-typing/typescript/dist/src/cli.js");
    assert!(front_end.exists(), "build the TypeScript front-end first: make frontend");
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("node_modules/react")).unwrap();
    std::fs::write(dir.path().join("node_modules/react/package.json"), format!(r#"{{"version": "{version}"}}"#)).unwrap();
    std::fs::write(dir.path().join("Button.tsx"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "--plain", "Button.tsx"])
        .env("TANNY_TYPESCRIPT", front_end)
        .current_dir(dir.path())
        .output()
        .unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

const BUTTON: &str = r#"import { useState } from "react";

export function Button() {
  const [count, setCount] = useState(0);
  return <button onClick={() => { CLICK }}>{count}</button>;
}
"#;

fn click(version: &str, calls: &str) -> (i32, String) {
    check(version, &BUTTON.replace("CLICK", calls))
}

#[test]
fn a_click_that_sets_the_count_of_its_render_twice_commits_one_and_two_updaters_commit_two() {
    for version in ["18.3.1", "19.3.1"] {
        let (code, out) = click(version, "setCount(count + 1); setCount(count + 1);");
        assert_eq!(code, 0, "{out}");
        assert_eq!(out, format!("PASS Button.tsx::Button  react {version}; 4 states; click commits count = 1\n"));
        let (code, out) = click(version, "setCount((c) => c + 1); setCount((c) => c + 1);");
        assert_eq!(code, 0, "{out}");
        assert!(out.contains(&format!("PASS Button.tsx::Button  react {version}; 4 states; click commits count = 2\n")), "{out}");
    }
}

#[test]
fn the_last_update_of_a_click_wins_over_the_ones_before() {
    let (_, out) = click("19.3.1", "setCount((c) => c + 10); setCount(count - 3); setCount((c) => c - 1);");
    assert!(out.contains("click commits count = -4\n"), "{out}");
}

#[test]
fn a_react_that_react_tla_is_not_tested_against_is_an_error_that_names_it() {
    for version in ["17.0.2", "19.0.0", "18.3.0"] {
        let (code, out) = click(version, "setCount(count + 1);");
        assert_eq!(code, 2, "{out}");
        assert_eq!(
            out,
            format!(
                "ERROR Button.tsx::Button  unsupported-react: Button.tsx:1: react {version} is not modelled: React.tla is tested against 18.3.1 and 19.3.1\n"
            )
        );
    }
}

#[test]
fn a_react_that_is_not_installed_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Button.tsx");
    std::fs::write(&source, BUTTON.replace("CLICK", "setCount(1);")).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "--plain"])
        .arg(&source)
        .env("TANNY_TYPESCRIPT", root.join("tests/temporal-typing/typescript/dist/src/cli.js"))
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.contains("unresolved-import: ") && out.contains("react is not installed: no node_modules/react above the file"), "{out}");
}

/// The refusal of a component: its line and what is not read.
fn refused(source: &str) -> String {
    let (code, out) = check("19.3.1", source);
    assert_eq!(code, 2, "{out}");
    out
}

#[test]
fn what_a_component_does_beyond_its_state_and_its_button_is_refused_with_its_line() {
    let cases = [
        ("useEffect(() => {}, []);", "Button.tsx:5: the hook useEffect is not read: only useState is"),
        ("const [other, setOther] = useState(1);", "Button.tsx:5: a second useState is not read: a component has one state"),
        (
            "console.log(count);",
            "Button.tsx:5: console.log(count) is not read: a component is its useState, its handlers and the button it returns",
        ),
    ];
    for (extra, message) in cases {
        let source = BUTTON.replace("  return", &format!("  {extra}\n  return")).replace("CLICK", "setCount(1);");
        let out = refused(&source);
        assert!(out.starts_with("ERROR Button.tsx::Button  unsupported: ") && out.contains(message), "{out}");
    }
}

#[test]
fn what_a_click_does_beyond_calling_the_setter_is_refused_with_its_line() {
    let cases = [
        ("setCount(count * 2);", "count * 2 is not read: a whole number, the state, + and - are"),
        ("setCount(count + other);", "other is not read"),
        ("setCount(c => c + count);", "count is captured by an updater: write the updater's argument"),
        ("console.log(count);", "console.log(count) is not read: a handler calls setCount(...) and nothing else"),
        ("if (count < 3) setCount(1);", "is not read: a handler calls setCount(...) and nothing else"),
        ("setCount(1, 2);", "a handler calls setCount(...) and nothing else"),
        ("setCount(count + 2.5);", "2.5 is not read"),
    ];
    for (calls, message) in cases {
        let out = click("19.3.1", calls);
        assert_eq!(out.0, 2, "{}", out.1);
        assert!(out.1.starts_with("ERROR Button.tsx::Button  unsupported: Button.tsx:5: ") && out.1.contains(message), "{}", out.1);
    }
}

/// A component, with `extra` before its return and `handler` as its onClick.
fn with(extra: &str, handler: &str) -> String {
    BUTTON.replace("  return", &format!("  {extra}\n  return")).replace("() => { CLICK }", handler)
}

#[test]
fn a_parameter_of_the_handler_is_not_the_state_or_its_setter() {
    let cases = [
        // the review's: the parameter is the click event
        ("(setCount) => setCount(1)", "setCount is bound by the function, not the setter: a call of it is not read"),
        ("(count) => setCount(count + 1)", "count is bound by the function, not the state: its value is not read"),
        ("(e) => setCount(e)", "e is bound by the function, not the state: its value is not read"),
        // the parameter of the updater, and the handler's hidden by it
        ("(count) => setCount((c) => c + count)", "count is bound by the function, not the state: its value is not read"),
        ("function setCount() { setCount(1); }", "setCount is bound by the function, not the setter: a call of it is not read"),
        // declared in the handler, in a block
        ("() => { const setCount = () => {}; setCount(1); }", "setCount is declared in the handler"),
        ("() => { { let count = 5; setCount(count); } }", "count is declared in the handler"),
        ("() => { try { setCount(1); } catch (count) {} }", "count is declared in the handler"),
        // destructured, or with a default value
        ("({ setCount }) => setCount(1)", "a destructured parameter is not read"),
        ("(e, by = 2) => setCount(by)", "the default value of by is not read"),
    ];
    for (handler, message) in cases {
        for version in ["18.3.1", "19.3.1"] {
            let (code, out) = check(version, &with("", handler));
            assert_eq!(code, 2, "{handler}: {out}");
            assert!(out.starts_with("ERROR Button.tsx::Button  unsupported: Button.tsx:") && out.contains(message), "{handler}: {out}");
        }
    }
}

#[test]
fn a_parameter_that_hides_the_state_or_its_setter_and_is_not_used_does_not_change_the_click() {
    for handler in [
        "(count) => setCount(3)",
        "(setCount) => {}",
        "() => setCount((count) => count + 2)",
        "() => setCount(function (setCount) { return setCount - 1; })",
    ] {
        let (code, out) = check("19.3.1", &with("", handler));
        assert_eq!(code, 0, "{handler}: {out}");
        assert!(out.starts_with("PASS Button.tsx::Button  react 19.3.1; "), "{handler}: {out}");
    }
}

#[test]
fn a_name_the_component_declares_again_is_not_the_one_use_state_gives() {
    let cases = [
        ("function useState(x: number) { return [x + 10, () => {}]; }", "useState is declared again in the component"),
        ("function setCount() {}", "setCount is declared again in the component"),
        ("const count = () => {};", "count is declared again in the component"),
        ("const click = () => setCount(1); function click() {}", "click is declared twice in the component"),
    ];
    for (extra, message) in cases {
        let out = refused(&with(extra, "() => setCount(1)"));
        assert!(out.contains(message), "{extra}: {out}");
    }
    let out = refused(&BUTTON.replace("const [count, setCount]", "const [count, count]").replace("CLICK", ""));
    assert!(out.contains("count names both the state and its setter"), "{out}");
    let out = refused(&BUTTON.replace("import { useState }", "import type { useState }").replace("CLICK", ""));
    assert!(out.contains(r#"useState is not imported from "react""#), "{out}");
}

#[test]
fn a_button_with_more_than_an_onclick_and_its_count_is_refused() {
    let out = refused(&BUTTON.replace("CLICK", "setCount(1);").replace("<button onClick", "<button disabled={count > 3} onClick"));
    assert!(out.contains("Button.tsx:5: disabled={count > 3} is not read: a button has an onClick and nothing else"), "{out}");
    let out = refused(&BUTTON.replace("CLICK", "setCount(1);").replace("{count}</button>", "<b>{count}</b></button>"));
    assert!(out.contains("<b>{count}</b> is not read: a button holds text and {count}"), "{out}");
    let out = refused(&BUTTON.replace("CLICK", "setCount(1);").replace("<button", "<a").replace("</button>", "</a>"));
    assert!(out.contains("<a> is not read: a component returns a <button>"), "{out}");
}

#[test]
fn a_component_with_props_or_no_use_state_is_refused() {
    let out = refused(&BUTTON.replace("Button()", "Button(props: { by: number })").replace("CLICK", "setCount(1);"));
    assert!(out.contains("props are not read: a component takes no argument"), "{out}");
    let out = refused("import { useState } from \"react\";\nexport function Label() { return <button onClick={() => {}}>x</button>; }\n");
    assert!(out.contains("Label has no useState: there is no state to set"), "{out}");
    let out = refused(&BUTTON.replace("import { useState }", "import { useMemo }").replace("CLICK", "setCount(1);"));
    assert!(out.contains(r#"useState is not imported from "react""#), "{out}");
}

#[test]
fn each_component_of_a_file_has_its_verdict() {
    let source = format!(
        "{}\n{}",
        BUTTON.replace("CLICK", "setCount(count + 1);"),
        BUTTON.replace("Button", "Other").replace("import { useState } from \"react\";", "").replace("CLICK", "setCount(c => c + 2);")
    );
    let (code, out) = check("18.3.1", &source);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Button.tsx::Button  react 18.3.1; 4 states; click commits count = 1\n"), "{out}");
    assert!(out.contains("Button.tsx::Other  react 18.3.1; 4 states; click commits count = 2\n"), "{out}");
}

#[test]
fn inferred_shows_what_was_read_before_the_verdict() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("node_modules/react")).unwrap();
    std::fs::write(dir.path().join("node_modules/react/package.json"), r#"{"version": "19.3.1"}"#).unwrap();
    std::fs::write(dir.path().join("Button.tsx"), BUTTON.replace("CLICK", "setCount(count + 1); setCount(c => c + 1);")).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "--plain", "--inferred", "Button.tsx"])
        .env("TANNY_TYPESCRIPT", root.join("tests/temporal-typing/typescript/dist/src/cli.js"))
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Button.tsx::Button reads
  react 19.3.1
  state count = 0
  event click at line 5
    update line 5: setCount(count + 1), a value of the render
    update line 5: setCount(c => c + 1), an update applied to the queue
PASS Button.tsx::Button  react 19.3.1; 4 states; click commits count = 2
"
    );
}
