SUITE = tests/temporal-typing

.PHONY: check test lint conformance release

check: lint test conformance

test:
	cargo test --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

release:
	cargo build --release

conformance: release
	python3 scripts/conformance.py target/release/tanny $(SUITE)/tests/checker $(SUITE)/examples
