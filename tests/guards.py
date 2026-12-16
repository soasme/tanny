"""Switch off each of tanny's refusals in turn: each must be found.

A test that passes cannot tell a refusal deleted: the construct is then
translated, and checked with a meaning that is not Python's. This switches
each refusal below off, one at a time, in a worktree of HEAD (never in
yours), and runs conformance, the oracle and tanny's tests on it. A refusal is
found when one disagrees; one no layer finds is a construct no test refuses.

    python3 tests/guards.py [RUNS]

A guard is `(file, what it refuses, the line that refuses)`: the line is
an `if` its own once in the file, and `if` becomes `if false &&`.
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

GUARDS = [
    ("expr.rs", "values of two kinds compared", "if clash(a, b) {"),
    ("expr.rs", "a list, set or dict looked up in a set or dict", "if !hashable(key) {"),
    ("expr.rs", "a list, set or dict in a set or as a key", "if !hashable(ty) {"),
    ("expr.rs", "a set or dict of values of two kinds", "if clash(ty, ty) {"),
    ("expr.rs", "a value not of its declared type", "if not_of(declared, ty) {"),
    ("expr.rs", "an argument not of its parameter's declared type", "if not_of(&p.ty, &ty) {"),
    (
        "expr.rs",
        "a set or dict operator with another kind",
        "if !(is_set(&lt) && is_set(&rt) || is_dict(&lt) && is_dict(&rt) || any(&rt)) {",
    ),
    ("expr.rs", "a sum of bools and integers", "if matches!(e.bare(), Type::Union(ps) if ps.iter().any(is_bool)) {"),
    ("body.rs", "a local shared with the state changed in place", "Place::Local(n) if !cx.fresh.contains(n) => {"),
]

# a sum of bools and integers: every way to one is refused before it
# reaches this guard (sum's items are compared first); it stays as a backstop
EXPECTED_MISSED = {"a sum of bools and integers"}


def main() -> int:
    runs = sys.argv[1] if len(sys.argv) > 1 else "300"
    root = Path(__file__).resolve().parent.parent
    # an unoptimised link: each mutant builds in a minute, not ten
    env = dict(os.environ, CARGO_PROFILE_RELEASE_LTO="off", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16")
    with tempfile.TemporaryDirectory() as tmp:
        tree = Path(tmp) / "tanny"
        subprocess.run(["git", "-C", root, "worktree", "add", "-q", "--detach", tree, "HEAD"], check=True)
        try:
            subprocess.run(["git", "-C", tree, "submodule", "update", "--init", "-q"], check=True)
            return hunt(tree, runs, env)
        finally:
            subprocess.run(["git", "-C", root, "worktree", "remove", "--force", tree], check=False)


def hunt(tree: Path, runs: str, env: dict[str, str]) -> int:
    def run(*cmd: str) -> tuple[int, str]:
        p = subprocess.run(cmd, cwd=tree, env=env, capture_output=True, text=True, check=False)
        return p.returncode, p.stdout + p.stderr

    code, out = run("cargo", "build", "--release", "-q", "-p", "tanny")
    if code:
        print(out)
        return 2
    code, out = run("make", "-o", "release", "conformance", "oracle", f"RUNS={runs}")
    if code:
        print("HEAD itself fails conformance or the oracle:\n" + out)
        return 2
    unexpected = 0
    for file, what, line in GUARDS:
        path = tree / "crates/tanny-translate/src" / file
        src = path.read_text()
        if src.count(line) != 1:
            print(f"STALE   {what}: the line is not once in {file}")
            unexpected += 1
            continue
        path.write_text(src.replace(line, line.replace("if ", "if false && ", 1)))
        try:
            code, out = run("cargo", "build", "--release", "-q", "-p", "tanny")
            if code:
                print(f"INVALID {what}: does not build")
                unexpected += 1
                continue
            code, out = run("make", "-o", "release", "conformance", "oracle", f"RUNS={runs}")
            if not code:
                code, out = run("cargo", "test", "--release", "-q", "-p", "tanny")
        finally:
            path.write_text(src)
        bad = [x for x in out.splitlines() if x.startswith("WRONG") or re.search(r"\b[1-9]\d* differ", x)]
        if code or bad:
            print(f"FOUND   {what}: {(bad or out.splitlines()[-1:] or [''])[0][:150]}")
        elif what in EXPECTED_MISSED:
            print(f"MISSED  {what} (expected: see EXPECTED_MISSED)")
        else:
            print(f"MISSED  {what}")
            unexpected += 1
        sys.stdout.flush()
    print(f"{len(GUARDS)} guards; {unexpected} not found that should be")
    return 1 if unexpected else 0


if __name__ == "__main__":
    sys.exit(main())
