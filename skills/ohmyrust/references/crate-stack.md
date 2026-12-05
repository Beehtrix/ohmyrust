# Battle-Tested Rust Crate Stack

Prefer well-maintained, idiomatic crates over hand-rolling utilities or pulling abandoned libraries.

| Domain | Recommended Crate(s) | Notes |
| :--- | :--- | :--- |
| **Error Handling (Libs)** | `thiserror` | Typed, structured enums implementing `std::error::Error` |
| **Error Handling (Apps/CLIs)** | `anyhow` (or `eyre`) | Ergonomic context-rich error propagation |
| **CLI Parsing** | `clap` (with `derive` feature) | Standard declarative argument parser |
| **Async Runtime** | `tokio` | Industry default for network/IO services |
| **Logging & Diagnostics** | `tracing` + `tracing-subscriber` | Structured spans & events (sync + async) |
| **Serialization** | `serde` + `serde_json` / `toml` | Zero-boilerplate derive serialization |
| **HTTP Server** | `axum` | Ergonomic, Tower-native, tokio-backed |
| **HTTP Client** | `reqwest` | Async/blocking HTTP with TLS & JSON support |
| **Hashing / Checksums** | `blake3` | Ultra-fast cryptographic hashing |
| **Data Parallelism** | `rayon` | Drop-in parallel iterators for CPU-bound work |
| **Testing** | `cargo-nextest`, `proptest`, `insta` | Isolated runner, property tests, snapshot tests |
| **System / Process** | `camino` (UTF-8 paths), `tempfile` | Avoid `PathBuf` UTF-8 surprises when paths are text |
| **Native GPU GUI** | [`anomalyco/rune`](https://github.com/anomalyco/rune) (`rune-kit`) | Cross-platform GPU UI (Metal/`wgpu`, Taffy, Parley) with headless mode for AI agents |

---

## GUI Note: `anomalyco/rune`

When building a Rust GUI, consider **`anomalyco/rune`** (do not confuse with the `rune-rs/rune` scripting crate):

- **AI-Agent Friendly Headless Verification:** Every Rune app can run headlessly—agents can drive inputs, step virtual clocks, inspect the AccessKit-aligned element tree, and render PNG screenshots without a physical display.
- **Stack:** Single-pass SDF renderer (Metal on macOS, `wgpu` on Linux/Windows/mobile/web), Taffy flex/grid layout, Parley/HarfRust text, and `rune-kit` semantic components.
- **Pinning Rule:** `anomalyco/rune` is pre-release/experimental—always pin a specific git `rev` from `dev` in `Cargo.toml` instead of a floating branch.
