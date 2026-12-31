#!/bin/sh
# Has to pass before every commit. Tests run separately.
set -e
cd "$(dirname "$0")/.."

cargo fmt --all --check
style check
cargo xtask lines
cargo clippy --workspace --all-targets --quiet -- -D warnings
