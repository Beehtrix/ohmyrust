use std::fs;
use std::path::{Path, PathBuf};

use crate::audit_anti_cheat::{
    check_broad_allow, check_trivial_attr_reason, collect_changed_rel_paths,
    extract_reason_literal, has_inline_waiver, inspect_safety_comment, is_trivial_reason,
};
use crate::audit_cargo::{audit_cargo_tomls, has_unbounded_channel, is_waived, load_waivers};
use crate::audit_strip::{
    contains_word, contains_word_at_start, count_clone_calls, has_hardcoded_secret, has_macro_call,
    has_method_call, is_ident_byte, strip_comments_and_strings,
};
use crate::cli::StrictMode;
use crate::fs_util::resolve_cwd;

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

pub use crate::audit_cargo::RULES;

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
    pub changed_only: bool,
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

pub(crate) fn normalize_rel(root: &Path, full: &Path) -> String {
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

pub(crate) fn collect_files(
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
        let Ok(meta) = fs::symlink_metadata(&full) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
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
pub(crate) enum MatchKind {
    ExactName,
    Suffix,
}

fn is_test_file(rel_path: &str) -> bool {
    rel_path.starts_with("tests/") || rel_path.contains("/tests/") || rel_path.ends_with("_test.rs")
}

fn collect_multiline_span(
    stripped: &[String],
    start_idx: usize,
    stop_chars: &[char],
    max_lines: usize,
) -> String {
    let mut joined = String::new();
    let end = (start_idx + max_lines).min(stripped.len());
    for line in &stripped[start_idx..end] {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(t);
        if t.chars().any(|c| stop_chars.contains(&c)) {
            break;
        }
    }
    joined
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
                || contains_word_at_start(rest, "extern")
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
    let mut depth = 1_usize;
    let mut end_idx = inside.len();
    for (idx, ch) in inside.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end_idx = idx;
                    break;
                }
            }
            _ => {}
        }
    }
    let params = &inside[..end_idx];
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
    audit_file_with_inline(file_path, rel_path).0
}

fn audit_file_with_inline(file_path: &Path, rel_path: &str) -> (Vec<Finding>, usize, usize) {
    let Ok(content) = fs::read_to_string(file_path) else {
        return (Vec::new(), 0, 0);
    };
    let lines: Vec<&str> = content.lines().collect();
    let line_count = lines.len();
    let raw_findings = audit_lines(&lines, rel_path);
    let mut kept = Vec::new();
    let mut inline_waived = 0_usize;
    for f in raw_findings {
        if has_inline_waiver(&lines, f.line.saturating_sub(1), &f.rule) {
            inline_waived += 1;
        } else {
            kept.push(f);
        }
    }
    (kept, inline_waived, line_count)
}

fn audit_lines(lines: &[&str], rel_path: &str) -> Vec<Finding> {
    let stripped = strip_comments_and_strings(lines);
    let mut findings = Vec::new();

    let file_is_test = is_test_file(rel_path);
    let is_lib_rs = rel_path == "src/lib.rs" || rel_path.ends_with("/src/lib.rs");
    let has_async_fn = !file_is_test
        && stripped.iter().any(|l| {
            let t = l.trim();
            !t.starts_with("#[tokio::test")
                && !t.starts_with("#[async_std::test")
                && contains_word(l, "async")
                && contains_word(l, "fn")
        });

    let mut cfg_test_pending = false;
    let mut cfg_test_active = false;
    let mut cfg_test_depth: i32 = 0;
    let mut async_fn_pending = false;
    let mut async_fn_active = false;
    let mut async_fn_depth: i32 = 0;
    let mut prod_clone_count: usize = 0;

    for (idx, raw_line) in lines.iter().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw_line.trim();
        let code = &stripped[idx];
        let code_trimmed = code.trim();
        let in_test_pre = file_is_test || cfg_test_active || cfg_test_pending;
        if !in_test_pre && has_hardcoded_secret(raw_line) {
            findings.push(Finding {
                rule: "HARDCODED_SECRET".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Potential hardcoded secret/private key detected; load from environment or secret manager.".to_owned(),
            });
        }
        if let Some(pos) = raw_line.find("ohmyrust:allow") {
            let rest = &raw_line[pos + "ohmyrust:allow".len()..];
            if let Some(reason) = extract_reason_literal(rest)
                && is_trivial_reason(reason)
            {
                findings.push(Finding {
                    rule: "TRIVIAL_WAIVER_REASON".to_owned(),
                    severity: Severity::Error,
                    file: rel_path.to_owned(),
                    line: line_num,
                    message: format!(
                        "Inline waiver reason \"{reason}\" is trivial; explain the invariant or constraint (>= 12 chars)."
                    ),
                });
            }
        }
        if code_trimmed.is_empty() {
            continue;
        }

        if code_trimmed.starts_with("#[cfg(test)]")
            || code_trimmed.starts_with("#[cfg(all(test")
            || code_trimmed.starts_with("#[test]")
            || code_trimmed.starts_with("#[tokio::test")
            || code_trimmed.starts_with("#[async_std::test")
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

        if !in_test && contains_word(code, "async") && contains_word(code, "fn") {
            async_fn_pending = true;
        }
        let in_async_fn = async_fn_active || async_fn_pending;
        if async_fn_pending || async_fn_active {
            let mut saw_brace = false;
            for ch in code.chars() {
                if ch == '{' {
                    async_fn_depth += 1;
                    async_fn_active = true;
                    async_fn_pending = false;
                    saw_brace = true;
                } else if ch == '}' {
                    async_fn_depth -= 1;
                }
            }
            if async_fn_pending && !saw_brace && code_trimmed.ends_with(';') {
                async_fn_pending = false;
            }
            if async_fn_active && async_fn_depth <= 0 {
                async_fn_active = false;
                async_fn_depth = 0;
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
            let mut has_safety = raw_line.contains("SAFETY:");
            let mut back = idx;
            while !has_safety && back > 0 {
                back -= 1;
                let prev = lines[back].trim();
                if prev.contains("SAFETY:") {
                    has_safety = true;
                    break;
                }
                if !(prev.is_empty()
                    || prev.starts_with("//")
                    || prev.starts_with("/*")
                    || prev.starts_with('*')
                    || prev.ends_with("*/")
                    || prev.starts_with("#["))
                {
                    break;
                }
            }
            if !has_safety {
                findings.push(Finding {
                    rule: "UNDOCUMENTED_UNSAFE".to_owned(),
                    severity: Severity::Error,
                    file: rel_path.to_owned(),
                    line: line_num,
                    message: "unsafe block/fn missing preceding // SAFETY: comment.".to_owned(),
                });
            } else if let (Some(weak_finding), _) =
                inspect_safety_comment(lines, idx, rel_path, line_num)
            {
                findings.push(weak_finding);
            }
        }

        if let Some(f) = check_broad_allow(trimmed, rel_path, line_num) {
            findings.push(f);
        }
        if let Some(f) = check_trivial_attr_reason(trimmed, rel_path, line_num) {
            findings.push(f);
        }
        if (code_trimmed.starts_with("#[allow(") || code_trimmed.starts_with("#![allow("))
            && code_trimmed.contains(")]")
            && extract_reason_literal(trimmed).is_none()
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

        let fn_span = if contains_word(code, "fn") && !code.contains('{') && !code.contains(';') {
            Some(collect_multiline_span(&stripped, idx, &['{', ';'], 12))
        } else {
            None
        };
        let fn_code = fn_span.as_deref().unwrap_or(code);

        if !in_test && has_raw_bool_param(fn_code) {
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

        if has_box_dyn_error_pub_api(fn_code) {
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
            && (in_async_fn || has_async_fn)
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
            && in_async_fn
            && (code.contains("std::sync::Mutex") || code.contains("std::sync::RwLock"))
        {
            findings.push(Finding {
                rule: "MUTEX_ACROSS_AWAIT".to_owned(),
                severity: Severity::Error,
                file: rel_path.to_owned(),
                line: line_num,
                message: "std::sync::Mutex/RwLock in async fn risks holding lock across .await; use tokio::sync or isolate sync scope.".to_owned(),
            });
        }

        let let_span = if code_trimmed.starts_with("let") && !code_trimmed.contains(';') {
            Some(collect_multiline_span(&stripped, idx, &[';'], 5))
        } else {
            None
        };
        let let_code = let_span.as_deref().unwrap_or(code);
        if !in_test && is_silent_error_drop(let_code) {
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

        if !in_test && has_unbounded_channel(code) {
            findings.push(Finding {
                rule: "UNBOUNDED_CHANNEL".to_owned(),
                severity: Severity::Warn,
                file: rel_path.to_owned(),
                line: line_num,
                message: "Unbounded channel risks unbounded memory growth; prefer bounded channel with backpressure.".to_owned(),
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

pub fn run_audit(opts: &AuditOptions) -> AuditReport {
    let cwd = resolve_cwd(Some(&opts.cwd));
    let changed_filter = if opts.changed_only {
        collect_changed_rel_paths(&cwd)
    } else {
        None
    };

    let mut rs_files = Vec::new();
    collect_files(
        &cwd,
        ".rs",
        MatchKind::Suffix,
        &cwd,
        &opts.exclude,
        &mut rs_files,
    );
    if let Some(ref changed) = changed_filter {
        rs_files.retain(|f| {
            let rel = normalize_rel(&cwd, f);
            changed.iter().any(|c| c == &rel)
        });
    }

    let mut raw_findings = audit_cargo_tomls(&cwd, &opts.exclude);
    if let Some(ref changed) = changed_filter {
        raw_findings.retain(|f| changed.iter().any(|c| c == &f.file));
    }

    let mut lines_scanned = 0_usize;
    let mut waived_count = 0_usize;
    if rs_files.len() >= 8 {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(rs_files.len());
        let chunk_size = rs_files.len().div_ceil(workers);
        let chunk_results: Vec<(usize, usize, Vec<Finding>)> = std::thread::scope(|s| {
            let mut handles = Vec::new();
            for chunk in rs_files.chunks(chunk_size) {
                let cwd_ref = &cwd;
                handles.push(s.spawn(move || {
                    let mut local_lines = 0_usize;
                    let mut local_waived = 0_usize;
                    let mut local_findings = Vec::new();
                    for file in chunk {
                        let rel = normalize_rel(cwd_ref, file);
                        let (ff, iw, lc) = audit_file_with_inline(file, &rel);
                        local_lines += lc;
                        local_waived += iw;
                        local_findings.extend(ff);
                    }
                    (local_lines, local_waived, local_findings)
                }));
            }
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (l, w, f) in chunk_results {
            lines_scanned += l;
            waived_count += w;
            raw_findings.extend(f);
        }
    } else {
        for file in &rs_files {
            let rel = normalize_rel(&cwd, file);
            let (file_findings, inline_waived, lc) = audit_file_with_inline(file, &rel);
            lines_scanned += lc;
            waived_count += inline_waived;
            raw_findings.extend(file_findings);
        }
    }

    if !opts.rules_filter.is_empty() {
        raw_findings.retain(|f| opts.rules_filter.iter().any(|r| r == &f.rule));
    }

    let waivers = load_waivers(&cwd);
    let mut findings = Vec::new();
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
