---
name: ohmyrust
description: Autonomous Rust engineering skill and CLI toolkit for AI coding agents. Scaffolds clean Rust projects (CLI, library, Axum service, workspace, anomalyco/rune GUI), audits environments and RUSTC_WRAPPER conflicts (kache, cargo-steward, cargo-gc, rust-cache), accelerates inner loops (blaze, relax, cranelift, bacon, nextest), enforces BeautifulRust lints and 12 static anti-pattern checks, manages ./target disk bloat, and guides parity-verified porting (fast-anything, rust-anything). Do not use for non-Rust projects with no Rust migration goal.
---

# ohmyrust

Actionable Rust engineering workflow for AI coding agents: **bootstrap -> audit -> iterate -> clean -> gate**, backed by zero-dependency deterministic scripts and persistent project memory (`.ohmyrust/project.json`).

## Commands & Execution Flow

Match the user's intent to a command and run its script before editing Rust code:

| Command | Script / Action | When to Use |
|---|---|---|
| `new <kind> <name>` | `node scripts/scaffold.mjs <cli\|lib\|service\|workspace\|rune-gui> <name> [--cwd <dir>] --json` | Starting a new Rust project or workspace with strict lints, `deny.toml`, `justfile`, and `.ohmyrust/project.json` already wired |
| `doctor` | `node scripts/doctor.mjs --json --cwd <root>` | Entering an existing Rust repo: detects installed tools, `RUSTC_WRAPPER` conflicts, `tokio` full-in-lib bloat, and workspace state |
| `init` | `node scripts/init.mjs --cwd <root> --apply [--linker mold] [--ci github]` | Retrofitting an existing Rust repo with `BeautifulRust` lints, `clippy.toml`, `deny.toml`, `justfile`, CI, and `.ohmyrust/project.json` |
| `audit` | `node scripts/audit.mjs --cwd <root> [--strict] [--exclude d1,d2] [--list-rules] --json` | Sub-50ms zero-compile scan for 12 anti-patterns (`PROD_UNWRAP`, `PROD_PANIC_MACRO`, `UNDOCUMENTED_UNSAFE`, `SILENT_ERROR_DROP`, `UNPINNED_GIT_DEP`, `CLONE_DENSITY`, etc.) + `0–100` score & waivers |
| `clean` | `node scripts/clean.mjs --cwd <root> [--apply] [--min-mb N] --json` | Inspecting `./target` disk usage and compacting stale build artifacts via `cargo-gc` or `cargo-steward` |
| `gate` | `node scripts/gate.mjs --cwd <root> [--strict] --json` | Pre-completion gate: runs `audit` -> `fmt` -> `clippy -D warnings` -> `nextest`/`test` -> `doctest` -> `deny` -> `machete` (`--strict` fails on `degraded`) |
| `port` | Read `references/porting-to-rust.md` | Migrating slow 5% hot-paths (`fast-anything`) or full modules (`rust-anything`) with recorded parity verification |

### Step 1: Pre-Flight & Project Memory
1. Check if `.ohmyrust/project.json` exists in `<project-root>`. If present, honor its locked decisions (`kind`, `linker`, `ci`, `gui`, `lints`) instead of re-asking.
2. Run `node scripts/doctor.mjs --json --cwd <project-root>` to inspect installed binaries and detect `RUSTC_WRAPPER` conflicts (`exit_code: 2` blocks until resolved).

### Step 2: Pick One Tool Per Layer (Never Stack Conflicting Wrappers)
- **Build Cache & `./target` Hygiene** ([`references/build-and-cache.md`](references/build-and-cache.md)): `kache` (shared content-addressed `RUSTC_WRAPPER`) OR `cargo-steward` (multi-worktree CoW warm starts) — never both; `cargo-gc` (subcommand wrapper for single-worktree `./target` compaction); `Swatinem/rust-cache@v2` (CI); `mold`/`lld` (fast linker).
- **Fast Inner Loop & Testing** ([`references/fast-iteration.md`](references/fast-iteration.md)): `bacon` + `cargo-nextest` (default), `rustc_codegen_cranelift` (nightly dev codegen), `blaze` (ex-`ra-jit`, MIR incremental), `relax` (live JIT), `cargo-llvm-cov` (`--json` uncovered lines), `cargo-mutants`, `cargo-hakari`.
- **Idiomatic Rust & Agent Guardrails** ([`references/idiomatic-and-lints.md`](references/idiomatic-and-lints.md), [`references/agent-pitfalls.md`](references/agent-pitfalls.md)): `BeautifulRust` (`max-fn-params-bools = 0`, no prod `.unwrap()`, `// SAFETY:`, `reason = "..."`), `await_holding_lock = "deny"`, `cargo-deny`, `cargo-audit`, `miri`.
- **Crates, Blueprints & GPU GUI** ([`references/crate-stack.md`](references/crate-stack.md), [`references/project-templates.md`](references/project-templates.md)): Battle-tested defaults + `anomalyco/rune` (`rune-kit`) for headless-testable GPU GUIs (virtual clock, AccessKit tree, PNG snapshots; pin a specific `dev` git `rev`).

## Non-Negotiable Engineering Floor

1. **One `RUSTC_WRAPPER` only:** Never configure `kache`, `sccache`, and `cargo-steward` simultaneously.
2. **Bounded `./target`:** Run `clean.mjs` or wrap Cargo with `cargo gc` / `cargo steward` in long autonomous loops.
3. **Zero production panics or silent drops:** `.unwrap()`, `.expect()`, and `let _ = <fallible_io>` are banned outside `#[cfg(test)]`.
4. **Explicit `unsafe` & lint suppressions:** Every `unsafe` block requires `// SAFETY:`; every `#[allow(...)]` requires `reason = "..."`.
5. **No lazy `.clone()` / async blocking:** Fix ownership with borrowing (`&str`, `&[T]`) first; never hold `std::sync::MutexGuard` across `.await` or call `std::fs` inside `async fn`.
6. **Honest verification:** Never claim a gate passed if `gate.mjs` or `doctor.mjs` marked it `degraded` or failed.
