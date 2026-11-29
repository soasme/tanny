use manyan::{Options, Status, Value, check};

const DIE_HARD: &str = r#"---- MODULE DieHard ----
EXTENDS Naturals
VARIABLES small, big
Init == small = 0 /\ big = 0
Min(m, n) == IF m < n THEN m ELSE n
Next == \/ small' = 3 /\ big' = big
        \/ big' = 5 /\ small' = small
        \/ small' = 0 /\ big' = big
        \/ big' = 0 /\ small' = small
        \/ small' = small - Min(small, 5 - big) /\ big' = big + Min(small, 5 - big)
        \/ big' = big - Min(big, 3 - small) /\ small' = small + Min(big, 3 - small)
NotSolved == big /= 4
====
"#;

#[test]
fn a_violation_comes_back_as_values() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("DieHard.tla"), DIE_HARD).unwrap();
    std::fs::write(dir.path().join("DieHard.cfg"), "INIT Init\nNEXT Next\nINVARIANT NotSolved\n").unwrap();
    let outcome = check(&dir.path().join("DieHard"), &Options::default()).unwrap();
    assert_eq!(outcome.status, Status::Safety, "{}", outcome.output);
    assert_eq!(outcome.violated, ["NotSolved"]);
    assert_eq!(outcome.states.last().unwrap().field("big"), Some(&Value::Int(4)));
    assert!(outcome.output.contains("Invariant NotSolved is violated"));

    // a second check in the process is as the first
    let again = check(&dir.path().join("DieHard"), &Options::default()).unwrap();
    assert_eq!(again.states, outcome.states);
}
