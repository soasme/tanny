# Goals

What Tanny measures itself by. The roadmap is [docs/roadmap.md](docs/roadmap.md).

## Project

| Goal | Metric | How measured | Current | Target | Progress |
|---|---|---|---|---|---|
| The roadmap is delivered | Numbered items of docs/roadmap.md that a release has, out of 5 | Each item against CHANGELOG.md's released sections | 0 (2026-12-29, 6f0d962) | 5 (proposed) | 0 of 5, 0.0% |
| Python is checked as written | Constructs of the roadmap's item 4 that Tanny translates, out of 10. Each has one small model in tests/constructs that uses it, and counts when that model passes: classes and objects, dataclasses, enums, optionals, typed dicts, collections shared and changed in place, `str` methods, `list` methods, `math`, `async`/`await` | `tanny check tests/constructs`, counting `PASS` | 1, optionals (2026-12-30, bdf52f4) | 10 (proposed) | 1 of 10, 10.0% |

## Checker

| Goal | Metric | How measured | Current | Target | Progress |
|---|---|---|---|---|---|
| A verdict is the one Temporal Typing's suite states | Verdicts as expected, out of the verdicts stated by the pinned suite, its examples and tests/regress | `make conformance` | 484 (2026-12-30, bdf52f4) | 484 | 484 of 484, 100.0% |
