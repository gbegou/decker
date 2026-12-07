#!/bin/bash
# Checks the Kit the way CI does. Run it before every commit: `kit/check.sh`.
# It stops at the first step that fails (`set -e`), so its last line is "All green" only
# when everything passed.
set -e
cd "$(dirname "$0")"

echo "1/4 Formatting (cargo fmt)"
cargo fmt --all --check

echo "2/4 Lints (cargo clippy): documentation, function length, no unwrap outside tests"
cargo clippy --workspace --all-targets --quiet -- -D warnings

echo "3/4 Tests (cargo test): unit tests, corpus, examples in the documentation"
cargo test --workspace --quiet

echo "4/4 Documentation (cargo doc): every link in a doc comment resolves"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --quiet

echo "All green"
