SUITE = tests/temporal-typing
# the suite's own temporal-typing, whose front-end the oracle reads models with
PY = PYTHONPATH=$(abspath $(SUITE))/src uv run --quiet python
TANNY = target/release/tanny
RUNS = 300
SEED = 1
OBJ = .obj

# Manyan's command line (defaults to the dev environment's manyan package)
MANYAN ?=
# TLA+ tools 1.7.4, the oracle, pinned by checksum: a release, as v1.8.0 is a
# prerelease whose jar is rebuilt in place, which the checksum then refuses
TLA_JAR = $(OBJ)/tla/tla2tools.jar
TLA_URL = https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar
TLA_SHA256 = 936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
JAVA ?= $(firstword $(wildcard /opt/homebrew/opt/openjdk/bin/java) java)
TLC = $(JAVA) -Xss64m -XX:+UseParallelGC -cp $(abspath $(TLA_JAR)) tlc2.TLC
# llvm-profdata and llvm-cov of rustc's LLVM (rustc -vV), for coverage: rustup's
# llvm-tools, then Homebrew's llvm, then the PATH's, which may be older than rustc's
RUSTLIB_BIN = $(shell rustc --print sysroot)/lib/rustlib/$(shell rustc -vV | sed -n 's/^host: //p')/bin/
LLVM ?= $(firstword $(dir $(wildcard $(RUSTLIB_BIN)llvm-profdata)) $(wildcard /opt/homebrew/opt/llvm/bin/) $(dir $(shell command -v llvm-cov)))
COV = $(OBJ)/cov
# the share of tanny's code regions the layers run, below which coverage fails
FLOOR = 89

.PHONY: check test lint check-docs conformance oracle react guards tla tla-oracle tlc-diff fuzz bench bench-check release coverage wasm test-javascript build-docs deploy-docs

check: lint test check-docs conformance oracle tla

test: frontend
	cargo test --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

release:
	cargo build --release

# every example of the docs prints what the docs show, in Python and in
# TypeScript (node, for the suite's front-end); make check-docs W=--write
# writes what they print into the docs
W =
FRONTEND = $(SUITE)/typescript/dist/src/cli.js

# temporal-typing's TypeScript front-end: the compiler that reads TypeScript
.PHONY: frontend
frontend:
	cd $(SUITE)/typescript && { [ -d node_modules ] || npm ci; } && npm run -s build && chmod +x dist/src/cli.js

check-docs: release frontend
	python3 scripts/check_docs.py $(TANNY) $(FRONTEND) $(W)

# real React 18 and 19, in React.tla's conformance suite, which the oracle runs a button in
REACT = $(wildcard tests/react-tla/tests/conformance/react-*/)

react:
	for d in $(REACT); do (cd $$d && { [ -d node_modules ] || npm ci; }); done

# the verdicts the suite and tanny's regressions state
conformance: release
	python3 scripts/conformance.py $(TANNY) $(SUITE)/tests/checker $(SUITE)/examples tests/regress

# tanny against Python itself: the regressions, every operation on every
# kind of value, random specifications; and against temporal-typing's
# front-end, the suite's files as they are
oracle: release frontend react
	$(PY) tests/fuzz.py replay $(TANNY) tests/regress/*.py
	$(PY) tests/fuzz.py matrix $(TANNY)
	$(PY) tests/fuzz.py sharing $(TANNY)
	$(PY) tests/plain_reference.py $(TANNY)
	node tests/plain_reference.mjs $(TANNY) --runs 100
	node tests/react_reference.mjs $(TANNY) --runs 100
	python3 tests/plain_agree.py $(TANNY)
	$(PY) tests/fuzz.py diff $(TANNY) --runs $(RUNS) --seed $(SEED)
	$(PY) tests/fuzz.py frontend $(TANNY) --runs 0

# each refusal switched off in turn, in a worktree of HEAD: each must be
# found by conformance or the oracle; slow, run it now and then
guards:
	python3 tests/guards.py $(RUNS)

# longer: make fuzz RUNS=5000 SEED=7
fuzz: release
	$(PY) tests/fuzz.py diff $(TANNY) --runs $(RUNS) --seed $(SEED) -v
	$(PY) tests/fuzz.py crash $(TANNY) --runs $(RUNS) --seed $(SEED) -v
	$(PY) tests/plain_reference.py $(TANNY) --runs $(RUNS) --seed $(SEED)

# which of tanny's code conformance, the oracle, the front-end's mutants,
# the IR documents, random TypeScript specifications (node) and the tests
# of the tanny command run: $(COV)/lines.txt marks each line by how often,
# 0 for never; fails when fewer than FLOOR% of its regions run
coverage:
	rm -rf $(COV)/prof
	# built as the tests build it, their dependencies' features and all, so
	# that the tests run last do not rebuild it unlike the profile's
	LLVM_PROFILE_FILE=$(abspath $(COV))/build/%p-%m.profraw RUSTFLAGS="-C instrument-coverage" CARGO_TARGET_DIR=$(COV) cargo test --release -p tanny --no-run
	export LLVM_PROFILE_FILE=$(abspath $(COV))/prof/%p-%m.profraw; \
	python3 scripts/conformance.py $(COV)/release/tanny $(SUITE)/tests/checker $(SUITE)/examples tests/regress; \
	$(PY) tests/fuzz.py replay $(COV)/release/tanny tests/regress/*.py; \
	$(PY) tests/fuzz.py matrix $(COV)/release/tanny > /dev/null; \
	$(PY) tests/fuzz.py diff $(COV)/release/tanny --runs $(RUNS) --seed $(SEED); \
	$(PY) tests/fuzz.py frontend $(COV)/release/tanny --runs $(RUNS) --seed $(SEED) > /dev/null || true; \
	$(PY) tests/plain_reference.py $(COV)/release/tanny --runs $(RUNS) --seed $(SEED); \
	$(COV)/release/tanny mcp < tests/mcp/session.jsonl > /dev/null; \
	for f in tests/ir/*.json; do $(COV)/release/tanny check $$f; $(COV)/release/tanny translate --json $$f; \
	  for m in $$($(COV)/release/tanny translate --json $$f | python3 -c 'import json, sys; print(*(m["model"] for m in json.load(sys.stdin)["models"]))'); do \
	    $(COV)/release/tanny translate $$f $$m; done; done > /dev/null; \
	echo '{' > $(COV)/unread.json; $(COV)/release/tanny check $(COV)/unread.json > /dev/null; \
	(cd $(SUITE)/typescript && { [ -d node_modules ] || npm ci; } && npm run -s build && chmod +x dist/src/cli.js); \
	TANNY_TYPESCRIPT=$(abspath $(SUITE))/typescript/dist/src/cli.js $(COV)/release/tanny check $(SUITE)/typescript/examples > /dev/null; \
	python3 $(SUITE)/typescript/fuzz/diff.py --tanny $(abspath $(COV))/release/tanny --runs 20 --seed $(SEED) > /dev/null || true; \
	RUSTFLAGS="-C instrument-coverage" CARGO_TARGET_DIR=$(COV) cargo test -q --release -p tanny > /dev/null
	$(LLVM)llvm-profdata merge -sparse $(COV)/prof/*.profraw -o $(COV)/tanny.profdata
	$(LLVM)llvm-cov show $(COV)/release/tanny -instr-profile=$(COV)/tanny.profdata --sources $(wildcard crates/*/src/*.rs) > $(COV)/lines.txt
	$(LLVM)llvm-cov report $(COV)/release/tanny -instr-profile=$(COV)/tanny.profdata --sources $(wildcard crates/*/src/*.rs) \
	  | tee $(COV)/report.txt
	awk '/^TOTAL/ { sub("%", "", $$4); if ($$4 < $(FLOOR)) { print "regions run: " $$4 "% < $(FLOOR)%"; exit 1 } }' $(COV)/report.txt

# the TLA+ models of tanny's logic, and the bugs planted in them
tla:
	$(PY) tests/tla/check.py $(MANYAN)

tla-oracle: $(TLA_JAR)
	$(PY) tests/tla/check.py $(MANYAN) --tlc "$(TLC)"

# tanny against TLC on tanny's translations: each model of FILES, then the
# random specifications make fuzz checks with the same SEED; nightly in CI
FILES ?= $(SUITE)/examples/*.py tests/regress/*.py

tlc-diff: release $(TLA_JAR)
	$(PY) tests/fuzz.py tlc $(TANNY) --tlc "$(TLC)" --runs $(RUNS) --seed $(SEED) $(FILES)

# tanny's times, each state count confirmed by TLC: writes docs/benchmark.md
bench: release $(TLA_JAR)
	python3 bench/run.py $(TANNY) --tlc "$(TLC)"

# before a release, on the machine docs/benchmark.md was measured on
# bench-check times tanny against this release, built alike: the last tag
BASE ?= $(shell git describe --tags --abbrev=0)
BASE_DIR = $(OBJ)/bench-base/$(BASE)

bench-check: release $(BASE_DIR)/target/release/tanny
	python3 bench/run.py $(TANNY) --check --base $(BASE_DIR)/target/release/tanny

$(BASE_DIR)/target/release/tanny:
	rm -rf $(BASE_DIR) && mkdir -p $(BASE_DIR)/src
	git archive $(BASE) | tar -x -C $(BASE_DIR)/src
	cd $(BASE_DIR)/src && CARGO_TARGET_DIR=$(abspath $(BASE_DIR))/target cargo build --release
	rm -rf $(BASE_DIR)/src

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
