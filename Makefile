SUITE = tests/temporal-typing
PY = uv run --quiet python
TANNY = target/release/tanny
RUNS = 300
SEED = 1

.PHONY: check test lint conformance oracle fuzz release

check: lint test conformance oracle

test:
	cargo test --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

release:
	cargo build --release

# the verdicts the suite and tanny's regressions state
conformance: release
	python3 scripts/conformance.py $(TANNY) $(SUITE)/tests/checker $(SUITE)/examples tests/regress

# tanny against Python itself: the regressions, and random specifications
oracle: release
	$(PY) tests/fuzz.py replay $(TANNY) tests/regress/*.py
	$(PY) tests/fuzz.py diff $(TANNY) --runs $(RUNS) --seed $(SEED)

# longer: make fuzz RUNS=5000 SEED=7
fuzz: release
	$(PY) tests/fuzz.py diff $(TANNY) --runs $(RUNS) --seed $(SEED) -v
	$(PY) tests/fuzz.py crash $(TANNY) --runs $(RUNS) --seed $(SEED) -v
