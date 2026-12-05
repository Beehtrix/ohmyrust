# Project Blueprints & Starter Templates

Use these minimal, idiomatic baselines when bootstrapping a new Rust project.

## 1. CLI Application (`clap` + `anyhow` + `tracing`)

```toml
[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

- Keep `main()` thin: parse CLI args, initialize `tracing_subscriber`, call `run(args)` returning `anyhow::Result<()>`.

## 2. Library Crate (`thiserror` + minimal features)

```toml
[dependencies]
thiserror = "2"
```

- Expose a single `Error` enum with `#[derive(Debug, thiserror::Error)]`.
- Avoid `features = ["full"]` on `tokio` or `serde` in library crates—enable only what the library uses.

## 3. Async HTTP Service (`axum` + `tokio` + `tracing`)

```toml
[dependencies]
axum = "0.8"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "signal"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

- Offload CPU/blocking IO with `tokio::task::spawn_blocking`.
- Never hold `std::sync::MutexGuard` across `.await`.

## 4. Workspace Monorepo (`[workspace.dependencies]` + `[workspace.lints]`)

```toml
[workspace]
resolver = "2"
members = ["crates/*"]

[workspace.dependencies]
thiserror = "2"
serde = { version = "1", features = ["derive"] }

[workspace.lints.clippy]
unwrap_used = "deny"
await_holding_lock = "deny"
```

- In each member `Cargo.toml`, add `[lints] workspace = true`.
- If the workspace grows past ~4 crates, add `cargo-hakari` to unify dependency features.

## 5. Headless-Testable GPU GUI (`anomalyco/rune`)

```toml
[dependencies]
rune = { git = "https://github.com/anomalyco/rune", rev = "<pinned-dev-commit>" }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "<pinned-dev-commit>" }
```

- Always pin a specific `rev` from `dev`.
- Write headless tests that step the virtual clock, assert AccessKit element tree state, and snapshot PNGs.
