use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::audit::{AuditOptions, run_audit};
use crate::cli::{ApplyMode, OutputMode, OverwriteMode, StrictMode};
use crate::fs_util::{resolve_cwd, run_command_with_timeout, tail_chars};
use crate::init::{InitOptions, plan_init};
use crate::json::JsonValue;

#[derive(Debug, Clone)]
pub struct FixStep {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct FixReport {
    pub status: String,
    pub exit_code: i32,
    pub cwd: PathBuf,
    pub applied: bool,
    pub steps: Vec<FixStep>,
    pub audit_score_after: Option<u32>,
}

pub fn run_fix(cwd_opt: Option<&Path>, apply: ApplyMode) -> FixReport {
    let cwd = resolve_cwd(cwd_opt);
    if !cwd.join("Cargo.toml").exists() {
        return FixReport {
            status: "fail".to_owned(),
            exit_code: 2,
            cwd,
            applied: apply == ApplyMode::Apply,
            steps: vec![FixStep {
                name: "preflight".to_owned(),
                status: "fail".to_owned(),
                detail: "No Cargo.toml found in target directory.".to_owned(),
            }],
            audit_score_after: None,
        };
    }

    let is_apply = apply == ApplyMode::Apply;
    let mut steps = Vec::new();

    // 1. Ensure BeautifulRust configs via init.
    let init_report = plan_init(&InitOptions {
        cwd: cwd.clone(),
        apply,
        overwrite: OverwriteMode::Preserve,
        linker: None,
        ci: None,
    });
    let changed_count = init_report
        .actions
        .iter()
        .filter(|a| a.action_type != "skip")
        .count();
    steps.push(FixStep {
        name: "init_configs".to_owned(),
        status: if init_report.exit_code == 0 {
            "pass"
        } else {
            "fail"
        }
        .to_owned(),
        detail: if changed_count == 0 {
            "All BeautifulRust config files already present.".to_owned()
        } else if is_apply {
            format!("Created/updated {changed_count} config item(s).")
        } else {
            format!("Would create/update {changed_count} config item(s).")
        },
    });

    // 2. Formatting (cargo fmt --all or --check).
    let fmt_args: &[&str] = if is_apply {
        &["fmt", "--all"]
    } else {
        &["fmt", "--check"]
    };
    match run_command_with_timeout("cargo", fmt_args, Some(&cwd), Duration::from_secs(60)) {
        Ok(res) if res.exit_code == 0 => steps.push(FixStep {
            name: "rustfmt".to_owned(),
            status: "pass".to_owned(),
            detail: if is_apply {
                "Formatted workspace with cargo fmt --all.".to_owned()
            } else {
                "cargo fmt --check passed.".to_owned()
            },
        }),
        Ok(res) => steps.push(FixStep {
            name: "rustfmt".to_owned(),
            status: if is_apply { "fail" } else { "would_fix" }.to_owned(),
            detail: tail_chars(&res.stderr, 400),
        }),
        Err(err) => steps.push(FixStep {
            name: "rustfmt".to_owned(),
            status: "fail".to_owned(),
            detail: err.to_string(),
        }),
    }

    // 3. Clippy auto-fix when --apply is set.
    if is_apply {
        let clippy_args = [
            "clippy",
            "--fix",
            "--allow-dirty",
            "--allow-staged",
            "--all-targets",
            "--all-features",
        ];
        match run_command_with_timeout("cargo", &clippy_args, Some(&cwd), Duration::from_secs(120))
        {
            Ok(res) if res.exit_code == 0 => steps.push(FixStep {
                name: "clippy_fix".to_owned(),
                status: "pass".to_owned(),
                detail: "Applied safe cargo clippy --fix suggestions.".to_owned(),
            }),
            Ok(res) => steps.push(FixStep {
                name: "clippy_fix".to_owned(),
                status: "warn".to_owned(),
                detail: tail_chars(&res.stderr, 500),
            }),
            Err(err) => steps.push(FixStep {
                name: "clippy_fix".to_owned(),
                status: "fail".to_owned(),
                detail: err.to_string(),
            }),
        }
    } else {
        steps.push(FixStep {
            name: "clippy_fix".to_owned(),
            status: "dry_run".to_owned(),
            detail: "Pass --apply to run cargo clippy --fix --allow-dirty --allow-staged."
                .to_owned(),
        });
    }

    // 4. Re-run static audit to report remaining score.
    let audit = run_audit(&AuditOptions {
        cwd: cwd.clone(),
        strict: StrictMode::Normal,
        exclude: Vec::new(),
        rules_filter: Vec::new(),
    });
    steps.push(FixStep {
        name: "static_audit".to_owned(),
        status: audit.status.clone(),
        detail: format!(
            "score {}/100 ({} errors, {} warnings)",
            audit.score, audit.errors, audit.warnings
        ),
    });

    let has_fail = steps.iter().any(|s| s.status == "fail");
    FixReport {
        status: if has_fail { "fail" } else { "ok" }.to_owned(),
        exit_code: if has_fail { 2 } else { 0 },
        cwd,
        applied: is_apply,
        steps,
        audit_score_after: Some(audit.score),
    }
}

impl FixReport {
    pub fn to_json(&self) -> JsonValue {
        let steps_json: Vec<JsonValue> = self
            .steps
            .iter()
            .map(|s| {
                JsonValue::from_pairs(vec![
                    ("name", JsonValue::String(s.name.clone())),
                    ("status", JsonValue::String(s.status.clone())),
                    ("detail", JsonValue::String(s.detail.clone())),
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
            ("applied", JsonValue::Bool(self.applied)),
            (
                "audit_score_after",
                match self.audit_score_after {
                    Some(s) => JsonValue::Integer(i64::from(s)),
                    None => JsonValue::Null,
                },
            ),
            ("steps", JsonValue::Array(steps_json)),
        ])
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut cwd_arg: Option<PathBuf> = None;
    let mut apply = ApplyMode::DryRun;
    let mut mode = OutputMode::Human;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--apply" {
            apply = ApplyMode::Apply;
        } else if arg == "--dry-run" {
            apply = ApplyMode::DryRun;
        } else if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--cwd" && idx + 1 < args.len() {
            cwd_arg = Some(PathBuf::from(&args[idx + 1]));
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--cwd=") {
            cwd_arg = Some(PathBuf::from(val));
        }
        idx += 1;
    }

    let report = run_fix(cwd_arg.as_deref(), apply);
    match mode {
        OutputMode::Json => println!("{}", report.to_json().to_pretty_string()),
        OutputMode::Human => {
            println!(
                "ohmyrust fix ({}) — {} ({})",
                if report.applied { "APPLIED" } else { "DRY-RUN" },
                report.status.to_uppercase(),
                report.cwd.display()
            );
            for s in &report.steps {
                println!("  - {}: {} — {}", s.name, s.status.to_uppercase(), s.detail);
            }
        }
    }

    report.exit_code
}
