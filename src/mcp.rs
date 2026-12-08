use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use crate::VERSION;
use crate::audit::{AuditOptions, run_audit};
use crate::clean::run_clean;
use crate::cli::{ApplyMode, StrictMode};
use crate::deps::analyze_deps;
use crate::doctor::run_doctor;
use crate::gate::{GateOptions, run_gate};
use crate::json::{JsonValue, parse_json};
use crate::mcp_install::{McpInstallAction, McpInstallScope, run_mcp_install};
use crate::port::analyze_port;
use crate::scaffold::{ScaffoldOptions, scaffold_project};

fn json_rpc_result(id: JsonValue, result: JsonValue) -> JsonValue {
    JsonValue::from_pairs(vec![
        ("jsonrpc", JsonValue::String("2.0".to_owned())),
        ("id", id),
        ("result", result),
    ])
}

fn json_rpc_error(id: JsonValue, code: i64, message: &str) -> JsonValue {
    JsonValue::from_pairs(vec![
        ("jsonrpc", JsonValue::String("2.0".to_owned())),
        ("id", id),
        (
            "error",
            JsonValue::from_pairs(vec![
                ("code", JsonValue::Integer(code)),
                ("message", JsonValue::String(message.to_owned())),
            ]),
        ),
    ])
}

fn schema_cwd() -> JsonValue {
    JsonValue::from_pairs(vec![
        ("type", JsonValue::String("object".to_owned())),
        (
            "properties",
            JsonValue::from_pairs(vec![(
                "cwd",
                JsonValue::from_pairs(vec![
                    ("type", JsonValue::String("string".to_owned())),
                    (
                        "description",
                        JsonValue::String("Target project directory".to_owned()),
                    ),
                ]),
            )]),
        ),
    ])
}

fn tool_def(name: &str, description: &str, input_schema: JsonValue) -> JsonValue {
    JsonValue::from_pairs(vec![
        ("name", JsonValue::String(name.to_owned())),
        ("description", JsonValue::String(description.to_owned())),
        ("inputSchema", input_schema),
    ])
}

fn tools_list() -> JsonValue {
    let tools = vec![
        tool_def(
            "ohmyrust_doctor",
            "Audit Rust toolchain, RUSTC_WRAPPER conflicts, edition, and project config.",
            schema_cwd(),
        ),
        tool_def(
            "ohmyrust_audit",
            "Run 18-rule zero-compile static analysis on a Rust project.",
            schema_cwd(),
        ),
        tool_def(
            "ohmyrust_gate",
            "Run verification gate (audit, fmt, clippy, test, deny, machete).",
            schema_cwd(),
        ),
        tool_def(
            "ohmyrust_deps",
            "Inspect Cargo.lock for duplicate crate versions.",
            schema_cwd(),
        ),
        tool_def(
            "ohmyrust_port",
            "Analyze non-Rust repo and recommend fast-anything vs rust-anything porting strategy.",
            schema_cwd(),
        ),
        tool_def(
            "ohmyrust_clean",
            "Measure ./target size and compact stale artifacts.",
            schema_cwd(),
        ),
        tool_def(
            "ohmyrust_new",
            "Scaffold a lint-clean Rust project (cli, lib, service, workspace, rune-gui, gpui, iced, egui).",
            JsonValue::from_pairs(vec![
                ("type", JsonValue::String("object".to_owned())),
                (
                    "required",
                    JsonValue::Array(vec![
                        JsonValue::String("kind".to_owned()),
                        JsonValue::String("name".to_owned()),
                    ]),
                ),
                (
                    "properties",
                    JsonValue::from_pairs(vec![
                        (
                            "kind",
                            JsonValue::from_pairs(vec![(
                                "type",
                                JsonValue::String("string".to_owned()),
                            )]),
                        ),
                        (
                            "name",
                            JsonValue::from_pairs(vec![(
                                "type",
                                JsonValue::String("string".to_owned()),
                            )]),
                        ),
                        (
                            "cwd",
                            JsonValue::from_pairs(vec![(
                                "type",
                                JsonValue::String("string".to_owned()),
                            )]),
                        ),
                    ]),
                ),
            ]),
        ),
    ];

    JsonValue::from_pairs(vec![("tools", JsonValue::Array(tools))])
}

fn arg_str(args: &BTreeMap<String, JsonValue>, key: &str) -> Option<String> {
    args.get(key).and_then(JsonValue::as_str).map(str::to_owned)
}

fn execute_tool(name: &str, args: &BTreeMap<String, JsonValue>) -> Result<JsonValue, String> {
    let cwd_opt = arg_str(args, "cwd").map(PathBuf::from);
    let payload = match name {
        "ohmyrust_doctor" => run_doctor(cwd_opt.as_deref()).to_json(),
        "ohmyrust_audit" => run_audit(&AuditOptions {
            cwd: cwd_opt.unwrap_or_else(|| PathBuf::from(".")),
            strict: StrictMode::Normal,
            exclude: Vec::new(),
            rules_filter: Vec::new(),
        })
        .to_json(),
        "ohmyrust_gate" => run_gate(&GateOptions {
            cwd: cwd_opt.unwrap_or_else(|| PathBuf::from(".")),
            strict: StrictMode::Normal,
            timeout_secs: 120,
            skip: Vec::new(),
        })
        .to_json(),
        "ohmyrust_deps" => analyze_deps(cwd_opt.as_deref()).to_json(),
        "ohmyrust_port" => analyze_port(cwd_opt.as_deref()).to_json(),
        "ohmyrust_clean" => run_clean(cwd_opt.as_deref(), ApplyMode::DryRun, 0.0).to_json(),
        "ohmyrust_new" => {
            let kind = arg_str(args, "kind").unwrap_or_else(|| "cli".to_owned());
            let proj_name = arg_str(args, "name");
            scaffold_project(&ScaffoldOptions {
                kind,
                name: proj_name,
                dir: cwd_opt.unwrap_or_else(|| PathBuf::from(".")),
                apply: ApplyMode::Apply,
            })
            .to_json()
        }
        other => return Err(format!("Unknown tool: {other}")),
    };

    Ok(JsonValue::from_pairs(vec![(
        "content",
        JsonValue::Array(vec![JsonValue::from_pairs(vec![
            ("type", JsonValue::String("text".to_owned())),
            ("text", JsonValue::String(payload.to_pretty_string())),
        ])]),
    )]))
}

pub fn handle_mcp_request(line: &str) -> Option<String> {
    let Ok(val) = parse_json(line) else {
        return Some(
            json_rpc_error(JsonValue::Null, -32700, "Parse error").to_pretty_compact_line(),
        );
    };
    let Some(obj) = val.as_object() else {
        return Some(
            json_rpc_error(JsonValue::Null, -32600, "Invalid Request").to_pretty_compact_line(),
        );
    };

    let id = obj.get("id").cloned().unwrap_or(JsonValue::Null);
    let method = obj.get("method").and_then(JsonValue::as_str).unwrap_or("");

    // Notifications (no id) require no response.
    if method.starts_with("notifications/") || !obj.contains_key("id") {
        return None;
    }

    let response = match method {
        "initialize" => json_rpc_result(
            id,
            JsonValue::from_pairs(vec![
                (
                    "protocolVersion",
                    JsonValue::String("2024-11-05".to_owned()),
                ),
                (
                    "capabilities",
                    JsonValue::from_pairs(vec![("tools", JsonValue::object())]),
                ),
                (
                    "serverInfo",
                    JsonValue::from_pairs(vec![
                        ("name", JsonValue::String("ohmyrust".to_owned())),
                        ("version", JsonValue::String(VERSION.to_owned())),
                    ]),
                ),
            ]),
        ),
        "ping" => json_rpc_result(id, JsonValue::object()),
        "tools/list" => json_rpc_result(id, tools_list()),
        "tools/call" => {
            let params = obj.get("params").and_then(JsonValue::as_object);
            let tool_name = params
                .and_then(|p| p.get("name"))
                .and_then(JsonValue::as_str)
                .unwrap_or("");
            let empty = BTreeMap::new();
            let args = params
                .and_then(|p| p.get("arguments"))
                .and_then(JsonValue::as_object)
                .unwrap_or(&empty);
            match execute_tool(tool_name, args) {
                Ok(res) => json_rpc_result(id, res),
                Err(msg) => json_rpc_error(id, -32602, &msg),
            }
        }
        other => json_rpc_error(id, -32601, &format!("Method not found: {other}")),
    };

    Some(response.to_pretty_compact_line())
}

trait CompactLine {
    fn to_pretty_compact_line(&self) -> String;
}

impl CompactLine for JsonValue {
    fn to_pretty_compact_line(&self) -> String {
        self.to_pretty_string()
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("install") {
        let mut apply = ApplyMode::Apply;
        let mut action = McpInstallAction::Install;
        let mut scope = McpInstallScope::Detected;
        let mut project_dir: Option<Option<PathBuf>> = None;
        let mut target_name: Option<String> = None;

        let mut idx = 1;
        while idx < args.len() {
            let arg = &args[idx];
            if arg == "--help" || arg == "-h" {
                println!(
                    "Usage: ohmyrust mcp install [--project [dir]] [--target <name>] [--all] [--dry-run] [--uninstall]\n\n\
                     Global targets:  claude, codex, gemini, antigravity, cursor, opencode\n\
                     Project targets: claude, codex, cursor, opencode, copilot"
                );
                return 0;
            } else if arg == "--dry-run" {
                apply = ApplyMode::DryRun;
            } else if arg == "--uninstall" {
                action = McpInstallAction::Uninstall;
            } else if arg == "--all" {
                scope = McpInstallScope::All;
            } else if arg == "--project" {
                if idx + 1 < args.len() && !args[idx + 1].starts_with('-') {
                    project_dir = Some(Some(PathBuf::from(&args[idx + 1])));
                    idx += 1;
                } else {
                    project_dir = Some(None);
                }
            } else if let Some(val) = arg.strip_prefix("--project=") {
                project_dir = Some(Some(PathBuf::from(val)));
            } else if arg == "--target" && idx + 1 < args.len() {
                target_name = Some(args[idx + 1].clone());
                idx += 1;
            } else if let Some(val) = arg.strip_prefix("--target=") {
                target_name = Some(val.to_owned());
            }
            idx += 1;
        }

        return run_mcp_install(project_dir, target_name.as_deref(), scope, action, apply);
    }

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(reply) = handle_mcp_request(trimmed) {
            if writeln!(stdout, "{reply}").is_err() {
                return 1;
            }
            if stdout.flush().is_err() {
                return 1;
            }
        }
    }
    0
}
