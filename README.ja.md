<p align="center">
  <img src="docs/logo.png" alt="ohmyrust" width="280">
</p>

<p align="center">
  <strong>Rustプロジェクトの起動・キャッシュ・リント・テスト・移植を行う、ゼロ依存Pure Rust製AIエージェントスキル＆決定論的CLIツールキット。</strong><br>
  競合するラッパーの重複設定、<code>./target</code> の肥大化、<code>.clone()</code> の乱用、本番コードへの <code>.unwrap()</code> 混入を防ぎます。<br>
  <a href="https://agnogad.github.io/ohmyrust/"><strong>ドキュメント →</strong></a> ·
  <a href="#インストール"><strong>インストール</strong></a> ·
  <a href="#スタンドアロンcliツールai不要"><strong>CLIツール</strong></a> ·
  <a href="#厳格な不変条件"><strong>不変条件</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/deps-0-161614" alt="ゼロ依存">
  <img src="https://img.shields.io/badge/pure-Rust-d9532f" alt="Pure Rust">
  <img src="https://img.shields.io/badge/audit%20rules-24-161614" alt="24監査ルール">
  <img src="https://img.shields.io/badge/references-7-d9532f" alt="7ガイド">
  <img src="https://img.shields.io/badge/agents-6%20supported-161614" alt="6エージェント対応">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d9532f" alt="MITライセンス"></a>
  <img src="https://img.shields.io/badge/Made%20in-T%C3%BCrkiye%20%F0%9F%87%B9%F0%9F%87%B7-E30A17" alt="Made in Türkiye">
</p>

<p align="center">
  <strong>言語:</strong>
  <a href="README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">中文</a>
</p>

---

## なぜ `ohmyrust` なのか？

AIコーディングエージェントはコンパイルが通るRustを書けても、遅いリビルド、競合する `RUSTC_WRAPPER`、非同期ブロッキング、`.unwrap()` パニックでコンテキストとディスクを浪費します。`ohmyrust` はゼロ依存の単一バイナリで決定論的な **audit → scaffold → build → gate** ループを提供します。

## インストール

Pure Rust (`edition = "2024"`)・外部クレート依存ゼロ。

```bash
cargo install ohmyrust
ohmyrust install --mcp
```

## スタンドアロンCLIツール（AI不要）

すべてのサブコマンドは `--json` に対応し、終了コード `0`（正常）または `2`（ブロック要因・失敗）を返します：

- `ohmyrust new <cli|lib|service|workspace|rune-gui|gpui|iced|egui> <name>` — `BeautifulRust` リント付きの新規プロジェクトを作成。
- `ohmyrust doctor` — ツールチェーン、`RUSTC_WRAPPER` 競合、エディション、設定を診断。
- `ohmyrust init --apply [--linker mold] [--ci github] [--hooks]` — `clippy.toml`、`[lints]`、`deny.toml`、`justfile`、CI、Gitフックを導入。
- `ohmyrust audit [--strict] [--format sarif|github]` — コンパイル不要の24ルール静的解析（`0–100` スコア）。
- `ohmyrust waive <RULE_ID> --reason "..."` — `.ohmyrust/project.json` に理由付き例外を記録。
- `ohmyrust fix --apply [--resolve-wrapper kache] [--pin-git]` — 設定、`rustfmt`、`clippy --fix`、ラッパー解決、Git依存固定を自動適用。
- `ohmyrust gate [--strict] [--fail-fast] [--skip deny,machete]` — 統合検証ゲートを実行。
- `ohmyrust deps` / `ohmyrust timings [--run]` — `Cargo.lock` の重複クレートとビルドボトルネックを分析。
- `ohmyrust port` — 非Rustリポジトリの移植戦略を分析（`fast-anything` vs `rust-anything`）。
- `ohmyrust clean [--apply] [--min-mb N]` — `./target` サイズを計測し `cargo-gc` / `cargo-steward` で圧縮。
- `ohmyrust mcp` — 11ツールを公開する stdio JSON-RPC 2.0 MCPサーバーを起動。

## 厳格な不変条件

1. **`RUSTC_WRAPPER` は1つのみ:** `kache`、`sccache`、`cargo-steward` を同時に設定しない。
2. **`./target` の肥大化防止:** 長時間のビルドには `cargo gc` または `cargo steward` を使用。
3. **本番コードでのパニック禁止:** `.unwrap()` / `.expect()` は `#[cfg(test)]` 内のみ許可。
4. **明示的な `unsafe` と抑制:** `unsafe` には `// SAFETY:`、`#[allow(...)]` には `reason = "..."` が必須。
5. **正直な検証:** 未導入ツールは `degraded` として報告し、合格扱いしない。

## テスト

```bash
cargo test
```


---

## Star History

<a href="https://www.star-history.com/#agnogad/ohmyrust&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=agnogad/ohmyrust&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=agnogad/ohmyrust&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=agnogad/ohmyrust&type=Date" />
  </picture>
</a>
