#!/bin/sh
# Repairs everything in the repository that can be repaired automatically.
set -e
cd "$(dirname "$0")/.."

style fix
cargo fmt --all
