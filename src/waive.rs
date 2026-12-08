use std::fs;
use std::path::Path;

use crate::audit::RULES;
use crate::cli::OutputMode;
use crate::fs_util::{ensure_gitignore_entry, iso8601_now, resolve_cwd};
use crate::json::{JsonValue, parse_json};

pub fn add_waiver(
    cwd: &Path,
    rule: &str,
    reason: &str,
    file: Option<&str>,
) -> Result<JsonValue, String> {
    if !RULES.iter().any(|r| r.id == rule) {
        return Err(format!(
            "Unknown rule '{rule}'. Run `ohmyrust audit --list-rules`."
        ));
    }
    if reason.trim().is_empty() {
        return Err("Waiver requires a non-empty --reason.".to_owned());
    }

    let meta_dir = cwd.join(".ohmyrust");
    let meta_path = meta_dir.join("project.json");
    let mut root = if meta_path.exists() {
        let raw = fs::read_to_string(&meta_path)
            .map_err(|e| format!("Failed to read {}: {e}", meta_path.display()))?;
        parse_json(&raw).map_err(|e| format!("Invalid JSON in {}: {e}", meta_path.display()))?
    } else {
        JsonValue::object()
    };

    let Some(obj) = root.as_object_mut() else {
        return Err("project.json root must be a JSON object".to_owned());
    };

    let mut waiver_pairs = vec![
        ("rule", JsonValue::String(rule.to_owned())),
        ("reason", JsonValue::String(reason.trim().to_owned())),
        ("added_at", JsonValue::String(iso8601_now())),
    ];
    if let Some(f) = file
        && !f.trim().is_empty()
    {
        waiver_pairs.push(("file", JsonValue::String(f.replace('\\', "/"))));
    }
    let new_waiver = JsonValue::from_pairs(waiver_pairs);

    let waivers_entry = obj
        .entry("waivers".to_owned())
        .or_insert_with(|| JsonValue::Array(Vec::new()));
    match waivers_entry {
        JsonValue::Array(list) => list.push(new_waiver.clone()),
        _ => *waivers_entry = JsonValue::Array(vec![new_waiver.clone()]),
    }

    fs::create_dir_all(&meta_dir)
        .map_err(|e| format!("Failed to create {}: {e}", meta_dir.display()))?;
    fs::write(&meta_path, format!("{}\n", root.to_pretty_string()))
        .map_err(|e| format!("Failed to write {}: {e}", meta_path.display()))?;
    ensure_gitignore_entry(cwd, ".ohmyrust/")
        .map_err(|e| format!("Failed to update .gitignore: {e}"))?;

    Ok(JsonValue::from_pairs(vec![
        ("status", JsonValue::String("ok".to_owned())),
        ("exit_code", JsonValue::Integer(0)),
        (
            "project_json",
            JsonValue::String(meta_path.to_string_lossy().into_owned()),
        ),
        ("waiver", new_waiver),
    ]))
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut cwd = resolve_cwd(None);
    let mut mode = OutputMode::Human;
    let mut rule: Option<String> = None;
    let mut reason: Option<String> = None;
    let mut file: Option<String> = None;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--json" {
            mode = OutputMode::Json;
        } else if arg == "--cwd" && idx + 1 < args.len() {
            cwd = resolve_cwd(Some(Path::new(&args[idx + 1])));
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--cwd=") {
            cwd = resolve_cwd(Some(Path::new(val)));
        } else if arg == "--reason" && idx + 1 < args.len() {
            reason = Some(args[idx + 1].clone());
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--reason=") {
            reason = Some(val.to_owned());
        } else if arg == "--file" && idx + 1 < args.len() {
            file = Some(args[idx + 1].clone());
            idx += 1;
        } else if let Some(val) = arg.strip_prefix("--file=") {
            file = Some(val.to_owned());
        } else if !arg.starts_with('-') && rule.is_none() {
            rule = Some(arg.clone());
        }
        idx += 1;
    }

    let Some(rule_id) = rule else {
        let msg = "Usage: ohmyrust waive <RULE_ID> --reason \"...\" [--file <relpath>] [--cwd <dir>] [--json]";
        match mode {
            OutputMode::Json => {
                let err = JsonValue::from_pairs(vec![
                    ("status", JsonValue::String("error".to_owned())),
                    ("exit_code", JsonValue::Integer(2)),
                    ("error", JsonValue::String(msg.to_owned())),
                ]);
                println!("{}", err.to_pretty_string());
            }
            OutputMode::Human => eprintln!("{msg}"),
        }
        return 2;
    };

    match add_waiver(
        &cwd,
        &rule_id,
        reason.as_deref().unwrap_or(""),
        file.as_deref(),
    ) {
        Ok(res) => {
            match mode {
                OutputMode::Json => println!("{}", res.to_pretty_string()),
                OutputMode::Human => println!("ohmyrust waive — recorded waiver for {rule_id}"),
            }
            0
        }
        Err(err) => {
            match mode {
                OutputMode::Json => {
                    let val = JsonValue::from_pairs(vec![
                        ("status", JsonValue::String("error".to_owned())),
                        ("exit_code", JsonValue::Integer(2)),
                        ("error", JsonValue::String(err)),
                    ]);
                    println!("{}", val.to_pretty_string());
                }
                OutputMode::Human => eprintln!("Error: {err}"),
            }
            2
        }
    }
}
