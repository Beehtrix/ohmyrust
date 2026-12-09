<p align="center">
  <img src="docs/logo.png" alt="ohmyrust" width="280">
</p>

<p align="center">
  <strong>Compétence d'agent IA pur Rust et boîte à outils CLI déterministe pour démarrer, mettre en cache, linter, tester et porter des projets Rust.</strong><br>
  Empêchez les agents de code d'empiler des wrappers incompatibles, de gonfler <code>./target</code>, de contourner le borrow checker avec <code>.clone()</code> ou de livrer des <code>.unwrap()</code> en production.<br>
  <a href="https://agnogad.github.io/ohmyrust/"><strong>Documentation →</strong></a> ·
  <a href="#installation"><strong>Installation</strong></a> ·
  <a href="#outils-cli-autonomes-sans-ia"><strong>Outils CLI</strong></a> ·
  <a href="#invariants-stricts"><strong>Invariants</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/deps-0-161614" alt="Zéro dépendance">
  <img src="https://img.shields.io/badge/pure-Rust-d9532f" alt="Pur Rust">
  <img src="https://img.shields.io/badge/audit%20rules-24-161614" alt="24 règles d'audit">
  <img src="https://img.shields.io/badge/references-7-d9532f" alt="7 guides">
  <img src="https://img.shields.io/badge/agents-6%20supported-161614" alt="6 agents supportés">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d9532f" alt="Licence MIT"></a>
  <img src="https://img.shields.io/badge/Made%20in-T%C3%BCrkiye%20%F0%9F%87%B9%F0%9F%87%B7-E30A17" alt="Made in Türkiye">
</p>

<p align="center">
  <strong>Langues :</strong>
  <a href="README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">中文</a>
</p>

---

## Pourquoi `ohmyrust` ?

Les agents IA peuvent écrire du Rust qui compile tout en gaspillant du contexte et du disque avec des recompilations lentes, des `RUSTC_WRAPPER` en conflit, des blocages `tokio` et des panics `.unwrap()`. `ohmyrust` fournit une boucle déterministe **audit → scaffold → build → gate** dans un binaire unique sans dépendance.

## Installation

Pur Rust (`edition = "2024"`). Zéro dépendance externe.

```bash
cargo install ohmyrust
ohmyrust install --mcp
```

## Outils CLI autonomes (sans IA)

Chaque sous-commande supporte `--json` et retourne `0` (propre) ou `2` (problème bloquant / échec) :

- `ohmyrust new <cli|lib|service|workspace|rune-gui|gpui|iced|egui> <name>` — Créer un projet Rust propre avec `BeautifulRust`.
- `ohmyrust doctor` — Vérifier la toolchain, les conflits `RUSTC_WRAPPER`, l'édition et la config.
- `ohmyrust init --apply [--linker mold] [--ci github] [--hooks]` — Configurer `clippy.toml`, `[lints]`, `deny.toml`, `justfile`, CI et hook git.
- `ohmyrust audit [--strict] [--format sarif|github]` — Analyse statique 24 règles sans compilation (`0–100`).
- `ohmyrust waive <RULE_ID> --reason "..."` — Enregistrer une dérogation justifiée dans `.ohmyrust/project.json`.
- `ohmyrust fix --apply [--resolve-wrapper kache] [--pin-git]` — Appliquer configs, `rustfmt`, `clippy --fix`, résolution de wrapper et pin git.
- `ohmyrust gate [--strict] [--fail-fast] [--skip deny,machete]` — Exécuter la porte de vérification complète.
- `ohmyrust deps` / `ohmyrust timings [--run]` — Détecter les doublons `Cargo.lock` et les crates les plus lents.
- `ohmyrust port` — Analyser un dépôt non-Rust (`fast-anything` vs `rust-anything`).
- `ohmyrust clean [--apply] [--min-mb N]` — Mesurer et compacter `./target` via `cargo-gc` / `cargo-steward`.
- `ohmyrust mcp` — Serveur MCP stdio JSON-RPC 2.0 exposant 11 outils.

## Invariants stricts

1. **Un seul `RUSTC_WRAPPER` :** Ne jamais empiler `kache`, `sccache` et `cargo-steward`.
2. **`./target` borné :** Encadrer les longues boucles avec `cargo gc` ou `cargo steward`.
3. **Pas de panics en production :** `.unwrap()` / `.expect()` uniquement dans `#[cfg(test)]`.
4. **`unsafe` et suppressions explicites :** `// SAFETY:` requis pour `unsafe`; `reason = "..."` requis pour `#[allow(...)]`.
5. **Vérification honnête :** Les outils manquants sont signalés `degraded`, jamais ignorés.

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
