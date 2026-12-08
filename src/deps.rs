use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::OutputMode;
use crate::fs_util::resolve_cwd;
use crate::json::JsonValue;

#[derive(Debug, Clone)]
pub struct DuplicateCrate {
    pub name: String,
    pub versions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DepsReport {
    pub status: String,
    pub exit_code: i32,
    pub cwd: PathBuf,
    pub has_cargo_lock: bool,
    pub total_packages: usize,
    pub duplicates: Vec<DuplicateCrate>,
    pub recommendations: Vec<String>,
}

fn strip_toml_quotes(val: &str) -> Option<&str> {
    let trimmed = val.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()
    } else if let Some(rest) = trimmed.strip_prefix('\'') {
        rest.split('\'').next()
    } else {
        None
    }
}

pub fn analyze_deps(cwd_opt: Option<&Path>) -> DepsReport {
    let cwd = resolve_cwd(cwd_opt);
    let lock_path = cwd.join("Cargo.lock");
    if !lock_path.exists() {
        return DepsReport {
            status: "ok".to_owned(),
            exit_code: 0,
            cwd,
            has_cargo_lock: false,
            total_packages: 0,
            duplicates: Vec::new(),
            recommendations: vec![
                "No Cargo.lock found; run `cargo generate-lockfile` or `cargo check` first."
                    .to_owned(),
            ],
        };
    }

    let content = fs::read_to_string(&lock_path).unwrap_or_default();
    let mut pkg_versions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut total_packages = 0_usize;
    let mut in_package = false;
    let mut current_name: Option<String> = None;
    let mut current_version: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            if let (Some(n), Some(v)) = (current_name.take(), current_version.take()) {
                pkg_versions.entry(n).or_default().push(v);
            }
            in_package = true;
            total_packages += 1;
            continue;
        }
        if trimmed.starts_with('[') {
            if let (Some(n), Some(v)) = (current_name.take(), current_version.take()) {
                pkg_versions.entry(n).or_default().push(v);
            }
            in_package = false;
            continue;
        }
        if !in_package {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("name")
            && let Some(after_eq) = rest.trim_start().strip_prefix('=')
            && let Some(val) = strip_toml_quotes(after_eq)
        {
            current_name = Some(val.to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("version")
            && let Some(after_eq) = rest.trim_start().strip_prefix('=')
            && let Some(val) = strip_toml_quotes(after_eq)
        {
            current_version = Some(val.to_owned());
        }
    }
    if let (Some(n), Some(v)) = (current_name.take(), current_version.take()) {
        pkg_versions.entry(n).or_default().push(v);
    }

    let mut duplicates = Vec::new();
    for (name, mut versions) in pkg_versions {
        versions.sort();
        versions.dedup();
        if versions.len() > 1 {
            duplicates.push(DuplicateCrate { name, versions });
        }
    }

    let mut recommendations = Vec::new();
    if !duplicates.is_empty() {
        recommendations.push(format!(
            "Found {} duplicate crate(s) in Cargo.lock; run `cargo tree -d` or `cargo deny check bans` to inspect.",
            duplicates.len()
        ));
    }

    DepsReport {
        status: "ok".to_owned(),
        exit_code: 0,
        cwd,
        has_cargo_lock: true,
        total_packages,
        duplicates,
        recommendations,
    }
}

impl DepsReport {
    pub fn to_json(&self) -> JsonValue {
        let dups_json: Vec<JsonValue> = self
            .duplicates
            .iter()
            .map(|d| {
                JsonValue::from_pairs(vec![
                    ("name", JsonValue::String(d.name.clone())),
                    (
                        "versions",
                        JsonValue::Array(
                            d.versions.iter().cloned().map(JsonValue::String).collect(),
                        ),
                    ),
                ])
            })
            .collect();

        JsonValue::from_pairs(vec![
            ("status", JsonValue::String(self.status.clone())),
            ("exit_code", JsonValue::Integer(i64::from(self.exit_code))),
            (
                "cwd",
                JsonValue::String(self.cwd.to_string_lossy().into_owned()),
            ),
            ("has_cargo_lock", JsonValue::Bool(self.has_cargo_lock)),
            (
                "total_packages",
                JsonValue::Integer(i64::try_from(self.total_packages).unwrap_or(0)),
            ),
            (
                "duplicate_count",
                JsonValue::Integer(i64::try_from(self.duplicates.len()).unwrap_or(0)),
            ),
            ("duplicates", JsonValue::Array(dups_json)),
            (
                "recommendations",
                JsonValue::Array(
                    self.recommendations
                        .iter()
                        .cloned()
                        .map(JsonValue::String)
                        .collect(),
                ),
            ),
        ])
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut cwd_arg: Option<PathBuf> = None;
    let mut mode = OutputMode::Human;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--cwd" && idx + 1 < args.len() {
            cwd_arg = Some(PathBuf::from(&args[idx + 1]));
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--cwd=") {
            cwd_arg = Some(PathBuf::from(val));
        }
        idx += 1;
    }

    let report = analyze_deps(cwd_arg.as_deref());
    match mode {
        OutputMode::Json => println!("{}", report.to_json().to_pretty_string()),
        OutputMode::Human => {
            println!(
                "ohmyrust deps — {} packages, {} duplicate crate(s) ({})",
                report.total_packages,
                report.duplicates.len(),
                report.cwd.display()
            );
            for d in &report.duplicates {
                println!("  - {}: {}", d.name, d.versions.join(", "));
            }
            for r in &report.recommendations {
                println!("  * {r}");
            }
        }
    }

    report.exit_code
}
