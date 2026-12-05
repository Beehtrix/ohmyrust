---
name: ohmyrust
description: Guide AI coding agents when starting, building, caching, linting, testing, or porting Rust projects so they pick the right tools (kache, cargo-gc, cargo-steward, rust-cache, blaze, relax, cargo-nextest, bacon, mold), idiomatic lints (BeautifulRust), battle-tested crates, and verified migration workflows (rust-anything, fast-anything). Use when bootstrapping a Rust repo, fixing slow Cargo builds or bloated target directories, setting up multi-worktree agent builds, enforcing strict Clippy rules, or migrating hot paths from another language to Rust. Do not use for non-Rust projects with no Rust migration goal.
---

# ohmyrust

Selects and wires the right Rust toolchain, build cache, fast-iteration runner, lint configuration, crate stack, and migration workflow for AI-assisted Rust development—without stacking conflicting wrappers or bloating `./target`.

## Step 1: Audit the Environment First

Before recommending or installing tools, inspect the workspace and installed binaries with the deterministic doctor script:

```bash
node scripts/doctor.mjs --json
```

*(Run from the skill directory, or pass `--cwd <project-root>` to inspect a target Rust project.)*

- Exit `0`: clean or informational.
- Exit `2`: blocking conflict or missing prerequisite (e.g., multiple `RUSTC_WRAPPER` configs, missing `rustc`/`cargo`).
- Any tool not installed is reported as `missing` / `degraded`—never assume a tool is available or silently skip a check.

To scaffold `clippy.toml`, `[lints]`, `deny.toml`, `justfile`, CI, and optional linker config into a Rust project:

```bash
node scripts/init.mjs --cwd <project-root> --dry-run                    # preview
node scripts/init.mjs --cwd <project-root> --apply --linker mold --ci github
```

For an instant zero-compile static anti-pattern scan (`PROD_UNWRAP`, `UNDOCUMENTED_UNSAFE`, `ALLOW_WITHOUT_REASON`, `BLOCKING_IN_ASYNC_FILE`):

```bash
node scripts/audit.mjs --cwd <project-root> --json
```

## Step 2: Pick One Tool Per Layer (Decision Matrix)

Do not install everything. Choose based on the project's actual bottleneck:

### 1. Build Cache & `./target` Hygiene -> Read `references/build-and-cache.md`
- **Shared content-addressed cache across builds/machines/CI:** `kache` (`kunobi-ninja/kache`) as `RUSTC_WRAPPER` + `kunobi-ninja/kache-action@v1` in CI.
- **Parallel AI agents in multiple `git` worktrees:** `cargo-steward` (`0xdoublesharp/cargo-steward`) for CoW warm starts, bounded disk, and worktree cleanup (`cargo steward skill install`).
- **Single-worktree long agent loop with `./target` bloat:** `cargo-gc` (`leostera/cargo-gc`) by prefixing commands (`cargo gc build`, `cargo gc test`, `cargo gc --unused`).
- **GitHub Actions CI (standard):** `Swatinem/rust-cache@v2` placed *after* `dtolnay/rust-toolchain`.

### 2. Fast Inner Loop & Testing -> Read `references/fast-iteration.md`
- **Experimental ultra-fast incremental builds (Apple Silicon / Linux x86_64/ARM64):** `blaze` (`indexable-inc/blaze`, formerly `ra-jit`) — `blaze check`, `blaze test`, `blaze run`.
- **Live JIT hot-patching into running process (Makepad / experimental):** `relax` (`makepad/relax`) — `relax test <pkg> --test <name> --live`.
- **Fast nightly debug codegen:** `rustc_codegen_cranelift` (`-Zcodegen-backend` with `cranelift`).
- **Production-stable fast loop (recommended default):** `bacon` + `mold`/`lld` + `cargo-nextest` (+ `cargo-llvm-cov` / `cargo-mutants` for coverage/mutation verification, `cargo-hakari` for monorepo feature unification, `cargo-machete` for unused deps).

### 3. Idiomatic Rust, Pitfalls & Strict Lints -> Read `references/idiomatic-and-lints.md` and `references/agent-pitfalls.md`
- **Agent coding discipline (`BeautifulRust` + async/borrow guardrails):** Use `assets/clippy.toml` and `assets/lints.toml` to ban boolean parameters (`max-fn-params-bools = 0`), ban `.unwrap()`/`.expect()` outside tests, ban `await_holding_lock`, require `// SAFETY:` on `unsafe`, require `reason = "..."` on `#[allow(...)]`, and block silent lossy `as` casts.
- **Supply chain & UB:** `cargo-deny` (`assets/deny.toml`) + `cargo-audit` + `miri` (`cargo +nightly miri test` for `unsafe` code).

### 4. Porting Non-Rust Code to Rust -> Read `references/porting-to-rust.md`
- **Profile & rewrite only the slow 5%:** `fast-anything` (`EL4CTEO/fast-anything`) — `fast-anything scan` -> port hot functions -> verify against recorded calls.
- **Piece-by-piece full module/app migration:** `rust-anything` (`erkamyaman/rust-anything`) — `rust-anything setup`, records inputs/throws/prints, verifies behavioral parity with `diff` / `gate`.

### 5. Crate Selection, Templates & GUI -> Read `references/crate-stack.md` and `references/project-templates.md`
- Use battle-tested ecosystem defaults (`thiserror`/`anyhow`, `tokio`, `serde`, `clap`, `axum`, `reqwest`, `tracing`, `blake3`, `rayon`) instead of hand-rolling utilities or guessing obscure crates.
- **GUI apps:** [`anomalyco/rune`](https://github.com/anomalyco/rune) (`rune-kit`) — native GPU UI (Metal/`wgpu`) with headless mode (virtual clock, AccessKit tree inspection, PNG rendering) ideal for AI-agent visual verification; pin a specific `dev` git `rev`.

## Hard Invariants

1. **One `RUSTC_WRAPPER` only:** Never configure `kache`, `sccache`, and `cargo-steward` as `RUSTC_WRAPPER` at the same time. Pick `kache` OR `cargo-steward` (and note `cargo-gc` is a `cargo` subcommand, not a `RUSTC_WRAPPER`).
2. **Keep `./target` bounded:** In autonomous agent loops, wrap Cargo with `cargo gc` or `cargo steward` so repeated builds do not exhaust disk.
3. **No production panics:** `.unwrap()` and `.expect()` are allowed in `#[cfg(test)]` only; production code returns `Result` or handles `Option` explicitly.
4. **Explicit `unsafe` & lint suppressions:** Every `unsafe` block needs a `// SAFETY:` comment; every `#[allow(...)]` or `#[expect(...)]` needs `reason = "..."`.
5. **Honest verification:** Never claim a gate passed if `doctor.mjs` or the command was skipped or unavailable.

## Completion Gate

Before declaring a Rust task done, run the verification gate script (or the commands directly) and report the actual output:

```bash
node scripts/gate.mjs --cwd <project-root> --json
```

It runs `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo nextest run` + `cargo test --doc` (or `cargo test`), `cargo deny check` (if `deny.toml` exists), and `cargo machete` (marking missing optional tools as `degraded`). If `unsafe` was added or modified, also run `cargo +nightly miri test` when Miri is installed (otherwise report `degraded: miri not installed`).
