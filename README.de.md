<p align="center">
  <img src="docs/logo.png" alt="ohmyrust" width="280">
</p>

<p align="center">
  <strong>Reiner Rust-AI-Agent-Skill und deterministisches CLI-Toolkit zum Starten, Cachen, Linten, Testen und Portieren von Rust-Projekten.</strong><br>
  Verhindern Sie, dass Coding-Agents widersprüchliche Wrapper stapeln, <code>./target</code> aufblähen, den Borrow-Checker mit <code>.clone()</code> umgehen oder <code>.unwrap()</code> in Produktion liefern.<br>
  <a href="https://agnogad.github.io/ohmyrust/"><strong>Live-Doku →</strong></a> ·
  <a href="#installation"><strong>Installation</strong></a> ·
  <a href="#tool-matrix"><strong>Tool-Matrix</strong></a> ·
  <a href="#eigenständige-cli-tools-keine-ki-erforderlich"><strong>CLI-Tools</strong></a> ·
  <a href="#harte-invarianten"><strong>Invarianten</strong></a> ·
  <a href="#repository-struktur"><strong>Struktur</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/deps-0-161614" alt="Keine Abhängigkeiten">
  <img src="https://img.shields.io/badge/pure-Rust-d9532f" alt="Reines Rust">
  <img src="https://img.shields.io/badge/audit%20rules-24-161614" alt="24 Audit-Regeln">
  <img src="https://img.shields.io/badge/references-7-d9532f" alt="7 Referenz-Guides">
  <img src="https://img.shields.io/badge/agents-6%20supported-161614" alt="6 Agents unterstützt">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d9532f" alt="MIT-Lizenz"></a>
  <img src="https://img.shields.io/badge/Made%20in-T%C3%BCrkiye%20%F0%9F%87%B9%F0%9F%87%B7-E30A17" alt="Made in Türkiye">
</p>

<p align="center">
  <strong>Sprachen:</strong>
  <a href="README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">中文</a>
</p>

---

## Warum `ohmyrust`?

KI-Coding-Agents schreiben kompilierbaren Rust-Code – verschwenden aber Kontext und Speicherplatz durch langsame Rebuilds, widersprüchliche `RUSTC_WRAPPER`-Configs, `tokio`-Executor-Blockaden und fragile `.unwrap()`-Panics. `ohmyrust` bietet eine deterministische **audit → scaffold → build → gate**-Schleife in einer einzigen Binary ohne Abhängigkeiten.

## Installation

Reines Rust (`edition = "2024"`). Keine externen Crate-Abhängigkeiten.

```bash
cargo install ohmyrust
ohmyrust install --mcp
```

## Eigenständige CLI-Tools (Keine KI erforderlich)

Jeder Unterbefehl unterstützt `--json` und gibt Exit `0` (sauber) oder `2` (blockierendes Problem / Fehler) zurück:

- `ohmyrust new <cli|lib|service|workspace|rune-gui|gpui|iced|egui> <name>` — Neues Rust-Projekt mit `BeautifulRust`-Lints erstellen.
- `ohmyrust doctor` — Toolchain, `RUSTC_WRAPPER`-Konflikte, Edition und Projektkonfiguration prüfen.
- `ohmyrust init --apply [--linker mold] [--ci github] [--hooks]` — `clippy.toml`, `[lints]`, `deny.toml`, `justfile`, CI und Git-Hook einrichten.
- `ohmyrust audit [--strict] [--format sarif|github]` — 24-Regel-Statikanalyse ohne Kompilierung (`0–100` Score).
- `ohmyrust waive <RULE_ID> --reason "..."` — Begründete Ausnahme in `.ohmyrust/project.json` speichern.
- `ohmyrust fix --apply [--resolve-wrapper kache] [--pin-git]` — Configs, `rustfmt`, `clippy --fix`, Wrapper-Auflösung und Git-Pinning anwenden.
- `ohmyrust gate [--strict] [--fail-fast] [--skip deny,machete]` — Vollständiges Verifikations-Gate (`audit`, `fmt`, `clippy`, `nextest`/`test`, `deny`, `machete`).
- `ohmyrust deps` / `ohmyrust timings [--run]` — Doppelte Crates in `Cargo.lock` und langsamste Crates aus `cargo build --timings` analysieren.
- `ohmyrust port` — Nicht-Rust-Repos analysieren (`fast-anything` vs `rust-anything`).
- `ohmyrust clean [--apply] [--min-mb N]` — `./target`-Größe messen und über `cargo-gc` / `cargo-steward` bereinigen.
- `ohmyrust mcp` — Stdio JSON-RPC 2.0 MCP-Server mit 11 Tools starten.

## Harte Invarianten

1. **Nur ein `RUSTC_WRAPPER`:** Niemals `kache`, `sccache` und `cargo-steward` gleichzeitig konfigurieren.
2. **Begrenztes `./target`:** Lange Agent-Build-Schleifen mit `cargo gc` oder `cargo steward` ausführen.
3. **Keine Panics in Produktion:** `.unwrap()` / `.expect()` sind nur in `#[cfg(test)]` erlaubt.
4. **Explizites `unsafe` & Unterdrückungen:** Jeder `unsafe`-Block benötigt `// SAFETY:`; jedes `#[allow(...)]` benötigt `reason = "..."`.
5. **Ehrliche Verifikation:** Fehlende Tools werden als `degraded` gemeldet, niemals still als bestanden gewertet.

## Tests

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
