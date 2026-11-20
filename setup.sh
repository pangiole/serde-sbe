#!/usr/bin/env bash

set -euo pipefail

cargo install --force  \
  cargo-binstall

cargo binstall --force  \
  cargo-cache \
  cargo-llvm-cov \
  cargo-expand

cargo cache  --autoclean