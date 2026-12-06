#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ASSETS_DIR = path.resolve(__dirname, "..", "assets");

const VALID_KINDS = ["cli", "lib", "service", "workspace", "rune-gui"];

function parseArgs(argv) {
  const opts = { kind: "cli", name: null, dir: process.cwd(), json: false, dryRun: false };
  const positional = [];
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--json") opts.json = true;
    else if (arg === "--dry-run") opts.dryRun = true;
    else if ((arg === "--dir" || arg === "--cwd") && argv[i + 1]) {
      opts.dir = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith("--dir=")) {
      opts.dir = path.resolve(arg.slice("--dir=".length));
    } else if (arg.startsWith("--cwd=")) {
      opts.dir = path.resolve(arg.slice("--cwd=".length));
    } else if (!arg.startsWith("-")) {
      positional.push(arg);
    }
  }
  if (positional[0]) opts.kind = positional[0];
  if (positional[1]) opts.name = positional[1];
  return opts;
}

function buildFiles(kind, name, lintsSnippet) {
  const files = {};
  const crateName = name.replace(/[^a-zA-Z0-9_-]/g, "-");
  const modName = crateName.replace(/-/g, "_");

  files["clippy.toml"] = fs.readFileSync(path.join(ASSETS_DIR, "clippy.toml"), "utf8");
  files["deny.toml"] = fs.readFileSync(path.join(ASSETS_DIR, "deny.toml"), "utf8");
  files["justfile"] = fs.readFileSync(path.join(ASSETS_DIR, "justfile"), "utf8");
  files[".gitignore"] = "target/\n.ohmyrust/cache/\n";
  files[".ohmyrust/project.json"] = JSON.stringify(
    {
      kind,
      name: crateName,
      lints: "beautiful-rust",
      gui: kind === "rune-gui" ? "anomalyco/rune" : null,
      created_at: new Date().toISOString(),
    },
    null,
    2
  ) + "\n";

  if (kind === "cli") {
    files["Cargo.toml"] = [
      "[package]",
      `name = "${crateName}"`,
      'version = "0.1.0"',
      'edition = "2024"',
      "",
      "[dependencies]",
      'anyhow = "1"',
      'clap = { version = "4", features = ["derive"] }',
      'tracing = "0.1"',
      'tracing-subscriber = { version = "0.3", features = ["env-filter"] }',
      "",
      lintsSnippet,
    ].join("\n");
    files["src/main.rs"] = [
      "use anyhow::Result;",
      "use clap::Parser;",
      "",
      "#[derive(Debug, Parser)]",
      `#[command(name = "${crateName}", about = "CLI built with ohmyrust")]`,
      "struct Args {",
      "    #[arg(short, long)]",
      "    verbose: bool,",
      "}",
      "",
      "fn run(args: &Args) -> Result<()> {",
      "    tracing::info!(verbose = args.verbose, \"starting\");",
      "    Ok(())",
      "}",
      "",
      "fn main() -> Result<()> {",
      "    tracing_subscriber::fmt::init();",
      "    let args = Args::parse();",
      "    run(&args)",
      "}",
      "",
    ].join("\n");
  } else if (kind === "lib") {
    files["Cargo.toml"] = [
      "[package]",
      `name = "${crateName}"`,
      'version = "0.1.0"',
      'edition = "2024"',
      "",
      "[dependencies]",
      'thiserror = "2"',
      "",
      lintsSnippet,
    ].join("\n");
    files["src/lib.rs"] = [
      "#[derive(Debug, thiserror::Error)]",
      "pub enum Error {",
      '    #[error("invalid input: {0}")]',
      "    InvalidInput(String),",
      "}",
      "",
      `pub fn greet(target: &str) -> Result<String, Error> {`,
      "    if target.trim().is_empty() {",
      '        return Err(Error::InvalidInput("target must not be empty".to_owned()));',
      "    }",
      '    Ok(format!("hello, {target}"))',
      "}",
      "",
      "#[cfg(test)]",
      "mod tests {",
      "    use super::*;",
      "",
      "    #[test]",
      "    fn greet_rejects_empty() {",
      '        assert!(greet("  ").is_err());',
      "    }",
      "}",
      "",
    ].join("\n");
  } else if (kind === "service") {
    files["Cargo.toml"] = [
      "[package]",
      `name = "${crateName}"`,
      'version = "0.1.0"',
      'edition = "2024"',
      "",
      "[dependencies]",
      'anyhow = "1"',
      'axum = "0.8"',
      'serde = { version = "1", features = ["derive"] }',
      'serde_json = "1"',
      'thiserror = "2"',
      'tokio = { version = "1", features = ["macros", "rt-multi-thread", "signal"] }',
      'tracing = "0.1"',
      'tracing-subscriber = { version = "0.3", features = ["env-filter"] }',
      "",
      lintsSnippet,
    ].join("\n");
    files["src/main.rs"] = [
      "use anyhow::Result;",
      "use axum::{Json, Router, routing::get};",
      "use serde::Serialize;",
      "",
      "#[derive(Serialize)]",
      "struct Health {",
      "    status: &'static str,",
      "}",
      "",
      "async fn health() -> Json<Health> {",
      '    Json(Health { status: "ok" })',
      "}",
      "",
      "#[tokio::main]",
      "async fn main() -> Result<()> {",
      "    tracing_subscriber::fmt::init();",
      '    let app = Router::new().route("/health", get(health));',
      '    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;',
      "    axum::serve(listener, app).await?;",
      "    Ok(())",
      "}",
      "",
    ].join("\n");
  } else if (kind === "workspace") {
    const wsLints = lintsSnippet
      .replace("[lints.rust]", "[workspace.lints.rust]")
      .replace("[lints.clippy]", "[workspace.lints.clippy]");
    files["Cargo.toml"] = [
      "[workspace]",
      'resolver = "2"',
      'members = ["crates/core"]',
      "",
      "[workspace.dependencies]",
      'thiserror = "2"',
      'serde = { version = "1", features = ["derive"] }',
      "",
      wsLints,
    ].join("\n");
    files["crates/core/Cargo.toml"] = [
      "[package]",
      `name = "${crateName}-core"`,
      'version = "0.1.0"',
      'edition = "2024"',
      "",
      "[dependencies]",
      "thiserror = { workspace = true }",
      "",
      "[lints]",
      "workspace = true",
      "",
    ].join("\n");
    files["crates/core/src/lib.rs"] = [
      "pub fn version() -> &'static str {",
      '    env!("CARGO_PKG_VERSION")',
      "}",
      "",
      "#[cfg(test)]",
      "mod tests {",
      "    use super::*;",
      "",
      "    #[test]",
      "    fn version_is_present() {",
      "        assert!(!version().is_empty());",
      "    }",
      "}",
      "",
    ].join("\n");
  } else if (kind === "rune-gui") {
    files["Cargo.toml"] = [
      "[package]",
      `name = "${crateName}"`,
      'version = "0.1.0"',
      'edition = "2024"',
      "",
      "# Pin a concrete commit rev from anomalyco/rune dev branch before building.",
      "[dependencies]",
      '# rune = { git = "https://github.com/anomalyco/rune", rev = "<pin-dev-commit>" }',
      '# rune-kit = { git = "https://github.com/anomalyco/rune", rev = "<pin-dev-commit>" }',
      "",
      lintsSnippet,
    ].join("\n");
    files["src/main.rs"] = [
      `// ${modName}: wire anomalyco/rune App + headless PNG/AccessKit test harness here.`,
      "fn greeting() -> &'static str {",
      '    "Pin anomalyco/rune dev rev in Cargo.toml to enable GPU + headless UI."',
      "}",
      "",
      "fn main() {",
      '    println!("{}", greeting());',
      "}",
      "",
      "#[cfg(test)]",
      "mod tests {",
      "    use super::*;",
      "",
      "    #[test]",
      "    fn greeting_is_non_empty() {",
      "        assert!(!greeting().is_empty());",
      "    }",
      "}",
      "",
    ].join("\n");
  }

  return files;
}

export function scaffoldProject(opts) {
  if (!VALID_KINDS.includes(opts.kind)) {
    return {
      status: "error",
      exit_code: 2,
      error: `Invalid kind '${opts.kind}'. Valid: ${VALID_KINDS.join(", ")}`,
    };
  }
  if (!opts.name) {
    return {
      status: "error",
      exit_code: 2,
      error: "Project name required: scaffold.mjs <kind> <name>",
    };
  }
  if (!/^[a-zA-Z][a-zA-Z0-9_-]*$/.test(opts.name)) {
    return {
      status: "error",
      exit_code: 2,
      error: `Invalid crate name '${opts.name}'. Use letters, digits, '-' or '_', starting with a letter.`,
    };
  }

  const baseDir = opts.dir || opts.cwd || process.cwd();
  const targetDir = path.resolve(baseDir, opts.name);
  if (fs.existsSync(targetDir) && fs.readdirSync(targetDir).length > 0) {
    return {
      status: "error",
      exit_code: 2,
      error: `Target directory already exists and is not empty: ${targetDir}`,
    };
  }

  const lintsSnippet = fs.readFileSync(path.join(ASSETS_DIR, "lints.toml"), "utf8");
  const files = buildFiles(opts.kind, opts.name, lintsSnippet);
  const created = Object.keys(files);

  if (!opts.dryRun) {
    for (const [rel, content] of Object.entries(files)) {
      const dest = path.join(targetDir, rel);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      fs.writeFileSync(dest, content, "utf8");
    }
  }

  return {
    status: "ok",
    exit_code: 0,
    kind: opts.kind,
    name: opts.name,
    path: targetDir,
    dry_run: Boolean(opts.dryRun),
    files: created,
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  const res = scaffoldProject(opts);
  if (opts.json) {
    console.log(JSON.stringify(res, null, 2));
  } else if (res.status === "error") {
    console.error(`Error: ${res.error}`);
  } else {
    console.log(`ohmyrust new (${res.kind}) -> ${res.path} (${res.files.length} files)`);
    for (const f of res.files) console.log(`  + ${f}`);
  }
  process.exit(res.exit_code);
}
