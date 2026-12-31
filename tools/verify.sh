#!/bin/sh
# Has to pass before every commit. Tests run separately.
set -e
cd "$(dirname "$0")/.."

cargo fmt --all --check
style check
cargo xtask lines
cargo xtask headless
cargo xtask tests
cargo clippy --workspace --all-targets --quiet -- -D warnings
# The server build, without the window.
cargo clippy --package forager --no-default-features --all-targets --quiet -- -D warnings
