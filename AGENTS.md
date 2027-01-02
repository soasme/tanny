# AGENTS.md

## Code taste

Before you finish, ask:

- What can I delete until nothing cannot be deleted?
- Would a newcomer read this without help?
- Did I solve the real problem?
- Did I followed YAGNI (You ain't gonna need it)?
- Does it match its neighbours?

Trust your discomfort. If something feels ugly, find out why and fix it. Check what means not ugly:

* **Is simple.** Remove parts until nothing more can go. As few concepts and branches as possible.
* **Solves the right problem.** Check the problem first. A neat answer to the wrong question is waste.
* **Looks easy.** Hard work hides behind a clear result. Keep refining until it 
* **Is timeless.** Prefer designs that will still make sense in ten years over fashion.
* **Uses symmetry.** Make similar things look and behave alike. Break the pattern only for a reason.
* **Fits its parts to the whole.** Follow how the system already works. Do not fight it.
* **Is suggestive.** A good core makes the next feature obvious. Prefer general tools over special cases.
* **Is strong, not fussy.** Skip needless ornament, config, comment and abstration.
* **Is redesigned.** Expect the first draft/implementation to be wrong. Rewrite it when you see better.
* **Can borrow.** Copy good designs, then adopt. Imitation teaches taste.
* **May be odd.** A bold or unusual choice is fine when it is simpler or truer.
* **Keep stable, strong, and speedy.** API stability, rock solid testing and verification, and high performance are features.
* **Polishing.** Good code does not yield once at a time. They come after iterations until no extra can be simplified or trimmed.

These preferences do not authorize sending messages, publishing, or pushing
changes. Routine local implementation, testing, and documentation are authorized
by the task and do not require repeated confirmation.

## Workflow

* Commit as often as you can when you made progress.
* `make check` must pass before push or release: cargo test, clippy,
  rustfmt, the docs' examples (`make check-docs`), and the conformance suite
  (`make conformance`).
* An example of the docs is a `file=PATH` code fence, then the commands run
  on it and the output each prints, each in a fence: see
  `scripts/_docs_examples.py`. Show it in Python and in TypeScript, as
  tabs, or say which language does not support it. Never write an output:
  `make check-docs W=--write`.
* The conformance suite is temporal-typing's, pinned as a submodule at a
  release. A verdict tanny gives that the suite does not expect is a bug in
  tanny, unless it is listed in `scripts/conformance.py`'s `KNOWN` with why.
* `crates/tanny/skill` is the pinned suite's `skills/temporal-typing`,
  which `tanny skill` prints; when the pin moves, copy it over (a test
  checks they are the same).
* `crates/tanny/react` is the pinned `tests/react-tla/modules`, React.tla at a
  release (a submodule), which `check --plain` of a TSX button runs with
  Manyan; `make react` installs the React 18 and 19 its oracle compares with.
  When the pin moves, copy the modules over and update `VERSIONS` in
  `react.rs` (a test checks both).
* Manyan is a crates.io dependency (`manyan`), pinned to a release.
* A translation Manyan rejects is tanny's bug: an ERROR `internal`, never
  the user's FAIL.
* Each layer of the harness is in `docs/testing.md`, with what to do when
  it fails. A bug fixed gets a shrunk model in `tests/regress/` with its
  `Expected:` verdict; `make oracle` checks Python agrees with it.
* A wrong PASS is the worst bug tanny can have: worse than a crash, as a
  user acts on it. When one is found and the fix is not quick, contain it
  first: in its own commit, refuse what triggers it as `unsupported`,
  naming the construct and changing no other verdict, so no release can
  give that PASS again. Then fix the cause, delete the refusal, and keep
  the shrunk model in `tests/regress/` with its right verdict.
* A new Py.tla operator gets cases in `tests/tla/py_cases.py`; a new rule
  of the lowering, a line of `tests/tla/Lowering.tla`; each with a mutant
  in `tests/tla/check.py` that the models must find.

## Release

1. `make check` passes.
2. The release gates pass in CI: `gh workflow run bench.yml --ref BRANCH -f
   seed=<new>`. Its jobs are steps 3 and 4, and:
   `make fuzz RUNS=10000`: 0 differ, no crash or internal error that is not a
   timeout of a mutant built to be large. `make coverage` passes its floor.
3. `make tla-oracle`: Manyan and TLC agree, every mutant is found.
4. `make bench-check`, which times Tanny beside the last release: 0 worse. A
   slower release, or new specs in `bench/`, is the maintainer's call; then
   `make bench` and commit the report.
5. A command or flag three releases old drops `[experimental]`, in its
   `--help` and in the manual's Stability, unless the manual says why not.
6. CHANGELOG.md says what changed, and the numbers of 1 to 4. The version
   is the same in pyproject.toml, Cargo.toml (the workspace and its three
   crate dependencies), and the tag of Formula/tanny.rb; publish.yml checks.
7. Tag and publish only with the maintainer's approval.
8. After PyPI has the release, bump
   [tanny-pre-commit](https://github.com/soasme/tanny-pre-commit) to it
   (its README says how).
