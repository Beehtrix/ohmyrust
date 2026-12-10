//! Line-level rule predicates used by the audit scanner.
//!
//! These helpers inspect already comment/string-stripped Rust source spans and
//! answer one question each, so `audit.rs` can stay focused on scanning and scoring.

use crate::audit_strip::{contains_word, contains_word_at_start, is_ident_byte};

pub(crate) fn collect_attribute_span(lines: &[&str], start_idx: usize, max_lines: usize) -> String {
    let mut joined = String::new();
    let mut depth = 0_i32;
    let mut opened = false;
    let mut in_string = false;
    let mut escaped = false;
    let mut in_block_comment = false;
    let end = (start_idx + max_lines).min(lines.len());
    for line in &lines[start_idx..end] {
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(line.trim());
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            let next = chars.get(i + 1).copied();
            if in_block_comment {
                if ch == '*' && next == Some('/') {
                    in_block_comment = false;
                    i += 2;
                    continue;
                }
                i += 1;
                continue;
            }
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                i += 1;
                continue;
            }
            if ch == '/' && next == Some('/') {
                break;
            }
            if ch == '/' && next == Some('*') {
                in_block_comment = true;
                i += 2;
                continue;
            }
            match ch {
                '"' => in_string = true,
                '(' => {
                    opened = true;
                    depth += 1;
                }
                ')' if opened => {
                    depth -= 1;
                    if depth == 0 {
                        return joined;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    joined
}

pub(crate) fn collect_multiline_span(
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

pub(crate) fn has_unsafe_item(code: &str) -> bool {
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

pub(crate) fn has_raw_bool_param(code: &str) -> bool {
    let Some(fn_pos) = code.find("fn ") else {
        return false;
    };
    let after_fn = &code[fn_pos + 3..];
    let mut angle_depth = 0_usize;
    let mut prev_char = '\0';
    let mut paren_open = None;
    for (idx, ch) in after_fn.char_indices() {
        match ch {
            '<' => angle_depth += 1,
            '>' if prev_char != '-' => angle_depth = angle_depth.saturating_sub(1),
            '(' if angle_depth == 0 => {
                paren_open = Some(idx);
                break;
            }
            _ => {}
        }
        prev_char = ch;
    }
    let Some(paren_open) = paren_open else {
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

pub(crate) fn has_box_dyn_error_pub_api(code: &str) -> bool {
    let is_pub_fn = contains_word(code, "pub") && contains_word(code, "fn");
    if !is_pub_fn {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = code[start..].find("Box<") {
        let abs = start + pos;
        let rest = code[abs + 4..].trim_start();
        if let Some(after_dyn) = rest.strip_prefix("dyn")
            && (after_dyn.starts_with(char::is_whitespace) || after_dyn.is_empty())
        {
            let ty = after_dyn.trim_start();
            if contains_word_at_start(ty, "Error")
                || contains_word_at_start(ty, "std::error::Error")
            {
                return true;
            }
        }
        start = abs + 4;
    }
    false
}

pub(crate) fn is_silent_error_drop(code: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_bool_param_skips_generic_bounds() {
        assert!(!has_raw_bool_param("pub fn run<T: Fn(bool)>(cb: T) {}"));
        assert!(has_raw_bool_param(
            "pub fn run<T: Fn()>(flag: bool, cb: T) {}"
        ));
    }

    #[test]
    fn box_dyn_error_checks_all_occurrences_and_boundaries() {
        assert!(has_box_dyn_error_pub_api(
            "pub fn f(a: Box<u8>) -> Result<(), Box<dyn Error>> {}"
        ));
        assert!(!has_box_dyn_error_pub_api(
            "pub fn f() -> Box<dyn std::error::ErrorKind> {}"
        ));
    }
}
