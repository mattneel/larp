# Task runner for the larp workspace: https://github.com/casey/just
# Every recipe is a plain cargo/pwsh command, so it runs the same on any OS.
# On Windows, recipes run through Windows PowerShell instead of a POSIX sh.

set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# List the available recipes.
default: help

# fmt-check is deliberately not part of `check`: the tree has pre-existing
# formatting drift, so run `just fmt-check` separately.

# Full gate, same steps and order as tools/check.ps1 (and CI).
check: test test-shader-diagnostics lint lint-diagnostics diag invariants build

# Run every workspace test.
test:
    cargo test --workspace --locked

# The shader tests again with the diagnostics feature, as upstream's CI runs them.
test-shader-diagnostics:
    cargo test -p larp-shader --features diagnostics --locked

# Clippy over all targets with warnings denied.
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Clippy over the diagnostics-gated code, which the default lint misses.
lint-diagnostics:
    cargo clippy --workspace --all-targets --features diagnostics --locked -- -D warnings

# Format the workspace.
fmt:
    cargo fmt --all

# Check formatting without changing files.
fmt-check:
    cargo fmt --all -- --check

# Check the diagnostics feature, workspace-wide and under the diag profile.
diag:
    cargo check --workspace --features diagnostics
    cargo check --profile diag -p larp --features diagnostics

# Build the release binary.
build:
    cargo build --release -p larp --locked

# Hard-invariant tests named in CONTRIBUTING.md (PR #376 PSO blob scoping).
invariants:
    cargo test -p larp-gpu --lib legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory

# Release benchmarks as JSON evidence; pass e.g. `-OutFile bench.json`.
bench *ARGS:
    powershell -NoProfile -File tools/bench.ps1 {{ARGS}}

# Remove build artifacts.
clean:
    cargo clean

# List the available recipes.
help:
    @just --list
