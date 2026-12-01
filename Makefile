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
# llvm-profdata and llvm-cov of rustc's LLVM (rustc -vV), for coverage
LLVM ?= $(firstword $(wildcard /opt/homebrew/opt/llvm/bin/) $(dir $(shell command -v llvm-cov)))
COV = $(OBJ)/cov
# the share of tanny's code regions the layers run, below which coverage fails
FLOOR = 89

.PHONY: check test lint conformance oracle tla tla-oracle fuzz bench bench-check release coverage wasm test-javascript build-docs deploy-docs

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

# tanny against Python itself: the regressions, every operation on every
# kind of value, random specifications; and against temporal-typing's
# front-end, the suite's files as they are
oracle: release
	$(PY) tests/fuzz.py replay $(TANNY) tests/regress/*.py
	$(PY) tests/fuzz.py matrix $(TANNY)
	$(PY) tests/fuzz.py diff $(TANNY) --runs $(RUNS) --seed $(SEED)
	$(PY) tests/fuzz.py frontend $(TANNY) --runs 0

# longer: make fuzz RUNS=5000 SEED=7
fuzz: release
	$(PY) tests/fuzz.py diff $(TANNY) --runs $(RUNS) --seed $(SEED) -v
	$(PY) tests/fuzz.py crash $(TANNY) --runs $(RUNS) --seed $(SEED) -v

# which of tanny's code conformance, the oracle and the front-end's mutants
# run: $(COV)/lines.txt marks each line by how often, 0 for never; fails
# when fewer than FLOOR% of its regions run
coverage:
	rm -rf $(COV)/prof
	LLVM_PROFILE_FILE=$(abspath $(COV))/build/%p-%m.profraw RUSTFLAGS="-C instrument-coverage" CARGO_TARGET_DIR=$(COV) cargo build --release -p tanny
	export LLVM_PROFILE_FILE=$(abspath $(COV))/prof/%p-%m.profraw; \
	python3 scripts/conformance.py $(COV)/release/tanny $(SUITE)/tests/checker $(SUITE)/examples tests/regress; \
	$(PY) tests/fuzz.py replay $(COV)/release/tanny tests/regress/*.py; \
	$(PY) tests/fuzz.py matrix $(COV)/release/tanny > /dev/null; \
	$(PY) tests/fuzz.py diff $(COV)/release/tanny --runs $(RUNS) --seed $(SEED); \
	$(PY) tests/fuzz.py frontend $(COV)/release/tanny --runs $(RUNS) --seed $(SEED) > /dev/null || true
	$(LLVM)llvm-profdata merge -sparse $(COV)/prof/*.profraw -o $(COV)/tanny.profdata
	$(LLVM)llvm-cov show $(COV)/release/tanny -instr-profile=$(COV)/tanny.profdata --sources $(wildcard crates/*/src/*.rs) > $(COV)/lines.txt
	$(LLVM)llvm-cov report $(COV)/release/tanny -instr-profile=$(COV)/tanny.profdata --sources $(wildcard crates/*/src/*.rs) \
	  | tee $(COV)/report.txt
	awk '/^TOTAL/ { sub("%", "", $$4); if ($$4 < $(FLOOR)) { print "regions run: " $$4 "% < $(FLOOR)%"; exit 1 } }' $(COV)/report.txt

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

# tanny in WebAssembly, Manyan linked in, for javascript/: rustup's Rust,
# with the wasm32-unknown-emscripten target, and emcc
RUSTUP ?= rustup
WASM_RUST ?= stable
WASM_OUT = target/wasm32-unknown-emscripten/release

wasm:
	RUSTC=$$($(RUSTUP) which --toolchain $(WASM_RUST) rustc) \
	$$($(RUSTUP) which --toolchain $(WASM_RUST) cargo) build --release --target wasm32-unknown-emscripten -p tanny
	cp $(WASM_OUT)/tanny.js javascript/tanny.mjs
	cp $(WASM_OUT)/tanny.wasm javascript/tanny.wasm

# the same verdict in WebAssembly as tanny's own, model by model
test-javascript: release wasm
	node javascript/test.mjs $(TANNY)

# Documentation site deployed to gh-pages (https://tanny.julin.ai)
DOCS_DIR := $(OBJ)/site
DOCS_REMOTE ?= $(shell git remote get-url origin)

build-docs:
	uv run --quiet --no-project --with markdown==3.7 python scripts/build_docs.py $(DOCS_DIR)

deploy-docs: build-docs
	@sha=$$(git rev-parse --short HEAD); \
	name="$${GIT_AUTHOR_NAME:-$$(git config user.name || echo 'github-actions[bot]')}"; \
	email="$${GIT_AUTHOR_EMAIL:-$$(git config user.email || echo '41898282+github-actions[bot]@users.noreply.github.com')}"; \
	cd $(DOCS_DIR) && \
	git init -q -b gh-pages && \
	git add -A && \
	git -c user.name="$$name" -c user.email="$$email" commit -qm "Deploy docs at $$sha" && \
	git push -qf "$(DOCS_REMOTE)" gh-pages
