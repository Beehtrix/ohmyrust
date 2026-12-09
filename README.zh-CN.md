<p align="center">
  <img src="docs/logo.png" alt="ohmyrust" width="280">
</p>

<p align="center">
  <strong>纯 Rust 零依赖 AI 编程代理技能与确定性 CLI 工具集，用于启动、缓存、Lint、测试和迁移 Rust 项目。</strong><br>
  防止编程代理堆叠冲突的包装器、让 <code>./target</code> 膨胀、用 <code>.clone()</code> 绕过借用检查器或在生产代码中留下 <code>.unwrap()</code>。<br>
  <a href="https://agnogad.github.io/ohmyrust/"><strong>在线文档 →</strong></a> ·
  <a href="#安装"><strong>安装</strong></a> ·
  <a href="#独立-cli-工具无需-ai"><strong>CLI 工具</strong></a> ·
  <a href="#核心不变量"><strong>核心不变量</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/deps-0-161614" alt="零依赖">
  <img src="https://img.shields.io/badge/pure-Rust-d9532f" alt="纯 Rust">
  <img src="https://img.shields.io/badge/audit%20rules-18-161614" alt="18 条审计规则">
  <img src="https://img.shields.io/badge/references-7-d9532f" alt="7 份参考指南">
  <img src="https://img.shields.io/badge/agents-6%20supported-161614" alt="支持 6 种代理">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d9532f" alt="MIT 协议"></a>
  <img src="https://img.shields.io/badge/Made%20in-T%C3%BCrkiye%20%F0%9F%87%B9%F0%9F%87%B7-E30A17" alt="Made in Türkiye">
</p>

<p align="center">
  <strong>语言：</strong>
  <a href="README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">中文</a>
</p>

---

## 为什么选择 `ohmyrust`？

AI 编程代理可以写出能编译的 Rust 代码，但仍常因缓慢的重编译、冲突的 `RUSTC_WRAPPER`、`tokio` 阻塞和脆弱的 `.unwrap()` 浪费上下文与磁盘。`ohmyrust` 通过零依赖的单一二进制文件提供确定性的 **audit → scaffold → build → gate** 闭环。

## 安装

纯 Rust（`edition = "2024"`），零外部 crate 依赖。

```bash
cargo install ohmyrust
ohmyrust install --mcp
```

## 独立 CLI 工具（无需 AI）

所有子命令均支持 `--json`，返回 `0`（通过）或 `2`（阻塞问题 / 失败）：

- `ohmyrust new <cli|lib|service|workspace|rune-gui|gpui|iced|egui> <name>` — 创建带 `BeautifulRust` 规则的新项目。
- `ohmyrust doctor` — 检查工具链、`RUSTC_WRAPPER` 冲突、edition 与项目配置。
- `ohmyrust init --apply [--linker mold] [--ci github] [--hooks]` — 初始化 `clippy.toml`、`[lints]`、`deny.toml`、`justfile`、CI 与 Git 钩子。
- `ohmyrust audit [--strict] [--format sarif|github]` — 零编译 18 条静态规则扫描（`0–100` 分）。
- `ohmyrust waive <RULE_ID> --reason "..."` — 在 `.ohmyrust/project.json` 中记录带理由的豁免。
- `ohmyrust fix --apply [--resolve-wrapper kache] [--pin-git]` — 自动应用配置、`rustfmt`、`clippy --fix`、包装器修复与 Git 锁定。
- `ohmyrust gate [--strict] [--fail-fast] [--skip deny,machete]` — 运行完整验证门禁。
- `ohmyrust deps` / `ohmyrust timings [--run]` — 分析 `Cargo.lock` 重复依赖与编译耗时瓶颈。
- `ohmyrust port` — 分析非 Rust 仓库迁移策略（`fast-anything` vs `rust-anything`）。
- `ohmyrust clean [--apply] [--min-mb N]` — 测量并压缩 `./target`（`cargo-gc` / `cargo-steward`）。
- `ohmyrust mcp` — 启动提供 11 个工具的 stdio JSON-RPC 2.0 MCP 服务器。

## 核心不变量

1. **仅保留一个 `RUSTC_WRAPPER`：** 切勿同时配置 `kache`、`sccache` 与 `cargo-steward`。
2. **限制 `./target` 体积：** 长时间构建循环请使用 `cargo gc` 或 `cargo steward`。
3. **生产代码禁止 panic：** `.unwrap()` / `.expect()` 仅限 `#[cfg(test)]`。
4. **显式 `unsafe` 与豁免：** 每个 `unsafe` 块须带 `// SAFETY:`；每个 `#[allow(...)]` 须带 `reason = "..."`。
5. **诚实验证：** 缺失工具会明确标记为 `degraded`，绝不静默放行。

## 测试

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
