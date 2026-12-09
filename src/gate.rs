use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::audit::{AuditOptions, Severity, run_audit};
use crate::cli::{OutputMode, StrictMode};
use crate::fs_util::{probe_command, resolve_cwd, run_command_with_timeout, tail_chars};
use crate::json::JsonValue;

#[derive(Debug, Clone)]
pub struct GateOptions {
    pub cwd: PathBuf,
    pub strict: StrictMode,
    pub timeout_secs: u64,
    pub skip: Vec<String>,
    pub fail_fast: bool,
}

#[derive(Debug, Clone)]
pub struct GateStep {
    pub name: String,
    pub command: Option<String>,
    pub status: String,
    pub exit_code: Option<i32>,
    pub timed_out: Option<bool>,
    pub duration_ms: Option<u64>,
    pub reason: Option<String>,
    pub errors: Option<usize>,
    pub warnings: Option<usize>,
    pub output: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GateReport {
    pub status: String,
    pub exit_code: i32,
    pub score: Option<u32>,
    pub cwd: PathBuf,
    pub error: Option<String>,
    pub gates: Vec<GateStep>,
}

fn run_check(name: &str, cmd: &str, args: &[&str], cwd: &Path, timeout_secs: u64) -> GateStep {
    let command_str = format!("{cmd} {}", args.join(" "));
    match run_command_with_timeout(cmd, args, Some(cwd), Duration::from_secs(timeout_secs)) {
        Ok(res) => {
            let status = if !res.timed_out && res.exit_code == 0 {
                "pass"
            } else {
                "fail"
            };
            let output = if res.timed_out {
                Some(format!("Command timed out after {}ms", timeout_secs * 1000))
            } else if res.exit_code == 0 {
                None
            } else {
                let raw = if res.stderr.trim().is_empty() {
                    &res.stdout
                } else {
                    &res.stderr
                };
                Some(tail_chars(raw, 1500))
            };
            GateStep {
                name: name.to_owned(),
                command: Some(command_str),
                status: status.to_owned(),
                exit_code: Some(res.exit_code),
                timed_out: Some(res.timed_out),
                duration_ms: Some(res.duration_ms),
                reason: None,
                errors: None,
                warnings: None,
                output,
            }
        }
        Err(err) => GateStep {
            name: name.to_owned(),
            command: Some(command_str),
            status: "fail".to_owned(),
            exit_code: Some(1),
            timed_out: Some(false),
            duration_ms: Some(0),
            reason: None,
            errors: None,
            warnings: None,
            output: Some(err.to_string()),
        },
    }
}

fn degraded_step(name: &str, reason: &str) -> GateStep {
    GateStep {
        name: name.to_owned(),
        command: None,
        status: "degraded".to_owned(),
        exit_code: None,
        timed_out: None,
        duration_ms: None,
        reason: Some(reason.to_owned()),
        errors: None,
        warnings: None,
        output: None,
    }
}

pub fn run_gate(opts: &GateOptions) -> GateReport {
    let cwd = resolve_cwd(Some(&opts.cwd));
    let cargo_toml_path = cwd.join("Cargo.toml");
    if !cargo_toml_path.exists() {
        return GateReport {
            status: "fail".to_owned(),
            exit_code: 2,
            score: None,
            error: Some(format!("No Cargo.toml in {}", cwd.display())),
            cwd,
            gates: Vec::new(),
        };
    }

    let is_skipped = |name: &str| opts.skip.iter().any(|s| s == name);
    let mut gates = Vec::new();
    let is_strict = opts.strict == StrictMode::Strict;

    let audit_report = run_audit(&AuditOptions {
        cwd: resolve_cwd(Some(&opts.cwd)),
        strict: opts.strict,
        exclude: Vec::new(),
        rules_filter: Vec::new(),
        changed_only: false,
    });
    let audit_score = audit_report.score;

    if !is_skipped("static_audit") && !is_skipped("audit") {
        let audit_failed = audit_report.errors > 0 || (is_strict && audit_report.warnings > 0);
        let output = if audit_failed {
            let lines: Vec<String> = audit_report
                .findings
                .iter()
                .filter(|f| {
                    f.severity == Severity::Error || (is_strict && f.severity == Severity::Warn)
                })
                .take(10)
                .map(|f| format!("{}:{} [{}] {}", f.file, f.line, f.rule, f.message))
                .collect();
            Some(lines.join("\n"))
        } else {
            None
        };
        gates.push(GateStep {
            name: "static_audit".to_owned(),
            command: None,
            status: if audit_failed { "fail" } else { "pass" }.to_owned(),
            exit_code: None,
            timed_out: None,
            duration_ms: None,
            reason: None,
            errors: Some(audit_report.errors),
            warnings: Some(audit_report.warnings),
            output,
        });
    }

    if !is_skipped("fmt") && !(opts.fail_fast && gates.iter().any(|g| g.status == "fail")) {
        gates.push(run_check(
            "fmt",
            "cargo",
            &["fmt", "--check"],
            &cwd,
            opts.timeout_secs,
        ));
    }

    if !is_skipped("clippy") && !(opts.fail_fast && gates.iter().any(|g| g.status == "fail")) {
        gates.push(run_check(
            "clippy",
            "cargo",
            &[
                "clippy",
                "--all-targets",
                "--all-features",
                "--",
                "-D",
                "warnings",
            ],
            &cwd,
            opts.timeout_secs,
        ));
    }

    let cargo_toml = fs::read_to_string(&cargo_toml_path).unwrap_or_default();
    let has_lib_or_workspace = cargo_toml
        .lines()
        .any(|l| l.trim_start().starts_with("[workspace]") || l.trim_start().starts_with("[lib]"))
        || cwd.join("src").join("lib.rs").exists();

    if !is_skipped("test") && !(opts.fail_fast && gates.iter().any(|g| g.status == "fail")) {
        if probe_command("cargo", &["nextest", "--version"]).is_some() {
            let nextest_step = run_check(
                "nextest",
                "cargo",
                &["nextest", "run", "--no-tests=warn"],
                &cwd,
                opts.timeout_secs,
            );
            let nextest_failed = nextest_step.status == "fail";
            gates.push(nextest_step);
            if has_lib_or_workspace && !(opts.fail_fast && nextest_failed) {
                gates.push(run_check(
                    "doctest",
                    "cargo",
                    &["test", "--doc"],
                    &cwd,
                    opts.timeout_secs,
                ));
            }
        } else {
            gates.push(run_check(
                "test",
                "cargo",
                &["test"],
                &cwd,
                opts.timeout_secs,
            ));
        }
    }

    if !is_skipped("deny")
        && cwd.join("deny.toml").exists()
        && !(opts.fail_fast && gates.iter().any(|g| g.status == "fail"))
    {
        if probe_command("cargo", &["deny", "--version"]).is_some() {
            gates.push(run_check(
                "deny",
                "cargo",
                &["deny", "check"],
                &cwd,
                opts.timeout_secs,
            ));
        } else {
            gates.push(degraded_step("deny", "cargo-deny not installed"));
        }
    }

    if !is_skipped("machete") && !(opts.fail_fast && gates.iter().any(|g| g.status == "fail")) {
        if probe_command("cargo", &["machete", "--version"]).is_some() {
            gates.push(run_check(
                "machete",
                "cargo",
                &["machete"],
                &cwd,
                opts.timeout_secs,
            ));
        } else {
            gates.push(degraded_step("machete", "cargo-machete not installed"));
        }
    }

    let failed = gates.iter().any(|g| g.status == "fail");
    let degraded = gates.iter().any(|g| g.status == "degraded");
    let status = if failed {
        "fail"
    } else if degraded {
        "degraded"
    } else {
        "pass"
    };
    let exit_code = if failed || (is_strict && degraded) {
        2
    } else {
        0
    };

    GateReport {
        status: status.to_owned(),
        exit_code,
        score: Some(audit_score),
        cwd,
        error: None,
        gates,
    }
}

impl GateReport {
    pub fn to_json(&self) -> JsonValue {
        if let Some(err) = &self.error {
            return JsonValue::from_pairs(vec![
                ("status", JsonValue::String("fail".to_owned())),
                ("exit_code", JsonValue::Integer(2)),
                (
                    "cwd",
                    JsonValue::String(self.cwd.to_string_lossy().into_owned()),
                ),
                ("error", JsonValue::String(err.clone())),
                ("gates", JsonValue::Array(Vec::new())),
            ]);
        }

        let gates_json: Vec<JsonValue> = self
            .gates
            .iter()
            .map(|g| {
                let mut pairs = vec![
                    ("name", JsonValue::String(g.name.clone())),
                    ("status", JsonValue::String(g.status.clone())),
                ];
                if let Some(cmd) = &g.command {
                    pairs.push(("command", JsonValue::String(cmd.clone())));
                }
                if let Some(code) = g.exit_code {
                    pairs.push(("exit_code", JsonValue::Integer(i64::from(code))));
                }
                if let Some(to) = g.timed_out {
                    pairs.push(("timed_out", JsonValue::Bool(to)));
                }
                if let Some(ms) = g.duration_ms {
                    pairs.push((
                        "duration_ms",
                        JsonValue::Integer(i64::try_from(ms).unwrap_or(i64::MAX)),
                    ));
                }
                if let Some(reason) = &g.reason {
                    pairs.push(("reason", JsonValue::String(reason.clone())));
                }
                if let Some(errs) = g.errors {
                    pairs.push((
                        "errors",
                        JsonValue::Integer(i64::try_from(errs).unwrap_or(0)),
                    ));
                }
                if let Some(warns) = g.warnings {
                    pairs.push((
                        "warnings",
                        JsonValue::Integer(i64::try_from(warns).unwrap_or(0)),
                    ));
                }
                if let Some(out) = &g.output
                    && !out.is_empty()
                {
                    pairs.push(("output", JsonValue::String(out.clone())));
                }
                JsonValue::from_pairs(pairs)
            })
            .collect();

        JsonValue::from_pairs(vec![
            ("status", JsonValue::String(self.status.clone())),
            ("exit_code", JsonValue::Integer(i64::from(self.exit_code))),
            (
                "score",
                match self.score {
                    Some(s) => JsonValue::Integer(i64::from(s)),
                    None => JsonValue::Null,
                },
            ),
            (
                "cwd",
                JsonValue::String(self.cwd.to_string_lossy().into_owned()),
            ),
            ("gates", JsonValue::Array(gates_json)),
        ])
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut cwd = resolve_cwd(None);
    let mut mode = OutputMode::Human;
    let mut strict = StrictMode::Normal;
    let mut timeout_secs = 120_u64;
    let mut skip = Vec::new();
    let mut fail_fast = false;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--strict" {
            strict = StrictMode::Strict;
        } else if arg == "--fail-fast" {
            fail_fast = true;
        } else if arg == "--cwd" && idx + 1 < args.len() {
            cwd = resolve_cwd(Some(Path::new(&args[idx + 1])));
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--cwd=") {
            cwd = resolve_cwd(Some(Path::new(val)));
        } else if arg == "--timeout" && idx + 1 < args.len() {
            if let Ok(sec) = args[idx + 1].parse::<u64>()
                && sec > 0
            {
                timeout_secs = sec;
            }
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--timeout=")
            && let Ok(sec) = val.parse::<u64>()
            && sec > 0
        {
            timeout_secs = sec;
        } else if arg == "--skip" && idx + 1 < args.len() {
            for part in args[idx + 1].split(',') {
                let t = part.trim();
                if !t.is_empty() {
                    skip.push(t.to_owned());
                }
            }
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--skip=") {
            for part in val.split(',') {
                let t = part.trim();
                if !t.is_empty() {
                    skip.push(t.to_owned());
                }
            }
        }
        idx += 1;
    }

    let report = run_gate(&GateOptions {
        cwd,
        strict,
        timeout_secs,
        skip,
        fail_fast,
    });

    match mode {
        OutputMode::Json => println!("{}", report.to_json().to_pretty_string()),
        OutputMode::Human => {
            if let Some(err) = &report.error {
                eprintln!("Error: {err}");
            } else {
                println!(
                    "ohmyrust gate — {} ({})",
                    report.status.to_uppercase(),
                    report.cwd.display()
                );
                for g in &report.gates {
                    let extra = if let Some(r) = &g.reason {
                        format!(" ({r})")
                    } else if let Some(ms) = g.duration_ms {
                        format!(" ({ms}ms)")
                    } else {
                        String::new()
                    };
                    println!("  - {}: {}{extra}", g.name, g.status.to_uppercase());
                    if let Some(out) = &g.output
                        && !out.is_empty()
                    {
                        println!("{out}");
                    }
                }
            }
        }
    }

    report.exit_code
}
