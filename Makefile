SUITE = tests/temporal-typing
PY = uv run --quiet python
TANNY = target/release/tanny
RUNS = 300
SEED = 1
OBJ = .obj

# Manyan's command line, from the submodule tanny links
MANYAN_SRC = crates/manyan-sys/manyan
MANYAN = $(OBJ)/manyan
# TLA+ tools 1.8.0, the oracle, pinned by checksum as Manyan pins it
TLA_JAR = $(OBJ)/tla/tla2tools.jar
TLA_URL = https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar
TLA_SHA256 = df7cef5d37bcca879817424c001696e07fd094d68a72690449af3045fd972469
JAVA ?= $(firstword $(wildcard /opt/homebrew/opt/openjdk/bin/java) java)
TLC = $(JAVA) -Xss64m -XX:+UseParallelGC -cp $(abspath $(TLA_JAR)) tlc2.TLC

.PHONY: check test lint conformance oracle tla tla-oracle fuzz bench bench-check release

check: lint test conformance oracle tla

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

# the TLA+ models of tanny's logic, and the bugs planted in them
tla: $(MANYAN)
	python3 tests/tla/check.py $(MANYAN)

tla-oracle: $(MANYAN) $(TLA_JAR)
	python3 tests/tla/check.py $(MANYAN) --tlc "$(TLC)"

# tanny's times, each state count confirmed by TLC: writes docs/benchmark.md
bench: release $(TLA_JAR)
	python3 bench/run.py $(TANNY) --tlc "$(TLC)"

# before a release, on the machine docs/benchmark.md was measured on
bench-check: release
	python3 bench/run.py $(TANNY) --check

$(MANYAN): $(MANYAN_SRC)/manyan.c $(MANYAN_SRC)/manyan-std.c
	mkdir -p $(OBJ)
	cc -O2 -std=c11 $^ -lm -o $@

$(TLA_JAR):
	mkdir -p $(dir $@)
	curl -fsSL -o $@.tmp $(TLA_URL)
	echo "$(TLA_SHA256)  $@.tmp" | shasum -a 256 -c -
	mv $@.tmp $@
