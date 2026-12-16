"""Check tanny against the verdicts temporal-typing's suite states (docs/checker.md §11).

    python3 scripts/conformance.py [TANNY] DIR ...

Each file's module docstring states, after ``Expected:``, the verdict each
of its models is owed: ``PASS``, ``FAIL kind name`` or ``ERROR code``, with
``(warns code, ...)``; an ``Options:`` line before it, what tanny check is
given besides. Exits 1 when any verdict differs.
"""

import ast
import json
import re
import subprocess
import sys
from pathlib import Path

# each verdict the suite states that tanny does not give, with why
KNOWN: dict[str, str] = {}

VERDICT = re.compile(r"^(\w+): (PASS|FAIL [\w-]+(?: \w+)?|ERROR [\w-]+)(?: \(warns ([\w-]+(?:, [\w-]+)*)\))?$")


def expected(path):
    doc = ast.get_docstring(ast.parse(path.read_text(encoding="utf-8"))) or ""
    options = re.search(r"^Options: (.+)$", doc, re.M)
    out = {}
    if "Expected:\n" in doc:
        for line in doc.split("Expected:\n", 1)[1].splitlines():
            m = VERDICT.match(line.strip())
            if m:
                out[m.group(1)] = (m.group(2), sorted((m.group(3) or "").split(", ")) if m.group(3) else [])
    return out, options.group(1).split() if options else []


def main(argv):
    tanny = argv[0] if argv and not Path(argv[0]).is_dir() else "target/debug/tanny"
    dirs = [Path(a) for a in argv if Path(a).is_dir()]
    wrong = total = known = 0
    for d in dirs:
        for path in sorted(d.rglob("*.py")):
            want, options = expected(path)
            if not want:
                continue
            run = subprocess.run(
                [tanny, "check", "--json", *options, "--root", str(path.parent), str(path)], capture_output=True, encoding="utf-8"
            )
            got = {v["model"]: v for v in json.loads(run.stdout)["verdicts"]}
            for name, (verdict, warns) in want.items():
                total += 1
                v = got.get(name)
                if v is None:
                    found = "(no verdict)"
                else:
                    found = v["verdict"]
                    if v["verdict"] == "FAIL":
                        found += f" {v['kind']}" + (f" {v['name']}" if v["name"] else "")
                    elif v["verdict"] == "ERROR":
                        found += f" {v['kind']}"
                found_warns = sorted(set(v["warnings"])) if v else []
                ok = found == verdict and found_warns == warns
                if not ok and f"{path.name}::{name}" in KNOWN:
                    known += 1
                    print(f"KNOWN {path}::{name}: got {found}: {KNOWN[path.name + '::' + name]}")
                elif not ok:
                    wrong += 1
                    detail = f"  [{v['detail']}]" if v else ""
                    print(f"WRONG {path}::{name}: expected {verdict}{' (warns ' + ', '.join(warns) + ')' if warns else ''}, got {found}{' (warns ' + ', '.join(found_warns) + ')' if found_warns else ''}{detail}")
    print(f"{total - wrong - known}/{total} verdicts as expected, {known} known to differ")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
