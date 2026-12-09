#!/bin/bash
# Checks the Kit the way CI does. Run it before every commit: `kit/check.sh`.
# It stops at the first step that fails (`set -e`), so its last line is "All green" only
# when everything passed.
#
# It needs Rust and Node (see docs/dev/building.md). The tests that drive decker Write,
# decker Stage and decker Talk in a browser are apart, because they need one: `npm run e2e`
# in kit/apps.
set -e
cd "$(dirname "$0")"

echo "1/5 Front end: packages, types (svelte-check), unit tests (vitest), build"
# `npm ci` installs exactly what package-lock.json says; skipped when already done.
[ -d apps/node_modules ] || (cd apps && PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm ci)
(cd apps && npm run --silent check && npm run --silent test)
# The built pages go into the apps: the Rust side of an app does not compile without its page.
(cd apps && npm run --silent build --workspace write && npm run --silent build --workspace stage && npm run --silent build --workspace talk)

echo "2/5 Formatting (cargo fmt)"
cargo fmt --all --check

echo "3/5 Lints (cargo clippy): documentation, function length, no unwrap outside tests"
cargo clippy --workspace --all-targets --quiet -- -D warnings

echo "4/5 Tests (cargo test): unit tests, corpus, examples in the documentation"
cargo test --workspace --quiet

echo "5/5 Documentation (cargo doc): every link in a doc comment resolves"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --quiet

echo "All green"
