use std::fs;
use std::path::{Path, PathBuf};

use crate::audit_strip::{
    contains_word, contains_word_at_start, count_clone_calls, has_hardcoded_secret, has_macro_call,
    has_method_call, is_ident_byte, strip_comments_and_strings,
};
use crate::cli::StrictMode;
use crate::fs_util::resolve_cwd;
use crate::json::{JsonValue, parse_json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warn,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RuleDef {
    pub id: &'static str,
    pub severity: Severity,
    pub summary: &'static str,
}

pub const RULES: &[RuleDef] = &[
    RuleDef {
        id: "PROD_UNWRAP",
        severity: Severity::Error,
        summary: "Avoid .unwrap()/.expect() in production code",
    },
    RuleDef {
        id: "UNDOCUMENTED_UNSAFE",
        severity: Severity::Error,
        summary: "unsafe block/fn missing preceding // SAFETY: comment",
    },
    RuleDef {
        id: "ALLOW_WITHOUT_REASON",
        severity: Severity::Warn,
        summary: "#[allow(...)] without reason = \"...\"",
    },
    RuleDef {
        id: "DBG_OR_TODO",
        severity: Severity::Warn,
        summary: "dbg!() or todo!() in production code",
    },
    RuleDef {
        id: "PROD_PANIC_MACRO",
        severity: Severity::Error,
        summary: "panic!()/unimplemented!()/unreachable!() in production code",
    },
    RuleDef {
        id: "RAW_BOOL_PARAM",
        severity: Severity::Warn,
        summary: "Raw bool parameter in fn signature; prefer a two-variant enum",
    },
    RuleDef {
        id: "BOX_DYN_ERROR_API",
        severity: Severity::Warn,
        summary: "Box<dyn Error> in public API; prefer typed thiserror enum",
    },
    RuleDef {
        id: "BLOCKING_IN_ASYNC_FILE",
        severity: Severity::Warn,
        summary: "Blocking std::fs/std::thread::sleep in file with async fn",
    },
    RuleDef {
        id: "SILENT_ERROR_DROP",
        severity: Severity::Error,
        summary: "let _ = ... drops fallible I/O or channel Result",
    },
    RuleDef {
        id: "CLONE_DENSITY",
        severity: Severity::Warn,
        summary: "High .clone() count (>=8) in production file",
    },
    RuleDef {
        id: "UNPINNED_GIT_DEP",
        severity: Severity::Warn,
        summary: "Git dependency in Cargo.toml without rev= or tag=",
    },
    RuleDef {
        id: "TOKIO_FULL_IN_LIB",
        severity: Severity::Warn,
        summary: "Library crate enables tokio features=[\"full\"]",
    },
    RuleDef {
        id: "MUTEX_ACROSS_AWAIT",
        severity: Severity::Error,
        summary: "std::sync::Mutex/RwLock in file with async fn; use tokio::sync or drop before .await",
    },
    RuleDef {
        id: "WILDCARD_DEP_VERSION",
        severity: Severity::Warn,
        summary: "Wildcard \"*\" dependency version in Cargo.toml",
    },
    RuleDef {
        id: "PRINTLN_IN_LIB",
        severity: Severity::Warn,
        summary: "println!/eprintln! in src/lib.rs; use tracing or return structured output",
    },
    RuleDef {
        id: "LARGE_FILE_LOC",
        severity: Severity::Warn,
        summary: "Production .rs file exceeds 800 lines; split into cohesive modules",
    },
    RuleDef {
        id: "TRANSMUTE_USAGE",
        severity: Severity::Error,
        summary: "std::mem::transmute in production code; prefer safe From/bytemuck/to_ne_bytes",
    },
    RuleDef {
        id: "HARDCODED_SECRET",
        severity: Severity::Error,
        summary: "Potential hardcoded secret or private key literal in source",
    },
];

#[derive(Debug, Clone)]
pub struct Finding {
    pub rule: String,
    pub severity: Severity,
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct Waiver {
    pub rule: String,
    pub reason: String,
    pub file: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuditOptions {
    pub cwd: PathBuf,
    pub strict: StrictMode,
    pub exclude: Vec<String>,
    pub rules_filter: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AuditReport {
    pub status: String,
    pub exit_code: i32,
    pub score: u32,
    pub cwd: PathBuf,
    pub files_scanned: usize,
    pub lines_scanned: usize,
    pub errors: usize,
    pub warnings: usize,
    pub waived_count: usize,
    pub findings: Vec<Finding>,
}

fn normalize_rel(root: &Path, full: &Path) -> String {
    full.strip_prefix(root)
        .unwrap_or(full)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_excluded(rel_path: &str, prefixes: &[String]) -> bool {
    if prefixes.is_empty() {
        return false;
    }
    prefixes.iter().any(|raw| {
        let p = raw.replace('\\', "/");
        let p = p.trim_matches('/');
        !p.is_empty() && (rel_path == p || rel_path.starts_with(&format!("{p}/")))
    })
}

fn collect_files(
    dir: &Path,
    ext_or_name: &str,
    match_exact_name: MatchKind,
    root: &Path,
    exclude: &[String],
    out: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == "target" || name_str == ".git" || name_str == "node_modules" {
            continue;
        }
        let full = entry.path();
        let rel = normalize_rel(root, &full);
        if is_excluded(&rel, exclude) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            collect_files(&full, ext_or_name, match_exact_name, root, exclude, out);
        } else {
            let matched = match match_exact_name {
                MatchKind::ExactName => name_str == ext_or_name,
                MatchKind::Suffix => name_str.ends_with(ext_or_name),
            };
            if matched {
                out.push(full);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum MatchKind {
    ExactName,
    Suffix,
}

fn is_test_file(rel_path: &str) -> bool {
    rel_path.starts_with("tests/") || rel_path.contains("/tests/") || rel_path.ends_with("_test.rs")
}

fn has_unsafe_item(code: &str) -> bool {
    let bytes = code.as_bytes();
    let mut start = 0;
    while let Some(pos) = code[start..].find("unsafe") {
        let abs = start + pos;
        let before_ok = abs == 0 || !is_ident_byte(bytes[abs - 1]);
        let after = &code[abs + 6..];
        let after_ok = after.starts_with(char::is_whitespace) || after.starts_with('{');
        if before_ok && after_ok {
            let rest = after.trim_start();
            if rest.starts_with('{')
                || contains_word_at_start(rest, "fn")
                || contains_word_at_start(rest, "impl")
                || contains_word_at_start(rest, "trait")
            {
                return true;
            }
        }
        start = abs + 6;
    }
    false
}

fn has_raw_bool_param(code: &str) -> bool {
    let Some(fn_pos) = code.find("fn ") else {
        return false;
    };
    let after_fn = &code[fn_pos + 3..];
    let Some(paren_open) = after_fn.find('(') else {
        return false;
    };
    let inside = &after_fn[paren_open + 1..];
    let params = inside.split(')').next().unwrap_or(inside);
    let mut start = 0;
    while let Some(colon) = params[start..].find(':') {
        let after_colon = params[start + colon + 1..].trim_start();
        if contains_word_at_start(after_colon, "bool") {
            return true;
        }
        start += colon + 1;
    }
    false
}

fn has_box_dyn_error_pub_api(code: &str) -> bool {
    let is_pub_fn = contains_word(code, "pub") && contains_word(code, "fn");
    if !is_pub_fn {
        return false;
    }
    if let Some(pos) = code.find("Box<") {
        let rest = code[pos + 4..].trim_start();
        if let Some(after_dyn) = rest.strip_prefix("dyn")
            && (after_dyn.starts_with(char::is_whitespace) || after_dyn.is_empty())
        {
            let ty = after_dyn.trim_start();
            return contains_word_at_start(ty, "Error")
                || contains_word_at_start(ty, "std::error::Error")
                || ty.starts_with("std::error::Error");
        }
    }
    false
}

fn is_silent_error_drop(code: &str) -> bool {
    let trimmed = code.trim_start();
    let Some(after_let) = trimmed.strip_prefix("let") else {
        return false;
    };
    if !after_let.starts_with(char::is_whitespace) {
        return false;
    }
    let after_let = after_let.trim_start();
    let Some(after_underscore) = after_let.strip_prefix('_') else {
        return false;
    };
    let after_underscore = after_underscore.trim_start();
    if !after_underscore.starts_with('=') {
        return false;
    }
    const FALLIBLE_CALLS: &[&str] = &[
        "send",
        "write",
        "write_all",
        "flush",
        "remove_file",
        "remove_dir_all",
        "create_dir_all",
        "rename",
        "copy",
        "set_permissions",
    ];
    FALLIBLE_CALLS.iter().any(|call| {
        let bytes = code.as_bytes();
        let mut start = 0;
        while let Some(pos) = code[start..].find(call) {
            let abs = start + pos;
            let before_ok = abs == 0 || !is_ident_byte(bytes[abs - 1]);
            let after = &code[abs + call.len()..];
            if before_ok && after.trim_start().starts_with('(') {
                return true;
            }
            start = abs + call.len();
        }
        false
    })
}

pub fn audit_file(file_path: &Path, rel_path: &str) -> Vec<Finding> {
    let Ok(content) = fs::read_to_string(file_path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let stripped = strip_comments_and_strings(&lines);
    let mut findings = Vec::new();

    let file_is_test = is_test_file(rel_path);
    let is_lib_rs = rel_path == "src/lib.rs" || rel_path.ends_with("/src/lib.rs");
    let has_async_fn = stripped
        .iter()
        .any(|l| contains_word(l, "async") && contains_word(l, "fn"));

    let mut cfg_test_pending = false;
    let mut cfg_test_active = false;
    let mut cfg_test_depth: i32 = 0;
    let mut prod_clone_count: usize = 0;

    for (idx, raw_line) in lines.iter().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw_line.trim();
        let code = &stripped[idx];
        let code_trimmed = code.trim();
        if code_trimmed.is_empty() {
            continue;
        }

        if code_trimmed.starts_with("#[cfg(test)]")
            || code_trimmed.starts_with("#[test]")
            || code_trimmed.starts_with("#[tokio::test]")
        {
            cfg_test_pending = true;
        }

        let in_test = file_is_test || cfg_test_active || cfg_test_pending;

        if cfg_test_pending || cfg_test_active {
            let mut saw_brace = false;
            for ch in code.chars() {
                if ch == '{' {
                    cfg_test_depth += 1;
                    cfg_test_active = true;
                    cfg_test_pending = false;
                    saw_brace = true;
                } else if ch == '}' {
                    cfg_test_depth -= 1;
                }
            }
            if cfg_test_pending && !saw_brace && code_trimmed.ends_with(';') {
                cfg_test_pending = false;
            }
            if cfg_test_active && cfg_test_depth <= 0 {
                cfg_test_active = false;
                cfg_test_depth = 0;
            }
        }

        if !in_test {
            prod_clone_count += count_clone_calls(code);
        }

        if !in_test && (has_method_call(code, "unwrap") || has_method_call(code, "expect")) {
            findings.push(Finding {
                rule: "PROD_UNWRAP".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Avoid .unwrap()/.expect() in production code; propagate with ? or handle explicitly.".to_owned(),
            });
        }

        if has_unsafe_item(code) {
            let prev = idx
                .checked_sub(1)
                .and_then(|i| lines.get(i))
                .copied()
                .unwrap_or("")
                .trim();
            let prev2 = idx
                .checked_sub(2)
                .and_then(|i| lines.get(i))
                .copied()
                .unwrap_or("")
                .trim();
            if !prev.contains("SAFETY:")
                && !prev2.contains("SAFETY:")
                && !raw_line.contains("SAFETY:")
            {
                findings.push(Finding {
                    rule: "UNDOCUMENTED_UNSAFE".to_owned(),
                    severity: Severity::Error,
                    file: rel_path.to_owned(),
                    line: line_num,
                    message: "unsafe block/fn missing preceding // SAFETY: comment.".to_owned(),
                });
            }
        }

        if trimmed.starts_with("#[allow(")
            && trimmed.contains(")]")
            && !trimmed.contains("reason =")
        {
            findings.push(Finding {
                rule: "ALLOW_WITHOUT_REASON".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message: "#[allow(...)] should include reason = \"...\" (or use #[expect(..., reason = \"...\")]).".to_owned(),
            });
        }

        if !in_test && (has_macro_call(code, "dbg") || has_macro_call(code, "todo")) {
            findings.push(Finding {
                rule: "DBG_OR_TODO".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Remove dbg!()/todo!() macro from production code.".to_owned(),
            });
        }

        if !in_test
            && (has_macro_call(code, "panic")
                || has_macro_call(code, "unimplemented")
                || has_macro_call(code, "unreachable"))
        {
            findings.push(Finding {
                rule: "PROD_PANIC_MACRO".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Avoid panic!()/unimplemented!()/unreachable!() in production code; return a typed Result.".to_owned(),
            });
        }

        if !in_test && has_raw_bool_param(code) {
            findings.push(Finding {
                rule: "RAW_BOOL_PARAM".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message:
                    "Prefer a two-variant enum over a raw bool parameter for call-site clarity."
                        .to_owned(),
            });
        }

        if has_box_dyn_error_pub_api(code) {
            findings.push(Finding {
                rule: "BOX_DYN_ERROR_API".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Prefer a structured thiserror enum over Box<dyn Error> in public APIs."
                    .to_owned(),
            });
        }

        if !in_test
            && has_async_fn
            && (code.contains("std::thread::sleep") || code.contains("std::fs::"))
        {
            findings.push(Finding {
                rule: "BLOCKING_IN_ASYNC_FILE".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Blocking std::fs/std::thread::sleep in file containing async fn; use tokio::fs or spawn_blocking.".to_owned(),
            });
        }

        if !in_test
            && has_async_fn
            && (code.contains("std::sync::Mutex") || code.contains("std::sync::RwLock"))
        {
            findings.push(Finding {
                rule: "MUTEX_ACROSS_AWAIT".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "std::sync::Mutex/RwLock in async file risks holding lock across .await; use tokio::sync or isolate sync scope.".to_owned(),
            });
        }

        if !in_test && is_silent_error_drop(code) {
            findings.push(Finding {
                rule: "SILENT_ERROR_DROP".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Silent `let _ = ...` drops Result from fallible I/O or channel call; handle or log explicitly.".to_owned(),
            });
        }

        if !in_test
            && is_lib_rs
            && (has_macro_call(code, "println") || has_macro_call(code, "eprintln"))
        {
            findings.push(Finding {
                rule: "PRINTLN_IN_LIB".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Avoid println!/eprintln! in library code; use tracing or return structured output.".to_owned(),
            });
        }

        if !in_test && code.contains("mem::transmute") {
            findings.push(Finding {
                rule: "TRANSMUTE_USAGE".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message:
                    "Avoid std::mem::transmute in production; use safe conversions or bytemuck."
                        .to_owned(),
            });
        }

        if !in_test && has_hardcoded_secret(raw_line) {
            findings.push(Finding {
                rule: "HARDCODED_SECRET".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Potential hardcoded secret/private key detected; load from environment or secret manager.".to_owned(),
            });
        }
    }

    if !file_is_test && lines.len() > 800 {
        findings.push(Finding {
            rule: "LARGE_FILE_LOC".to_owned(),
            severity: Severity::Warn,
            file: rel_path.to_owned(),
            line: 1,
            message: format!(
                "File has {} lines (exceeds 800-line ceiling); consider splitting into smaller modules.",
                lines.len()
            ),
        });
    }

    if !file_is_test && prod_clone_count >= 8 {
        findings.push(Finding {
            rule: "CLONE_DENSITY".to_owned(),
            severity: Severity::Warn,
            file: rel_path.to_owned(),
            line: 1,
            message: format!(
                "High .clone() count ({prod_clone_count}) in production code; check if borrowing (&str, &[T]) removes copies."
            ),
        });
    }

    findings
}

fn audit_cargo_tomls(cwd: &Path, exclude: &[String]) -> Vec<Finding> {
    let mut cargo_paths = Vec::new();
    collect_files(
        cwd,
        "Cargo.toml",
        MatchKind::ExactName,
        cwd,
        exclude,
        &mut cargo_paths,
    );
    let mut findings = Vec::new();

    for cargo_path in cargo_paths {
        let rel = normalize_rel(cwd, &cargo_path);
        let crate_dir = cargo_path.parent().unwrap_or(cwd);
        let Ok(content) = fs::read_to_string(&cargo_path) else {
            continue;
        };
        let has_lib = content.lines().any(|l| l.trim_start().starts_with("[lib]"))
            || crate_dir.join("src").join("lib.rs").exists();

        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                continue;
            }
            if trimmed.contains("git")
                && trimmed.contains('=')
                && (contains_word(trimmed, "git"))
                && !contains_word(trimmed, "rev")
                && !contains_word(trimmed, "tag")
            {
                findings.push(Finding {
                    rule: "UNPINNED_GIT_DEP".to_owned(),
                    severity: Severity::Warn,
                    file: rel.clone(),
                    line: idx + 1,
                    message: "Git dependency without rev= or tag= (e.g. anomalyco/rune should pin a dev rev).".to_owned(),
                });
            }
            if has_lib
                && contains_word(trimmed, "tokio")
                && trimmed.contains("features")
                && (trimmed.contains("\"full\"") || trimmed.contains("'full'"))
            {
                findings.push(Finding {
                    rule: "TOKIO_FULL_IN_LIB".to_owned(),
                    severity: Severity::Warn,
                    file: rel.clone(),
                    line: idx + 1,
                    message: "Library crate enables tokio features=[\"full\"]; enable only needed features.".to_owned(),
                });
            }
            if (trimmed.contains("\"*\"") || trimmed.contains("'*'")) && trimmed.contains('=') {
                findings.push(Finding {
                    rule: "WILDCARD_DEP_VERSION".to_owned(),
                    severity: Severity::Warn,
                    file: rel.clone(),
                    line: idx + 1,
                    message:
                        "Avoid wildcard \"*\" dependency version; pin a concrete semver range."
                            .to_owned(),
                });
            }
        }
    }

    findings
}

fn load_waivers(cwd: &Path) -> Vec<Waiver> {
    let project_json = cwd.join(".ohmyrust").join("project.json");
    let Ok(raw) = fs::read_to_string(project_json) else {
        return Vec::new();
    };
    let Ok(val) = parse_json(&raw) else {
        return Vec::new();
    };
    let Some(obj) = val.as_object() else {
        return Vec::new();
    };
    let Some(arr) = obj.get("waivers").and_then(JsonValue::as_array) else {
        return Vec::new();
    };

    let mut waivers = Vec::new();
    for item in arr {
        let Some(wobj) = item.as_object() else {
            continue;
        };
        let Some(rule) = wobj.get("rule").and_then(JsonValue::as_str) else {
            continue;
        };
        let Some(reason) = wobj.get("reason").and_then(JsonValue::as_str) else {
            continue;
        };
        if reason.trim().is_empty() {
            continue;
        }
        let file = wobj
            .get("file")
            .and_then(JsonValue::as_str)
            .map(|f| f.replace('\\', "/"));
        waivers.push(Waiver {
            rule: rule.to_owned(),
            reason: reason.to_owned(),
            file,
        });
    }
    waivers
}

fn is_waived(finding: &Finding, waivers: &[Waiver]) -> bool {
    let norm_file = finding.file.replace('\\', "/");
    waivers
        .iter()
        .any(|w| w.rule == finding.rule && w.file.as_deref().is_none_or(|wf| wf == norm_file))
}

pub fn run_audit(opts: &AuditOptions) -> AuditReport {
    let cwd = resolve_cwd(Some(&opts.cwd));
    let mut rs_files = Vec::new();
    collect_files(
        &cwd,
        ".rs",
        MatchKind::Suffix,
        &cwd,
        &opts.exclude,
        &mut rs_files,
    );

    let mut raw_findings = audit_cargo_tomls(&cwd, &opts.exclude);
    let mut lines_scanned = 0_usize;
    for file in &rs_files {
        let rel = normalize_rel(&cwd, file);
        if let Ok(text) = fs::read_to_string(file) {
            lines_scanned += text.lines().count();
        }
        raw_findings.extend(audit_file(file, &rel));
    }

    if !opts.rules_filter.is_empty() {
        raw_findings.retain(|f| opts.rules_filter.iter().any(|r| r == &f.rule));
    }

    let waivers = load_waivers(&cwd);
    let mut findings = Vec::new();
    let mut waived_count = 0_usize;
    for f in raw_findings {
        if is_waived(&f, &waivers) {
            waived_count += 1;
        } else {
            findings.push(f);
        }
    }

    let errors = findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    let warnings = findings
        .iter()
        .filter(|f| f.severity == Severity::Warn)
        .count();

    let penalty = errors
        .saturating_mul(15)
        .saturating_add(warnings.saturating_mul(5));
    let score = 100_u32.saturating_sub(u32::try_from(penalty).unwrap_or(100));
    let failed = errors > 0 || (opts.strict == StrictMode::Strict && warnings > 0);

    let status = if failed {
        "fail"
    } else if warnings > 0 {
        "warn"
    } else {
        "pass"
    };

    AuditReport {
        status: status.to_owned(),
        exit_code: if failed { 2 } else { 0 },
        score,
        cwd,
        files_scanned: rs_files.len(),
        lines_scanned,
        errors,
        warnings,
        waived_count,
        findings,
    }
}
