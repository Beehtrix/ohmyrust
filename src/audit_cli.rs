use std::path::Path;

use crate::audit::{AuditOptions, AuditReport, RULES, Severity, run_audit};
use crate::cli::StrictMode;
use crate::fs_util::resolve_cwd;
use crate::json::JsonValue;

impl AuditReport {
    pub fn to_json(&self) -> JsonValue {
        let findings_json: Vec<JsonValue> = self
            .findings
            .iter()
            .map(|f| {
                JsonValue::from_pairs(vec![
                    ("rule", JsonValue::String(f.rule.clone())),
                    (
                        "severity",
                        JsonValue::String(f.severity.as_str().to_owned()),
                    ),
                    ("file", JsonValue::String(f.file.clone())),
                    (
                        "line",
                        JsonValue::Integer(i64::try_from(f.line).unwrap_or(0)),
                    ),
                    ("message", JsonValue::String(f.message.clone())),
                ])
            })
            .collect();

        JsonValue::from_pairs(vec![
            ("status", JsonValue::String(self.status.clone())),
            ("exit_code", JsonValue::Integer(i64::from(self.exit_code))),
            ("score", JsonValue::Integer(i64::from(self.score))),
            (
                "cwd",
                JsonValue::String(self.cwd.to_string_lossy().into_owned()),
            ),
            (
                "files_scanned",
                JsonValue::Integer(i64::try_from(self.files_scanned).unwrap_or(0)),
            ),
            (
                "lines_scanned",
                JsonValue::Integer(i64::try_from(self.lines_scanned).unwrap_or(0)),
            ),
            (
                "errors",
                JsonValue::Integer(i64::try_from(self.errors).unwrap_or(0)),
            ),
            (
                "warnings",
                JsonValue::Integer(i64::try_from(self.warnings).unwrap_or(0)),
            ),
            (
                "waived_count",
                JsonValue::Integer(i64::try_from(self.waived_count).unwrap_or(0)),
            ),
            ("findings", JsonValue::Array(findings_json)),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuditFormat {
    Human,
    Json,
    Github,
    Sarif,
}

fn to_sarif(report: &AuditReport) -> JsonValue {
    let rules_json: Vec<JsonValue> = RULES
        .iter()
        .map(|r| {
            JsonValue::from_pairs(vec![
                ("id", JsonValue::String(r.id.to_owned())),
                (
                    "shortDescription",
                    JsonValue::from_pairs(vec![("text", JsonValue::String(r.summary.to_owned()))]),
                ),
            ])
        })
        .collect();

    let results_json: Vec<JsonValue> = report
        .findings
        .iter()
        .map(|f| {
            let level = match f.severity {
                Severity::Error => "error",
                Severity::Warn => "warning",
            };
            JsonValue::from_pairs(vec![
                ("ruleId", JsonValue::String(f.rule.clone())),
                ("level", JsonValue::String(level.to_owned())),
                (
                    "message",
                    JsonValue::from_pairs(vec![("text", JsonValue::String(f.message.clone()))]),
                ),
                (
                    "locations",
                    JsonValue::Array(vec![JsonValue::from_pairs(vec![(
                        "physicalLocation",
                        JsonValue::from_pairs(vec![
                            (
                                "artifactLocation",
                                JsonValue::from_pairs(vec![(
                                    "uri",
                                    JsonValue::String(f.file.clone()),
                                )]),
                            ),
                            (
                                "region",
                                JsonValue::from_pairs(vec![(
                                    "startLine",
                                    JsonValue::Integer(i64::try_from(f.line).unwrap_or(1)),
                                )]),
                            ),
                        ]),
                    )])]),
                ),
            ])
        })
        .collect();

    JsonValue::from_pairs(vec![
        (
            "$schema",
            JsonValue::String(
                "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/main/sarif-2.1/schema/sarif-schema-2.1.0.json"
                    .to_owned(),
            ),
        ),
        ("version", JsonValue::String("2.1.0".to_owned())),
        (
            "runs",
            JsonValue::Array(vec![JsonValue::from_pairs(vec![
                (
                    "tool",
                    JsonValue::from_pairs(vec![(
                        "driver",
                        JsonValue::from_pairs(vec![
                            ("name", JsonValue::String("ohmyrust".to_owned())),
                            ("version", JsonValue::String(crate::VERSION.to_owned())),
                            ("rules", JsonValue::Array(rules_json)),
                        ]),
                    )]),
                ),
                ("results", JsonValue::Array(results_json)),
            ])]),
        ),
    ])
}

fn push_csv(target: &mut Vec<String>, csv: &str) {
    for part in csv.split(',') {
        let t = part.trim();
        if !t.is_empty() {
            target.push(t.to_owned());
        }
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut cwd = resolve_cwd(None);
    let mut format = AuditFormat::Human;
    let mut strict = StrictMode::Normal;
    let mut list_rules = false;
    let mut min_score: Option<u32> = None;
    let mut exclude = Vec::new();
    let mut rules_filter = Vec::new();
    let mut changed_only = false;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--json" {
            format = AuditFormat::Json;
        } else if arg == "--format" && idx + 1 < args.len() {
            format = match args[idx + 1].as_str() {
                "json" => AuditFormat::Json,
                "github" => AuditFormat::Github,
                "sarif" => AuditFormat::Sarif,
                _ => AuditFormat::Human,
            };
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--format=") {
            format = match val {
                "json" => AuditFormat::Json,
                "github" => AuditFormat::Github,
                "sarif" => AuditFormat::Sarif,
                _ => AuditFormat::Human,
            };
        } else if arg == "--min-score" && idx + 1 < args.len() {
            if let Ok(s) = args[idx + 1].parse::<u32>() {
                min_score = Some(s.min(100));
            }
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--min-score=")
            && let Ok(s) = val.parse::<u32>()
        {
            min_score = Some(s.min(100));
        } else if arg == "--strict" {
            strict = StrictMode::Strict;
        } else if arg == "--changed" {
            changed_only = true;
        } else if arg == "--list-rules" {
            list_rules = true;
        } else if arg == "--cwd" && idx + 1 < args.len() {
            cwd = resolve_cwd(Some(Path::new(&args[idx + 1])));
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--cwd=") {
            cwd = resolve_cwd(Some(Path::new(val)));
        } else if arg == "--exclude" && idx + 1 < args.len() {
            push_csv(&mut exclude, &args[idx + 1]);
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--exclude=") {
            push_csv(&mut exclude, val);
        } else if arg == "--rule" && idx + 1 < args.len() {
            push_csv(&mut rules_filter, &args[idx + 1]);
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--rule=") {
            push_csv(&mut rules_filter, val);
        }
        idx += 1;
    }

    if list_rules {
        match format {
            AuditFormat::Json => {
                let list: Vec<JsonValue> = RULES
                    .iter()
                    .map(|r| {
                        JsonValue::from_pairs(vec![
                            ("id", JsonValue::String(r.id.to_owned())),
                            (
                                "severity",
                                JsonValue::String(r.severity.as_str().to_owned()),
                            ),
                            ("summary", JsonValue::String(r.summary.to_owned())),
                        ])
                    })
                    .collect();
                println!("{}", JsonValue::Array(list).to_pretty_string());
            }
            AuditFormat::Human | AuditFormat::Github | AuditFormat::Sarif => {
                for r in RULES {
                    println!("{:<24} {:<6} {}", r.id, r.severity.as_str(), r.summary);
                }
            }
        }
        return 0;
    }

    let mut report = run_audit(&AuditOptions {
        cwd,
        strict,
        exclude,
        rules_filter,
        changed_only,
    });

    if let Some(min) = min_score
        && report.score < min
    {
        report.status = "fail".to_owned();
        report.exit_code = 2;
    }

    match format {
        AuditFormat::Json => println!("{}", report.to_json().to_pretty_string()),
        AuditFormat::Sarif => println!("{}", to_sarif(&report).to_pretty_string()),
        AuditFormat::Github => {
            for f in &report.findings {
                let level = match f.severity {
                    Severity::Error => "error",
                    Severity::Warn => "warning",
                };
                println!(
                    "::{level} file={},line={}::[{}] {}",
                    f.file, f.line, f.rule, f.message
                );
            }
        }
        AuditFormat::Human => {
            println!(
                "ohmyrust audit — {} (score: {}/100, {} files, {} lines, {} errors, {} warnings)",
                report.status.to_uppercase(),
                report.score,
                report.files_scanned,
                report.lines_scanned,
                report.errors,
                report.warnings
            );
            for f in &report.findings {
                println!(
                    "  [{}] {}:{} ({}) {}",
                    f.severity.as_str().to_uppercase(),
                    f.file,
                    f.line,
                    f.rule,
                    f.message
                );
            }
        }
    }

    report.exit_code
}
