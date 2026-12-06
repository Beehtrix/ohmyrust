<p align="center">
  <img src="docs/logo.svg" alt="ohmyrust logo" width="72" height="72">
</p>

<h1 align="center">ohmyrust</h1>

<p align="center">
  <strong>The Rust AI-agent skill &amp; deterministic CLI toolkit for starting, caching, linting, testing, and porting Rust projects.</strong><br>
  Stop coding agents from stacking conflicting wrappers, bloating <code>./target</code>, cloning around the borrow checker, or shipping <code>.unwrap()</code> in production.<br>
  <a href="https://agnogad.github.io/ohmyrust/"><strong>Live Docs →</strong></a> ·
  <a href="#install"><strong>Install</strong></a> ·
  <a href="#tool-matrix"><strong>Tool Matrix</strong></a> ·
  <a href="#standalone-cli-tools-zero-ai-required"><strong>CLI Tools</strong></a> ·
  <a href="#hard-invariants"><strong>Invariants</strong></a> ·
  <a href="#repository-layout"><strong>Layout</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/deps-0-161614" alt="Zero dependencies">
  <img src="https://img.shields.io/badge/layers-5-d9532f" alt="5 tooling layers">
  <img src="https://img.shields.io/badge/cli%20tools-7-161614" alt="7 CLI scripts">
  <img src="https://img.shields.io/badge/references-7-d9532f" alt="7 reference guides">
  <img src="https://img.shields.io/badge/agents-6%20supported-161614" alt="6 coding agents">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d9532f" alt="MIT license"></a>
</p>

---

## Why `ohmyrust`?

AI coding agents can write Rust that compiles—yet still burn context and disk on slow rebuilds, conflicting `RUSTC_WRAPPER` configs, `tokio` executor stalls, and brittle `.unwrap()` panics. `ohmyrust` gives agents a deterministic **audit → scaffold → build → gate** loop:

| Failure Mode (Without `ohmyrust`) | Guardrail (With `ohmyrust`) |
|---|---|
| Stacking `kache`, `sccache`, and `cargo-steward` as `RUSTC_WRAPPER` | `doctor.mjs` detects wrapper conflicts upfront and exits `2` |
| `./target` swells to tens of GB across autonomous agent commits | Enforces `cargo-gc` (single worktree) or `cargo-steward` (multi-worktree) |
| `.unwrap()`, `bool` flags, silent `as` casts, `std::sync::Mutex` across `.await` | `init.mjs` scaffolds `BeautifulRust`-grade `clippy.toml` + `[lints]` + `deny.toml` |
| Agent claims "tests pass" while skipping `fmt`, `clippy`, or missing tools | `gate.mjs` runs all gates and explicitly marks missing tools as `degraded` |
| Blindly rewriting a whole app in Rust or guessing GUI/async crates | Routes to `fast-anything` / `rust-anything`, `crate-stack.md`, and `anomalyco/rune` |

---

## Tool Matrix

`ohmyrust` organizes the modern Rust AI-agent ecosystem into **5 non-conflicting layers**:

| Layer | Tools &amp; Repos | Role | Reference |
|---|---|---|---|
| **1. Build Cache &amp; `./target` Hygiene** | [`kunobi-ninja/kache`](https://github.com/kunobi-ninja/kache) · [`0xdoublesharp/cargo-steward`](https://github.com/0xdoublesharp/cargo-steward) · [`leostera/cargo-gc`](https://github.com/leostera/cargo-gc) · [`Swatinem/rust-cache`](https://github.com/Swatinem/rust-cache) · `mold` / `lld` | Content-addressed caching, multi-worktree CoW warm starts, `./target` compaction, CI cache, fast linking | [`build-and-cache.md`](skills/ohmyrust/references/build-and-cache.md) |
| **2. Fast Inner Loop &amp; Testing** | [`indexable-inc/blaze`](https://github.com/indexable-inc/blaze) (ex-`ra-jit`) · [`makepad/relax`](https://github.com/makepad/relax) · `rustc_codegen_cranelift` · `bacon` · `cargo-nextest` · `cargo-llvm-cov` · `cargo-mutants` · `cargo-hakari` | MIR/JIT incremental builds, live hot-patching, Cranelift dev codegen, isolated tests, coverage &amp; mutation feedback | [`fast-iteration.md`](skills/ohmyrust/references/fast-iteration.md) |
| **3. Idiomatic Rust, Pitfalls &amp; Lints** | [`morganlinton/BeautifulRust`](https://github.com/morganlinton/BeautifulRust) · `cargo-deny` · `cargo-audit` · `cargo-machete` · `miri` | `max-fn-params-bools = 0`, no prod `.unwrap()`, `// SAFETY:` &amp; `reason = "..."`, `await_holding_lock = "deny"`, UB &amp; supply-chain checks | [`idiomatic-and-lints.md`](skills/ohmyrust/references/idiomatic-and-lints.md) · [`agent-pitfalls.md`](skills/ohmyrust/references/agent-pitfalls.md) |
| **4. Porting to Rust** | [`EL4CTEO/fast-anything`](https://github.com/EL4CTEO/fast-anything) · [`erkamyaman/rust-anything`](https://github.com/erkamyaman/rust-anything) | Profile &amp; rewrite the slow 5% (`fast-anything`) or migrate modules piece-by-piece with recorded parity checks (`rust-anything`) | [`porting-to-rust.md`](skills/ohmyrust/references/porting-to-rust.md) |
| **5. Crate Stack, Blueprints &amp; GPU GUI** | `thiserror` / `anyhow` · `tokio` · `clap` · `serde` · `axum` · `reqwest` · `tracing` · `blake3` · `rayon` · [`anomalyco/rune`](https://github.com/anomalyco/rune) | Battle-tested ecosystem defaults, 5 starter blueprints, and headless-first GPU GUI (`rune-kit`, Metal/`wgpu`, AccessKit tree &amp; PNG verification) | [`crate-stack.md`](skills/ohmyrust/references/crate-stack.md) · [`project-templates.md`](skills/ohmyrust/references/project-templates.md) |

---

## Install

Requires Node.js 18+. Zero runtime dependencies.

```bash
node bin/install.js
```

The installer detects installed coding agents on your machine and copies `skills/ohmyrust/` into each one:

| Agent | Global Install Path |
|---|---|
| **Claude Code** | `~/.claude/skills/ohmyrust` |
| **Codex CLI** | `~/.codex/skills/ohmyrust` |
| **Google Antigravity / Gemini CLI** | `~/.gemini/skills/ohmyrust` |
| **Cursor** | `~/.cursor/skills/ohmyrust` |
| **OpenCode** | `~/.config/opencode/skills/ohmyrust` |
| **Shared `.agents`** | `~/.agents/skills/ohmyrust` |

```bash
node bin/install.js --target claude      # install for a specific agent
node bin/install.js --project /path/repo # install into <repo>/.agents/skills/ohmyrust
node bin/install.js --all                # install to all agent directories
```

---

## Standalone CLI Tools (Zero AI Required)

Every script in `skills/ohmyrust/scripts/` is zero-dependency Node.js, supports `--json`, and returns exit `0` (clean) or `2` (blocking issue / failure). You can invoke any command directly or via the unified dispatcher `node skills/ohmyrust/scripts/ohmyrust.mjs <cmd>`.

### 1. `new` (`scaffold.mjs`) — Bootstrap a Lint-Clean Rust Project

```bash
node skills/ohmyrust/scripts/ohmyrust.mjs new cli my-app --cwd /path/to/parent --json
```

Scaffolds `cli`, `lib`, `service`, `workspace`, or `rune-gui` with `Cargo.toml`, `src/`, `clippy.toml`, `deny.toml`, `justfile`, and `.ohmyrust/project.json`.

### 2. `doctor` (`doctor.mjs`) — Audit Toolchain &amp; Conflicts

```bash
node skills/ohmyrust/scripts/ohmyrust.mjs doctor --json --cwd /path/to/rust-project
```

Checks `rustc`, `cargo`, `rustfmt`, `clippy`, installed ecosystem tools (`kache`, `cargo-gc`, `cargo-steward`, `cargo-hakari`, `blaze`, `relax`, `bacon`, `cargo-nextest`, `cargo-deny`, `cargo-audit`, `cargo-machete`, `cargo-llvm-cov`, `cargo-mutants`, `rust-anything`, `fast-anything`, `mold`, `lld`, `just`), `RUSTC_WRAPPER` conflicts, and project config files.

### 3. `init` (`init.mjs`) — Scaffold Lints, `deny.toml`, `justfile`, CI &amp; Linker

```bash
node skills/ohmyrust/scripts/ohmyrust.mjs init --cwd /path/to/rust-project --dry-run
node skills/ohmyrust/scripts/ohmyrust.mjs init --cwd /path/to/rust-project --apply --linker mold --ci github
```

Idempotently adds [`clippy.toml`](skills/ohmyrust/assets/clippy.toml), [`deny.toml`](skills/ohmyrust/assets/deny.toml), [`justfile`](skills/ohmyrust/assets/justfile), `[lints]` / `[workspace.lints]` ([`lints.toml`](skills/ohmyrust/assets/lints.toml)) into `Cargo.toml`, optional `.github/workflows/ci.yml` ([`ci.yml`](skills/ohmyrust/assets/ci.yml)), optional `.cargo/config.toml` (`mold` or `lld`), and `.ohmyrust/project.json`.

### 4. `audit` (`audit.mjs`) — Zero-Compile 12-Rule Static Scan

```bash
node skills/ohmyrust/scripts/ohmyrust.mjs audit --cwd /path/to/rust-project --exclude generated --json
node skills/ohmyrust/scripts/ohmyrust.mjs audit --list-rules --json
```

Scans `.rs` files and `Cargo.toml` in milliseconds for `PROD_UNWRAP`, `PROD_PANIC_MACRO`, `UNDOCUMENTED_UNSAFE`, `ALLOW_WITHOUT_REASON`, `DBG_OR_TODO`, `RAW_BOOL_PARAM`, `BOX_DYN_ERROR_API`, `BLOCKING_IN_ASYNC_FILE`, `SILENT_ERROR_DROP`, `CLONE_DENSITY`, `UNPINNED_GIT_DEP`, and `TOKIO_FULL_IN_LIB` (exempting `#[cfg(test)]` and `tests/`, with waiver support in `.ohmyrust/project.json`), returning a `0–100` score.

### 5. `clean` (`clean.mjs`) — Measure &amp; Compact `./target`

```bash
node skills/ohmyrust/scripts/ohmyrust.mjs clean --cwd /path/to/rust-project --apply --min-mb 500 --json
```

Measures `./target` disk size and compacts stale build artifacts via `cargo-gc` or `cargo-steward`.

### 6. `gate` (`gate.mjs`) — Run the Verification Gate

```bash
node skills/ohmyrust/scripts/ohmyrust.mjs gate --cwd /path/to/rust-project --strict --json
```

Runs `audit.mjs`, `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo nextest run` + `cargo test --doc` (or `cargo test`), `cargo deny check`, and `cargo machete` (with `--timeout` protection)—reporting `pass`, `fail`, or `degraded` per gate.

---

## Hard Invariants

1. **One `RUSTC_WRAPPER` only:** Never stack `kache`, `sccache`, and `cargo-steward` in the same Cargo config.
2. **Bounded `./target`:** Wrap long agent build loops with `cargo gc` or `cargo steward`.
3. **No production panics:** `.unwrap()` / `.expect()` are allowed in `#[cfg(test)]` only.
4. **Explicit `unsafe` &amp; suppressions:** Every `unsafe` block needs `// SAFETY:`; every `#[allow(...)]` needs `reason = "..."`.
5. **Honest verification:** Missing tools are reported as `degraded`, never silently treated as passing.

---

## Repository Layout

```text
ohmyrust/
├── bin/install.js           # Cross-agent skill installer
├── docs/                    # GitHub Pages site & logo.svg
├── skills/ohmyrust/
│   ├── SKILL.md             # Tier-2 core instructions & decision router
│   ├── agents/openai.yaml   # Codex compatibility metadata
│   ├── assets/              # clippy.toml, lints.toml, deny.toml, justfile, ci.yml
│   ├── references/          # Tier-3 deep guides (7 files)
│   └── scripts/             # ohmyrust.mjs, scaffold.mjs, doctor.mjs, init.mjs, audit.mjs, clean.mjs, gate.mjs
└── test/doctor.test.mjs     # Node test suite
```

## Tests

```bash
npm test
```
