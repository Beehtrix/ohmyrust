use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::assets::{CLIPPY_TOML, DENY_TOML, JUSTFILE, LINTS_TOML};
use crate::cli::{ApplyMode, OutputMode};
use crate::fs_util::{iso8601_now, resolve_cwd};
use crate::json::JsonValue;

pub const VALID_KINDS: &[&str] = &["cli", "lib", "service", "workspace", "rune-gui"];

#[derive(Debug, Clone)]
pub struct ScaffoldOptions {
    pub kind: String,
    pub name: Option<String>,
    pub dir: PathBuf,
    pub apply: ApplyMode,
}

#[derive(Debug, Clone)]
pub struct ScaffoldReport {
    pub status: String,
    pub exit_code: i32,
    pub error: Option<String>,
    pub kind: String,
    pub name: Option<String>,
    pub path: Option<PathBuf>,
    pub dry_run: bool,
    pub files: Vec<String>,
}

fn is_valid_crate_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn build_files(kind: &str, name: &str) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let crate_name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let mod_name = crate_name.replace('-', "_");

    files.insert("clippy.toml".to_owned(), CLIPPY_TOML.to_owned());
    files.insert("deny.toml".to_owned(), DENY_TOML.to_owned());
    files.insert("justfile".to_owned(), JUSTFILE.to_owned());
    files.insert(
        ".gitignore".to_owned(),
        "target/\n.ohmyrust/cache/\n".to_owned(),
    );

    let project_meta = JsonValue::from_pairs(vec![
        ("kind", JsonValue::String(kind.to_owned())),
        ("name", JsonValue::String(crate_name.clone())),
        ("lints", JsonValue::String("beautiful-rust".to_owned())),
        (
            "gui",
            if kind == "rune-gui" {
                JsonValue::String("anomalyco/rune".to_owned())
            } else {
                JsonValue::Null
            },
        ),
        ("created_at", JsonValue::String(iso8601_now())),
    ]);
    files.insert(
        ".ohmyrust/project.json".to_owned(),
        format!("{}\n", project_meta.to_pretty_string()),
    );

    match kind {
        "cli" => {
            files.insert(
                "Cargo.toml".to_owned(),
                format!(
                    "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                     [dependencies]\nanyhow = \"1\"\nclap = {{ version = \"4\", features = [\"derive\"] }}\n\
                     tracing = \"0.1\"\ntracing-subscriber = {{ version = \"0.3\", features = [\"env-filter\"] }}\n\n{LINTS_TOML}"
                ),
            );
            files.insert(
                "src/main.rs".to_owned(),
                format!(
                    "use anyhow::Result;\nuse clap::Parser;\n\n#[derive(Debug, Parser)]\n\
                     #[command(name = \"{crate_name}\", about = \"CLI built with ohmyrust\")]\n\
                     struct Args {{\n    #[arg(short, long)]\n    verbose: bool,\n}}\n\n\
                     fn run(args: &Args) -> Result<()> {{\n    tracing::info!(verbose = args.verbose, \"starting\");\n    Ok(())\n}}\n\n\
                     fn main() -> Result<()> {{\n    tracing_subscriber::fmt::init();\n    let args = Args::parse();\n    run(&args)\n}}\n"
                ),
            );
        }
        "lib" => {
            files.insert(
                "Cargo.toml".to_owned(),
                format!(
                    "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                     [dependencies]\nthiserror = \"2\"\n\n{LINTS_TOML}"
                ),
            );
            files.insert(
                "src/lib.rs".to_owned(),
                "#[derive(Debug, thiserror::Error)]\npub enum Error {\n    #[error(\"invalid input: {0}\")]\n    InvalidInput(String),\n}\n\n\
                 pub fn greet(target: &str) -> Result<String, Error> {\n    if target.trim().is_empty() {\n        return Err(Error::InvalidInput(\"target must not be empty\".to_owned()));\n    }\n    Ok(format!(\"hello, {target}\"))\n}\n\n\
                 #[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn greet_rejects_empty() {\n        assert!(greet(\"  \").is_err());\n    }\n}\n"
                    .to_owned(),
            );
        }
        "service" => {
            files.insert(
                "Cargo.toml".to_owned(),
                format!(
                    "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                     [dependencies]\nanyhow = \"1\"\naxum = \"0.8\"\nserde = {{ version = \"1\", features = [\"derive\"] }}\n\
                     serde_json = \"1\"\nthiserror = \"2\"\ntokio = {{ version = \"1\", features = [\"macros\", \"rt-multi-thread\", \"signal\"] }}\n\
                     tracing = \"0.1\"\ntracing-subscriber = {{ version = \"0.3\", features = [\"env-filter\"] }}\n\n{LINTS_TOML}"
                ),
            );
            files.insert(
                "src/main.rs".to_owned(),
                "use anyhow::Result;\nuse axum::{Json, Router, routing::get};\nuse serde::Serialize;\n\n\
                 #[derive(Serialize)]\nstruct Health {\n    status: &'static str,\n}\n\n\
                 async fn health() -> Json<Health> {\n    Json(Health { status: \"ok\" })\n}\n\n\
                 #[tokio::main]\nasync fn main() -> Result<()> {\n    tracing_subscriber::fmt::init();\n    \
                 let app = Router::new().route(\"/health\", get(health));\n    \
                 let listener = tokio::net::TcpListener::bind(\"127.0.0.1:3000\").await?;\n    \
                 axum::serve(listener, app).await?;\n    Ok(())\n}\n"
                    .to_owned(),
            );
        }
        "workspace" => {
            let ws_lints = LINTS_TOML
                .replace("[lints.rust]", "[workspace.lints.rust]")
                .replace("[lints.clippy]", "[workspace.lints.clippy]");
            files.insert(
                "Cargo.toml".to_owned(),
                format!(
                    "[workspace]\nresolver = \"2\"\nmembers = [\"crates/core\"]\n\n\
                     [workspace.dependencies]\nthiserror = \"2\"\nserde = {{ version = \"1\", features = [\"derive\"] }}\n\n{ws_lints}"
                ),
            );
            files.insert(
                "crates/core/Cargo.toml".to_owned(),
                format!(
                    "[package]\nname = \"{crate_name}-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                     [dependencies]\nthiserror = {{ workspace = true }}\n\n[lints]\nworkspace = true\n"
                ),
            );
            files.insert(
                "crates/core/src/lib.rs".to_owned(),
                "pub fn version() -> &'static str {\n    env!(\"CARGO_PKG_VERSION\")\n}\n\n\
                 #[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn version_is_present() {\n        assert!(!version().is_empty());\n    }\n}\n"
                    .to_owned(),
            );
        }
        "rune-gui" => {
            files.insert(
                "Cargo.toml".to_owned(),
                format!(
                    "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
                     # Pin a concrete commit rev from anomalyco/rune dev branch before building.\n\
                     [dependencies]\n\
                     # rune = {{ git = \"https://github.com/anomalyco/rune\", rev = \"<pin-dev-commit>\" }}\n\
                     # rune-kit = {{ git = \"https://github.com/anomalyco/rune\", rev = \"<pin-dev-commit>\" }}\n\n{LINTS_TOML}"
                ),
            );
            files.insert(
                "src/main.rs".to_owned(),
                format!(
                    "// {mod_name}: wire anomalyco/rune App + headless PNG/AccessKit test harness here.\n\
                     fn greeting() -> &'static str {{\n    \"Pin anomalyco/rune dev rev in Cargo.toml to enable GPU + headless UI.\"\n}}\n\n\
                     fn main() {{\n    println!(\"{{}}\", greeting());\n}}\n\n\
                     #[cfg(test)]\nmod tests {{\n    use super::*;\n\n    #[test]\n    fn greeting_is_non_empty() {{\n        assert!(!greeting().is_empty());\n    }}\n}}\n"
                ),
            );
        }
        _ => {}
    }

    files
}

fn error_report(kind: &str, name: Option<&str>, msg: String, apply: ApplyMode) -> ScaffoldReport {
    ScaffoldReport {
        status: "error".to_owned(),
        exit_code: 2,
        error: Some(msg),
        kind: kind.to_owned(),
        name: name.map(str::to_owned),
        path: None,
        dry_run: apply == ApplyMode::DryRun,
        files: Vec::new(),
    }
}

pub fn scaffold_project(opts: &ScaffoldOptions) -> ScaffoldReport {
    let dry_run = opts.apply == ApplyMode::DryRun;
    if !VALID_KINDS.contains(&opts.kind.as_str()) {
        return error_report(
            &opts.kind,
            opts.name.as_deref(),
            format!(
                "Invalid kind '{}'. Valid: {}",
                opts.kind,
                VALID_KINDS.join(", ")
            ),
            opts.apply,
        );
    }

    let Some(name) = opts.name.as_deref() else {
        return error_report(
            &opts.kind,
            None,
            "Project name required: ohmyrust new <kind> <name>".to_owned(),
            opts.apply,
        );
    };

    if !is_valid_crate_name(name) {
        return error_report(
            &opts.kind,
            Some(name),
            format!(
                "Invalid crate name '{name}'. Use letters, digits, '-' or '_', starting with a letter."
            ),
            opts.apply,
        );
    }

    let target_dir = resolve_cwd(Some(&opts.dir)).join(name);
    if target_dir.exists()
        && let Ok(mut entries) = fs::read_dir(&target_dir)
        && entries.next().is_some()
    {
        return error_report(
            &opts.kind,
            Some(name),
            format!(
                "Target directory already exists and is not empty: {}",
                target_dir.display()
            ),
            opts.apply,
        );
    }

    let files = build_files(&opts.kind, name);
    let created: Vec<String> = files.keys().cloned().collect();

    if !dry_run {
        for (rel, content) in &files {
            let dest = target_dir.join(rel);
            if let Some(parent) = dest.parent()
                && let Err(e) = fs::create_dir_all(parent)
            {
                return error_report(
                    &opts.kind,
                    Some(name),
                    format!("Failed to create {}: {e}", parent.display()),
                    opts.apply,
                );
            }
            if let Err(e) = fs::write(&dest, content) {
                return error_report(
                    &opts.kind,
                    Some(name),
                    format!("Failed to write {}: {e}", dest.display()),
                    opts.apply,
                );
            }
        }
    }

    ScaffoldReport {
        status: "ok".to_owned(),
        exit_code: 0,
        error: None,
        kind: opts.kind.clone(),
        name: Some(name.to_owned()),
        path: Some(target_dir),
        dry_run,
        files: created,
    }
}

impl ScaffoldReport {
    pub fn to_json(&self) -> JsonValue {
        if let Some(err) = &self.error {
            return JsonValue::from_pairs(vec![
                ("status", JsonValue::String("error".to_owned())),
                ("exit_code", JsonValue::Integer(2)),
                ("error", JsonValue::String(err.clone())),
            ]);
        }
        JsonValue::from_pairs(vec![
            ("status", JsonValue::String(self.status.clone())),
            ("exit_code", JsonValue::Integer(i64::from(self.exit_code))),
            ("kind", JsonValue::String(self.kind.clone())),
            (
                "name",
                match &self.name {
                    Some(n) => JsonValue::String(n.clone()),
                    None => JsonValue::Null,
                },
            ),
            (
                "path",
                match &self.path {
                    Some(p) => JsonValue::String(p.to_string_lossy().into_owned()),
                    None => JsonValue::Null,
                },
            ),
            ("dry_run", JsonValue::Bool(self.dry_run)),
            (
                "files",
                JsonValue::Array(self.files.iter().cloned().map(JsonValue::String).collect()),
            ),
        ])
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut mode = OutputMode::Human;
    let mut apply = ApplyMode::Apply;
    let mut dir = resolve_cwd(None);
    let mut positional: Vec<String> = Vec::new();

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--dry-run" {
            apply = ApplyMode::DryRun;
        } else if (arg == "--dir" || arg == "--cwd") && idx + 1 < args.len() {
            dir = resolve_cwd(Some(Path::new(&args[idx + 1])));
            idx += 1;
        } else if let Some(val) = arg
            .strip_prefix("--dir=")
            .or_else(|| arg.strip_prefix("--cwd="))
        {
            dir = resolve_cwd(Some(Path::new(val)));
        } else if !arg.starts_with('-') {
            positional.push(arg.clone());
        }
        idx += 1;
    }

    let kind = positional
        .first()
        .cloned()
        .unwrap_or_else(|| "cli".to_owned());
    let name = positional.get(1).cloned();

    let report = scaffold_project(&ScaffoldOptions {
        kind,
        name,
        dir,
        apply,
    });

    match mode {
        OutputMode::Json => println!("{}", report.to_json().to_pretty_string()),
        OutputMode::Human => {
            if let Some(err) = &report.error {
                eprintln!("Error: {err}");
            } else {
                let path_str = report
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                println!(
                    "ohmyrust new ({}) -> {path_str} ({} files)",
                    report.kind,
                    report.files.len()
                );
                for f in &report.files {
                    println!("  + {f}");
                }
            }
        }
    }

    report.exit_code
}
