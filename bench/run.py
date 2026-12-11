"""Time tanny on bench/ and write docs/benchmark.md, or check it against it.

    python3 bench/run.py TANNY [--runs N] [--tlc "TLC CMD"] [--check [--base BASE]]

Each bench/NAME.py states, after ``Expected:``, the verdict of its model
``model``, and tanny must give it. Each READS file is read alone, with no
model checked: the front-end's time. A time is the best wall-clock time of N
runs of tanny with one worker. With --tlc, TLC checks tanny's translation of
each model too, and must find as many distinct states.

--check measures again and compares with the report: a verdict or a number
of states that differs, or a time over the report's by more than 25% and
0.05s, fails. With --base, a time is compared with BASE's instead, an earlier
tanny timed in turn with TANNY, run for run, so that a machine busy with
other work slows both alike. Without --check, the report is written.
"""

import argparse
import json
import platform
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPORT = ROOT / "docs/benchmark.md"
READS = [ROOT / "tests/temporal-typing/tests/conformance/limits.py"]
SLOWER, NOISE = 1.25, 0.05
EXPECTED = re.compile(r"^\s+model: (.+)$", re.M)
ROW = re.compile(r"^\| (\S+) \| ([^|]+) \| (\d+|-) \| ([\d.]+) \|", re.M)


def timed(command: list[str]) -> tuple[float, str]:
    t = time.perf_counter()
    done = subprocess.run(command, capture_output=True, text=True, cwd=ROOT)
    return time.perf_counter() - t, done.stdout


def best(command: list[str], runs: int, base: str | None = None) -> tuple[float, str, float | None]:
    """The best time of COMMAND, and with BASE in its place, of BASE's runs, taken in turn;
    BASE's is None where it gives another verdict, as on a spec it cannot check."""
    times, base_times, out, base_out = [], [], "", ""
    for _ in range(runs):
        t, out = timed(command)
        times.append(t)
        if base:
            t, base_out = timed([base, *command[1:]])
            base_times.append(t)
    same = base_times and ("-m" in command or said(out) == said(base_out))
    return min(times), out, min(base_times) if same else None


def verdict(out: str) -> tuple[str, str]:
    v = json.loads(out)["verdicts"][0]
    states = v["detail"].split(" states")[0] if v["verdict"] == "PASS" else "-"
    said = v["verdict"] + (f" {v['kind']} {v['name']}" if v["verdict"] == "FAIL" else f" {v['kind']}" if v["verdict"] == "ERROR" else "")
    return said, states


def said(out: str) -> tuple[str, str] | None:
    try:
        return verdict(out)
    except (ValueError, KeyError, IndexError):
        return None


def tlc_states(tanny: str, path: Path, tlc: str) -> str:
    text = subprocess.run([tanny, "translate", str(path), "model"], capture_output=True, text=True, check=True).stdout
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        (d / "Py.tla").write_text((ROOT / "crates/tanny-translate/src/Py.tla").read_text())
        for name, body in re.findall(r"^\\\* (\S+)\n(.*?)(?=^\\\* \S+\n|\Z)", text, re.M | re.S):
            (d / name).write_text(body)
        out = subprocess.run(tlc.split() + ["-workers", "1", "-metadir", str(d / "tlc"), "-config", "Main.cfg", "Main.tla"],
                             capture_output=True, text=True, cwd=d).stdout
    m = re.search(r"^\d+ states generated, (\d+) distinct states found", out, re.M)
    return m.group(1) if m and "No error has been found" in out else "?"


def measure(args) -> list[tuple[str, str, str, float, float | None]]:
    rows = []
    for path in sorted((ROOT / "bench").glob("*.py")):
        m = EXPECTED.search(path.read_text())
        if not m:
            continue
        want = m.group(1).strip()
        t, out, t_base = best([args.tanny, "check", "--json", "--workers", "1", str(path)], args.runs, args.base)
        said, states = verdict(out)
        if said != want:
            sys.exit(f"{path.name}: tanny says {said}, the file expects {want}")
        if args.tlc and states != "-" and tlc_states(args.tanny, path, args.tlc) != states:
            sys.exit(f"{path.name}: TLC finds other than tanny's {states} states")
        rows.append((path.stem, said, states, t, t_base))
    for path in READS:
        t, _, t_base = best([args.tanny, "check", "--json", "-m", "-", str(path)], args.runs, args.base)
        rows.append((f"read:{path.name}", "read", "-", t, t_base))
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("tanny")
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--tlc")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--base", help="an earlier tanny to time against, in turn, with --check")
    args = ap.parse_args()
    if args.base and not args.check:
        ap.error("--base goes with --check")
    args.tanny = str(Path(args.tanny).resolve())
    args.base = args.base and str(Path(args.base).resolve())
    rows = measure(args)
    if args.check:
        before = {m.group(1): (m.group(2).strip(), m.group(3), float(m.group(4))) for m in ROW.finditer(REPORT.read_text())}
        bad = 0
        for name, said, states, t, t_base in rows:
            if name not in before:
                print(f"{name}: not in the report")
                bad += 1
                continue
            s0, n0, t0 = before[name]
            if t_base is not None:
                t0 = t_base
            worse = t > max(t0 * SLOWER, t0 + NOISE)
            changed = (said, states) != (s0, n0)
            bad += worse or changed
            print(f"{name}: {t:.2f}s, {'base' if t_base is not None else 'was'} {t0:.2f}s{' SLOWER' if worse else ''}{f'; {said} {states}, was {s0} {n0}' if changed else ''}")
        print(f"{len(rows)} measured, {bad} worse")
        return 1 if bad else 0
    lines = [
        "# Benchmark",
        "",
        "`make bench` measures and writes this; `make bench-check`, on the same",
        "machine, fails on a verdict or state count that changed, or a time over",
        f"this one's by more than {int((SLOWER - 1) * 100)}% and {NOISE}s. Re-measure at each release commit.",
        "",
        "<!-- results -->",
        "",
        f"Measured on {platform.machine()} {platform.system()} {platform.release()}, best of {args.runs} runs, wall-clock seconds, one worker"
        + (", each state count confirmed by TLC on Tanny's translation." if args.tlc else "."),
        "",
        "| spec | verdict | distinct states | Tanny |",
        "|---|---|---:|---:|",
    ]
    lines += [f"| {name} | {said} | {states} | {t:.2f} |" for name, said, states, t, _ in rows]
    REPORT.write_text("\n".join(lines) + "\n")
    print(REPORT.read_text())
    return 0


if __name__ == "__main__":
    sys.exit(main())
