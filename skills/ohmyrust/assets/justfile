# Canonical task entrypoint for AI coding agents

default:
  @just --list

fmt:
  cargo fmt --all

check:
  cargo fmt --check
  cargo clippy --all-targets --all-features -- -D warnings

test:
  cargo nextest run || cargo test
  cargo test --doc

cov:
  cargo llvm-cov --all-features --workspace

audit:
  cargo deny check
  cargo audit
  cargo machete
