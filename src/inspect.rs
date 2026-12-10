use std::fs;
use std::path::PathBuf;

use crate::cli::{ArgCursor, OutputMode};
use crate::fs_util::sanitize_terminal_text;
use crate::json::{JsonValue, parse_json};
use crate::receipt::diff_receipts_json;

fn str_field<'a>(obj: &'a JsonValue, key: &str) -> Option<&'a str> {
    obj.as_object()?.get(key)?.as_str()
}

fn bool_field(obj: &JsonValue, key: &str) -> Option<bool> {
    match obj.as_object()?.get(key)? {
        JsonValue::Bool(b) => Some(*b),
        _ => None,
    }
}

fn int_field(obj: &JsonValue, key: &str) -> Option<i64> {
    match obj.as_object()?.get(key)? {
        JsonValue::Integer(i) => Some(*i),
        _ => None,
    }
}

fn format_human_receipt(val: &JsonValue) -> String {
    let mut lines = Vec::new();
    let tainted = bool_field(val, "tainted").unwrap_or(false);
    let badge = if tainted { "TAINTED" } else { "UNTAINTED" };
    let git_head = str_field(val, "git_head").unwrap_or("-");
    let lock_hash = str_field(val, "cargo_lock_hash").unwrap_or("-");
    lines.push(format!(
        "ohmyrust receipt — {badge} (git: {}, lock: {})",
        sanitize_terminal_text(git_head),
        sanitize_terminal_text(lock_hash)
    ));
    if let Some(rustc) = str_field(val, "rustc_version") {
        lines.push(format!("  rustc: {}", sanitize_terminal_text(rustc)));
    }
    if let Some(taint_arr) = val
        .as_object()
        .and_then(|o| o.get("taint_reasons"))
        .and_then(JsonValue::as_array)
        && !taint_arr.is_empty()
    {
        lines.push("  taint_reasons:".to_owned());
        for item in taint_arr {
            if let Some(s) = item.as_str() {
                lines.push(format!("    - {}", sanitize_terminal_text(s)));
            }
        }
    }
    if let Some(assumptions) = val.as_object().and_then(|o| o.get("assumptions")) {
        lines.push(format!(
            "  assumptions: waived={}, allow_attrs={}, unsafe={}, ffi_extern={}, inline_asm={}, unsafe_verify={}",
            int_field(assumptions, "waived_count").unwrap_or(0),
            int_field(assumptions, "allow_attributes_count").unwrap_or(0),
            int_field(assumptions, "unsafe_blocks_count").unwrap_or(0),
            int_field(assumptions, "ffi_extern_count").unwrap_or(0),
            int_field(assumptions, "inline_asm_count").unwrap_or(0),
            sanitize_terminal_text(str_field(assumptions, "unsafe_verification").unwrap_or("-")),
        ));
    }
    for key in ["cases", "improvements"] {
        if let Some(items) = val
            .as_object()
            .and_then(|o| o.get(key))
            .and_then(JsonValue::as_array)
        {
            lines.push(format!("  {key}: {}", items.len()));
            if key == "improvements" {
                for item in items {
                    lines.push(format!(
                        "    - {}: {} → {} (gate: {}, tainted: {})",
                        sanitize_terminal_text(str_field(item, "case_id").unwrap_or("-")),
                        int_field(item, "before_rule_count")
                            .map_or_else(|| "-".to_owned(), |n| n.to_string()),
                        int_field(item, "after_rule_count")
                            .map_or_else(|| "-".to_owned(), |n| n.to_string()),
                        sanitize_terminal_text(str_field(item, "gate_status").unwrap_or("-")),
                        bool_field(item, "tainted")
                            .map_or_else(|| "-".to_owned(), |b| b.to_string()),
                    ));
                }
            }
        }
    }
    lines.join("\n")
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut mode = OutputMode::Human;
    let mut positionals: Vec<PathBuf> = Vec::new();
    let mut diff_mode = false;

    let mut cur = ArgCursor::new(args);
    while let Some(arg) = cur.next_arg() {
        if arg == "-h" || arg == "--help" {
            println!(
                "Usage: ohmyrust inspect [receipt.json] [--diff <base.json> <head.json>] [--json]"
            );
            return 0;
        } else if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--diff" {
            diff_mode = true;
        } else if arg.starts_with('-') {
            eprintln!("Error: unknown flag '{arg}'");
            return 2;
        } else {
            positionals.push(PathBuf::from(arg));
        }
    }

    let diff_paths = if diff_mode {
        positionals.clone()
    } else {
        Vec::new()
    };
    let receipt_path = if !diff_mode {
        positionals.into_iter().next()
    } else {
        None
    };

    if diff_mode {
        if diff_paths.len() != 2 {
            eprintln!("Usage: ohmyrust inspect --diff <base.json> <head.json> [--json]");
            return 2;
        }
        let Ok(base_raw) = fs::read_to_string(&diff_paths[0]) else {
            eprintln!("Failed to read {}", diff_paths[0].display());
            return 2;
        };
        let Ok(head_raw) = fs::read_to_string(&diff_paths[1]) else {
            eprintln!("Failed to read {}", diff_paths[1].display());
            return 2;
        };
        match diff_receipts_json(&base_raw, &head_raw) {
            Ok(diff_val) => {
                let regressed = bool_field(&diff_val, "regressed").unwrap_or(false);
                match mode {
                    OutputMode::Json => println!("{}", diff_val.to_pretty_string()),
                    OutputMode::Human => {
                        println!(
                            "ohmyrust receipt diff — {}",
                            if regressed { "REGRESSED" } else { "OK" }
                        );
                        println!("{}", diff_val.to_pretty_string());
                    }
                }
                return if regressed { 2 } else { 0 };
            }
            Err(e) => {
                eprintln!("Error: {e}");
                return 2;
            }
        }
    }

    let path = receipt_path.unwrap_or_else(|| PathBuf::from(".ohmyrust/receipt.json"));
    let Ok(raw) = fs::read_to_string(&path) else {
        eprintln!("Failed to read {}", path.display());
        return 2;
    };
    match parse_json(&raw) {
        Ok(val) => {
            let valid_schema = val
                .as_object()
                .is_some_and(|o| o.contains_key("tainted") && o.contains_key("assumptions"));
            if !valid_schema {
                eprintln!(
                    "Invalid receipt schema in {}: missing 'tainted' or 'assumptions'",
                    path.display()
                );
                return 2;
            }
            match mode {
                OutputMode::Json => println!("{}", val.to_pretty_string()),
                OutputMode::Human => println!("{}", format_human_receipt(&val)),
            }
            0
        }
        Err(e) => {
            eprintln!("Invalid receipt JSON in {}: {e}", path.display());
            2
        }
    }
}
