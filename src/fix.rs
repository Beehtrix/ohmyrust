use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::audit::{AuditOptions, run_audit};
use crate::cli::{ApplyMode, OutputMode, OverwriteMode, StrictMode};
use crate::fs_util::{resolve_cwd, run_command_with_timeout, tail_chars};
use crate::init::{HooksMode, InitOptions, plan_init};
use crate::json::JsonValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinGitMode {
    Skip,
    Pin,
}

#[derive(Debug, Clone)]
pub struct FixOptions {
    pub cwd: PathBuf,
    pub apply: ApplyMode,
    pub resolve_wrapper: Option<String>,
    pub pin_git: PinGitMode,
}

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
    run_fix_with_options(&FixOptions {
        cwd: resolve_cwd(cwd_opt),
        apply,
        resolve_wrapper: None,
        pin_git: PinGitMode::Skip,
    })
}

fn apply_wrapper_resolution(cwd: &Path, wrapper: &str, apply: ApplyMode) -> FixStep {
    let valid = ["kache", "sccache", "cargo-steward"];
    if !valid.contains(&wrapper) {
        return FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "fail".to_owned(),
            detail: format!("Invalid wrapper '{wrapper}'. Valid: {}", valid.join(", ")),
        };
    }
    let config_path = cwd.join(".cargo").join("config.toml");
    let existing = fs::read_to_string(&config_path).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let mut replaced = false;
    for line in &mut lines {
        if line.trim_start().starts_with("rustc-wrapper") {
            *line = format!("rustc-wrapper = \"{wrapper}\"");
            replaced = true;
        }
    }
    if !replaced {
        if !lines.iter().any(|l| l.trim() == "[build]") {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push("[build]".to_owned());
        }
        lines.push(format!("rustc-wrapper = \"{wrapper}\""));
    }
    let updated = format!("{}\n", lines.join("\n"));
    if apply == ApplyMode::Apply {
        if let Some(parent) = config_path.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: e.to_string(),
            };
        }
        if let Err(e) = fs::write(&config_path, updated) {
            return FixStep {
                name: "resolve_wrapper".to_owned(),
                status: "fail".to_owned(),
                detail: e.to_string(),
            };
        }
        FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "pass".to_owned(),
            detail: format!("Set rustc-wrapper = \"{wrapper}\" in .cargo/config.toml."),
        }
    } else {
        FixStep {
            name: "resolve_wrapper".to_owned(),
            status: "dry_run".to_owned(),
            detail: format!("Would set rustc-wrapper = \"{wrapper}\" in .cargo/config.toml."),
        }
    }
}

fn extract_git_url(line: &str) -> Option<String> {
    let pos = line.find("git")?;
    let after = &line[pos + 3..];
    let after_eq = after.trim_start().strip_prefix('=')?.trim_start();
    let quote = after_eq.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    after_eq[1..].split(quote).next().map(str::to_owned)
}

fn pin_git_dependencies(cwd: &Path, apply: ApplyMode) -> FixStep {
    let cargo_path = cwd.join("Cargo.toml");
    let Ok(content) = fs::read_to_string(&cargo_path) else {
        return FixStep {
            name: "pin_git".to_owned(),
            status: "fail".to_owned(),
            detail: "Failed to read Cargo.toml.".to_owned(),
        };
    };
    let mut lines: Vec<String> = content.lines().map(str::to_owned).collect();
    let mut pinned = 0_usize;

    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.starts_with('#')
            || !trimmed.contains("git")
            || trimmed.contains("rev")
            || trimmed.contains("tag")
        {
            continue;
        }
        if let Some(url) = extract_git_url(trimmed)
            && let Ok(res) = run_command_with_timeout(
                "git",
                &["ls-remote", &url, "HEAD"],
                Some(cwd),
                Duration::from_secs(15),
            )
            && res.exit_code == 0
            && let Some(sha) = res.stdout.split_whitespace().next()
            && sha.len() >= 7
            && let Some(brace_end) = line.rfind('}')
        {
            let before = line[..brace_end].trim_end();
            let sep = if before.ends_with(',') || before.ends_with('{') {
                " "
            } else {
                ", "
            };
            *line = format!("{before}{sep}rev = \"{sha}\" }}");
            pinned += 1;
        }
    }

    if pinned == 0 {
        return FixStep {
            name: "pin_git".to_owned(),
            status: "pass".to_owned(),
            detail: "No unpinned git dependencies updated.".to_owned(),
        };
    }

    if apply == ApplyMode::Apply {
        if let Err(e) = fs::write(&cargo_path, format!("{}\n", lines.join("\n"))) {
            return FixStep {
                name: "pin_git".to_owned(),
                status: "fail".to_owned(),
                detail: e.to_string(),
            };
        }
        FixStep {
            name: "pin_git".to_owned(),
            status: "pass".to_owned(),
            detail: format!("Pinned {pinned} git dependency rev(s) in Cargo.toml."),
        }
    } else {
        FixStep {
            name: "pin_git".to_owned(),
            status: "dry_run".to_owned(),
            detail: format!("Would pin {pinned} git dependency rev(s) in Cargo.toml."),
        }
    }
}

pub fn run_fix_with_options(opts: &FixOptions) -> FixReport {
    let cwd = resolve_cwd(Some(&opts.cwd));
    let apply = opts.apply;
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

    if let Some(wrapper) = &opts.resolve_wrapper {
        steps.push(apply_wrapper_resolution(&cwd, wrapper, apply));
    }

    if opts.pin_git == PinGitMode::Pin {
        steps.push(pin_git_dependencies(&cwd, apply));
    }

    // 1. Ensure BeautifulRust configs via init.
    let init_report = plan_init(&InitOptions {
        cwd: cwd.clone(),
        apply,
        overwrite: OverwriteMode::Preserve,
        linker: None,
        ci: None,
        hooks: HooksMode::None,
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
    let mut resolve_wrapper: Option<String> = None;
    let mut pin_git = PinGitMode::Skip;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--apply" {
            apply = ApplyMode::Apply;
        } else if arg == "--dry-run" {
            apply = ApplyMode::DryRun;
        } else if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--pin-git" {
            pin_git = PinGitMode::Pin;
        } else if arg == "--resolve-wrapper" && idx + 1 < args.len() {
            resolve_wrapper = Some(args[idx + 1].to_owned());
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--resolve-wrapper=") {
            resolve_wrapper = Some(val.to_owned());
        } else if arg == "--cwd" && idx + 1 < args.len() {
            cwd_arg = Some(PathBuf::from(&args[idx + 1]));
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--cwd=") {
            cwd_arg = Some(PathBuf::from(val));
        }
        idx += 1;
    }

    let report = run_fix_with_options(&FixOptions {
        cwd: resolve_cwd(cwd_arg.as_deref()),
        apply,
        resolve_wrapper,
        pin_git,
    });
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
