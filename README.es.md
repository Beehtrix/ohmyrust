<p align="center">
  <img src="docs/logo.png" alt="ohmyrust" width="280">
</p>

<p align="center">
  <strong>Skill de agente IA en Rust puro y toolkit CLI determinista para iniciar, cachear, hacer lint, probar y portar proyectos Rust.</strong><br>
  Evita que los agentes apilen wrappers conflictivos, inflen <code>./target</code>, evadan el borrow checker con <code>.clone()</code> o envíen <code>.unwrap()</code> a producción.<br>
  <a href="https://agnogad.github.io/ohmyrust/"><strong>Documentación →</strong></a> ·
  <a href="#instalación"><strong>Instalación</strong></a> ·
  <a href="#herramientas-cli-independientes-sin-ia"><strong>Herramientas CLI</strong></a> ·
  <a href="#invariantes-estrictos"><strong>Invariantes</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/deps-0-161614" alt="Cero dependencias">
  <img src="https://img.shields.io/badge/pure-Rust-d9532f" alt="Rust puro">
  <img src="https://img.shields.io/badge/audit%20rules-18-161614" alt="18 reglas de auditoría">
  <img src="https://img.shields.io/badge/references-7-d9532f" alt="7 guías">
  <img src="https://img.shields.io/badge/agents-6%20supported-161614" alt="6 agentes soportados">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-d9532f" alt="Licencia MIT"></a>
  <img src="https://img.shields.io/badge/Made%20in-T%C3%BCrkiye%20%F0%9F%87%B9%F0%9F%87%B7-E30A17" alt="Made in Türkiye">
</p>

<p align="center">
  <strong>Idiomas:</strong>
  <a href="README.md">English</a> ·
  <a href="README.tr.md">Türkçe</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">中文</a>
</p>

---

## ¿Por qué `ohmyrust`?

Los agentes de IA pueden escribir Rust que compila, pero desperdician contexto y disco en compilaciones lentas, conflictos de `RUSTC_WRAPPER`, bloqueos de `tokio` y panics con `.unwrap()`. `ohmyrust` ofrece un ciclo determinista **audit → scaffold → build → gate** en un único binario sin dependencias.

## Instalación

Rust puro (`edition = "2024"`). Cero dependencias externas.

```bash
cargo install ohmyrust
ohmyrust install --mcp
```

## Herramientas CLI independientes (sin IA)

Cada subcomando soporta `--json` y devuelve `0` (limpio) o `2` (problema bloqueante / fallo):

- `ohmyrust new <cli|lib|service|workspace|rune-gui|gpui|iced|egui> <name>` — Crear un proyecto Rust limpio con `BeautifulRust`.
- `ohmyrust doctor` — Auditar toolchain, conflictos de `RUSTC_WRAPPER`, edición y configuración.
- `ohmyrust init --apply [--linker mold] [--ci github] [--hooks]` — Configurar `clippy.toml`, `[lints]`, `deny.toml`, `justfile`, CI y hook de git.
- `ohmyrust audit [--strict] [--format sarif|github]` — Escaneo estático de 18 reglas sin compilar (`0–100`).
- `ohmyrust waive <RULE_ID> --reason "..."` — Registrar una exención justificada en `.ohmyrust/project.json`.
- `ohmyrust fix --apply [--resolve-wrapper kache] [--pin-git]` — Aplicar configs, `rustfmt`, `clippy --fix`, resolución de wrapper y pin git.
- `ohmyrust gate [--strict] [--fail-fast] [--skip deny,machete]` — Ejecutar la puerta de verificación completa.
- `ohmyrust deps` / `ohmyrust timings [--run]` — Detectar duplicados en `Cargo.lock` y crates más lentos.
- `ohmyrust port` — Analizar repositorios no-Rust (`fast-anything` vs `rust-anything`).
- `ohmyrust clean [--apply] [--min-mb N]` — Medir y compactar `./target` con `cargo-gc` / `cargo-steward`.
- `ohmyrust mcp` — Servidor MCP stdio JSON-RPC 2.0 con 11 herramientas.

## Invariantes estrictos

1. **Solo un `RUSTC_WRAPPER`:** Nunca apilar `kache`, `sccache` y `cargo-steward`.
2. **`./target` acotado:** Usar `cargo gc` o `cargo steward` en bucles largos.
3. **Sin panics en producción:** `.unwrap()` / `.expect()` solo en `#[cfg(test)]`.
4. **`unsafe` y supresiones explícitas:** `// SAFETY:` en cada `unsafe`; `reason = "..."` en cada `#[allow(...)]`.
5. **Verificación honesta:** Las herramientas faltantes se reportan como `degraded`, nunca como aprobadas.

## Pruebas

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
