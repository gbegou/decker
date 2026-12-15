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

echo "1/6 Front end: packages, types (svelte-check), unit tests (vitest), build"
# `npm ci` installs exactly what package-lock.json says; skipped when already done.
[ -d apps/node_modules ] || (cd apps && PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm ci)
(cd apps && npm run --silent check && npm run --silent test)
# The built pages go into the apps: the Rust side of an app does not compile without its page.
(cd apps && npm run --silent build --workspace write && npm run --silent build --workspace stage && npm run --silent build --workspace talk)

echo "2/6 Formatting (cargo fmt)"
cargo fmt --all --check

echo "3/6 Lints (cargo clippy): documentation, function length, no unwrap outside tests"
cargo clippy --workspace --all-targets --quiet -- -D warnings

echo "4/6 Tests (cargo test): unit tests, corpus, examples in the documentation"
cargo test --workspace --quiet

echo "5/6 Documentation (cargo doc): every link in a doc comment resolves"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --quiet

echo "6/6 Python package (decker-kit): its tests drive the real program built above"
# pytest must be there already: the check installs nothing. Without it this step is skipped,
# and says so; the generated Python types are then not compared with the Rust messages.
if python3 -m pytest --version > /dev/null 2>&1; then
  (cd python && python3 -m pytest -q)
else
  echo "   skipped: python3 -m pytest is not available (pip install pytest to run it)"
fi

echo "All green"
