use std::path::Path;
use std::time::Duration;

use crate::audit::{Finding, Severity};
use crate::audit_strip::contains_word;
use crate::fs_util::run_command_with_timeout;

const MIN_REASON_LEN: usize = 12;

const TRIVIAL_REASONS: &[&str] = &[
    "ok", "safe", "fix", "todo", "later", "temp", "tmp", "ignore", "none", "wip", "hack", "skip",
    "na", "n/a", "trust me", "works", "needed",
];

/// Returns `true` if a waiver or safety reason is too short or a known placeholder.
pub(crate) fn is_trivial_reason(reason: &str) -> bool {
    let cleaned = reason
        .trim()
        .trim_matches(|c: char| c == '"' || c == '\'' || c == '.' || c == '!')
        .trim();
    if cleaned.chars().count() < MIN_REASON_LEN {
        return true;
    }
    let lower = cleaned.to_ascii_lowercase();
    if TRIVIAL_REASONS.contains(&lower.as_str()) {
        return true;
    }
    lower.starts_with("todo:")
        || lower.starts_with("fixme:")
        || lower.contains("document reason")
        || lower.contains("temporary workaround")
        || lower.contains("placeholder")
}

/// Extracts `reason = "..."` from an attribute or inline waiver line, handling whitespace and `\"`.
pub(crate) fn extract_reason_literal(text: &str) -> Option<&str> {
    let mut search_from = 0;
    while let Some(rel_pos) = text[search_from..].find("reason") {
        let pos = search_from + rel_pos;
        let before_ok = pos == 0
            || !text.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && text.as_bytes()[pos - 1] != b'_';
        let after = &text[pos + "reason".len()..];
        let trimmed_after = after.trim_start();
        if before_ok && let Some(after_eq) = trimmed_after.strip_prefix('=') {
            let after_val = after_eq.trim_start();
            if let Some(inner) = after_val.strip_prefix('"') {
                let mut escaped = false;
                for (i, ch) in inner.char_indices() {
                    if escaped {
                        escaped = false;
                        continue;
                    }
                    if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        return Some(&inner[..i]);
                    }
                }
                return None;
            }
        }
        search_from = pos + "reason".len();
    }
    None
}

/// Checks if a `#[allow(...)]` or `#![allow(...)]` attribute is overly broad.
pub(crate) fn check_broad_allow(trimmed: &str, rel_path: &str, line_num: usize) -> Option<Finding> {
    let is_inner = trimmed.starts_with("#![allow(");
    let is_outer = trimmed.starts_with("#[allow(");
    if !(is_inner || is_outer) {
        return None;
    }
    if is_inner
        || trimmed.contains("clippy::all")
        || contains_word(trimmed, "warnings")
        || trimmed.contains("clippy::pedantic")
    {
        return Some(Finding {
            rule: "BROAD_ALLOW_SUPPRESSION".to_owned(),
            severity: Severity::Error,
            file: rel_path.to_owned(),
            line: line_num,
            message: "Overly broad lint suppression (#![allow(...)] or allow(clippy::all/warnings)); scope #[expect(..., reason = \"...\")] to a specific lint and item.".to_owned(),
        });
    }
    None
}

/// Validates that `reason = "..."` in `#[allow]`/`#[expect]` is substantive.
pub(crate) fn check_trivial_attr_reason(
    trimmed: &str,
    rel_path: &str,
    line_num: usize,
) -> Option<Finding> {
    if !(trimmed.starts_with("#[allow(")
        || trimmed.starts_with("#![allow(")
        || trimmed.starts_with("#[expect(")
        || trimmed.starts_with("#![expect("))
    {
        return None;
    }
    let reason = extract_reason_literal(trimmed)?;
    if is_trivial_reason(reason) {
        return Some(Finding {
            rule: "TRIVIAL_WAIVER_REASON".to_owned(),
            severity: Severity::Error,
            file: rel_path.to_owned(),
            line: line_num,
            message: format!(
                "Suppression reason \"{reason}\" is trivial; explain the invariant or constraint (>= {MIN_REASON_LEN} chars)."
            ),
        });
    }
    None
}

/// Checks whether a `// SAFETY:` comment block has a substantive explanation and counts contract tags.
pub(crate) fn inspect_safety_comment(
    lines: &[&str],
    unsafe_idx: usize,
    rel_path: &str,
    line_num: usize,
) -> (Option<Finding>, bool) {
    let mut safety_text = String::new();
    let mut has_contract_tag = false;

    let collect_line = |l: &str, buf: &mut String, has_tag: &mut bool| {
        if l.contains("PRE:") || l.contains("POST:") || l.contains("INVARIANT:") {
            *has_tag = true;
        }
        if let Some(pos) = l.find("SAFETY:") {
            let after = l[pos + "SAFETY:".len()..].trim();
            if !after.is_empty() {
                if !buf.is_empty() {
                    buf.push(' ');
                }
                buf.push_str(after);
            }
        }
    };

    collect_line(lines[unsafe_idx], &mut safety_text, &mut has_contract_tag);
    let mut back = unsafe_idx;
    while back > 0 {
        back -= 1;
        let prev = lines[back].trim();
        if prev.is_empty()
            || prev.starts_with("//")
            || prev.starts_with("/*")
            || prev.starts_with('*')
            || prev.starts_with("#[")
        {
            collect_line(prev, &mut safety_text, &mut has_contract_tag);
        } else {
            break;
        }
    }

    let finding = if safety_text.trim().is_empty() || is_trivial_reason(&safety_text) {
        Some(Finding {
            rule: "WEAK_SAFETY_COMMENT".to_owned(),
            severity: Severity::Warn,
            file: rel_path.to_owned(),
            line: line_num,
            message: format!(
                "// SAFETY: comment \"{}\" is empty or too vague; state the upheld precondition/invariant (PRE:/POST:/INVARIANT:).",
                safety_text.trim()
            ),
        })
    } else {
        None
    };

    (finding, has_contract_tag)
}

pub(crate) fn has_inline_waiver_on_line(line: &str, rule: &str) -> bool {
    let Some(pos) = line.find("ohmyrust:allow") else {
        return false;
    };
    let rest = &line[pos + "ohmyrust:allow".len()..];
    if !contains_word(rest, rule) {
        return false;
    }
    extract_reason_literal(rest).is_some_and(|r| !is_trivial_reason(r))
}

pub(crate) fn has_inline_waiver(lines: &[&str], line_idx: usize, rule: &str) -> bool {
    let on_same = lines
        .get(line_idx)
        .is_some_and(|l| has_inline_waiver_on_line(l, rule));
    let on_prev = line_idx
        .checked_sub(1)
        .and_then(|i| lines.get(i))
        .is_some_and(|l| has_inline_waiver_on_line(l, rule));
    on_same || on_prev
}

pub(crate) fn collect_changed_rel_paths(cwd: &Path) -> Option<Vec<String>> {
    let prefix_res = run_command_with_timeout(
        "git",
        &["rev-parse", "--show-prefix"],
        Some(cwd),
        Duration::from_secs(3),
    )
    .ok();
    let prefix = prefix_res
        .filter(|r| r.exit_code == 0)
        .map(|r| r.stdout.trim().to_owned())
        .unwrap_or_default();

    let res = run_command_with_timeout(
        "git",
        &["status", "--porcelain", "--untracked-files=all", "--", "."],
        Some(cwd),
        Duration::from_secs(5),
    )
    .ok()?;
    if res.exit_code != 0 {
        return None;
    }
    let mut paths = Vec::new();
    for line in res.stdout.lines() {
        if line.len() < 4 {
            continue;
        }
        let raw = line[3..].trim();
        let target = raw.rsplit(" -> ").next().unwrap_or(raw).trim();
        let cleaned = target.trim_matches('"').replace('\\', "/");
        let rel = if !prefix.is_empty() && cleaned.starts_with(&prefix) {
            cleaned[prefix.len()..].to_owned()
        } else {
            cleaned
        };
        if !rel.is_empty() {
            paths.push(rel);
        }
    }
    Some(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trivial_reason_rejects_short_and_placeholders() {
        assert!(is_trivial_reason("ok"));
        assert!(is_trivial_reason("fix"));
        assert!(is_trivial_reason("short"));
        assert!(!is_trivial_reason("pointer is aligned and non-null"));
    }

    #[test]
    fn extract_reason_parses_both_spacing_styles() {
        assert_eq!(
            extract_reason_literal("#[allow(dead_code, reason = \"used by FFI\")]"),
            Some("used by FFI")
        );
        assert_eq!(
            extract_reason_literal("// ohmyrust:allow PROD_UNWRAP reason=\"static invariant\""),
            Some("static invariant")
        );
    }
}
