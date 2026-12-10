use std::fs;
use std::path::{Path, PathBuf};

use crate::assets::SKILL_BUNDLE;
use crate::cli::ApplyMode;
use crate::fs_util::{home_dir, resolve_cwd};
use crate::mcp_install::{McpInstallAction, McpInstallScope, run_mcp_install};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallAction {
    Install,
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallScope {
    Detected,
    All,
}

fn global_targets() -> Vec<(&'static str, PathBuf)> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    vec![
        (
            "claude",
            home.join(".claude").join("skills").join("ohmyrust"),
        ),
        ("codex", home.join(".codex").join("skills").join("ohmyrust")),
        (
            "gemini",
            home.join(".gemini").join("skills").join("ohmyrust"),
        ),
        (
            "cursor",
            home.join(".cursor").join("skills").join("ohmyrust"),
        ),
        (
            "opencode",
            home.join(".config")
                .join("opencode")
                .join("skills")
                .join("ohmyrust"),
        ),
        (
            "agents",
            home.join(".agents").join("skills").join("ohmyrust"),
        ),
    ]
}

fn write_skill_bundle(dest: &Path) -> std::io::Result<()> {
    if dest.exists() && dest.file_name().is_some_and(|n| n == "ohmyrust") {
        fs::remove_dir_all(dest)?;
    }
    fs::create_dir_all(dest)?;
    for (rel, contents) in SKILL_BUNDLE {
        let target = dest.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, contents)?;
    }
    Ok(())
}

fn remove_skill_bundle(dest: &Path) -> std::io::Result<()> {
    if dest.exists() {
        fs::remove_dir_all(dest)?;
    }
    Ok(())
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut apply = ApplyMode::Apply;
    let mut action = InstallAction::Install;
    let mut scope = InstallScope::Detected;
    let mut project_dir: Option<Option<PathBuf>> = None;
    let mut target_name: Option<String> = None;
    let mut with_mcp = false;
    let mut mcp_only = false;

    let mut idx = 0;
    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--help" || arg == "-h" {
            println!(
                "Usage: ohmyrust install [--project [dir]] [--target <name>] [--all] [--mcp] [--mcp-only] [--dry-run] [--uninstall]\n\n\
                 Skill targets: claude, codex, gemini, cursor, opencode, agents, copilot (with --project)\n\
                 MCP targets:   claude, codex, gemini, antigravity, cursor, opencode, copilot (with --project)\n\
                 Default: installs embedded skill bundle to existing agent skill directories (or ~/.agents/skills/ohmyrust)."
            );
            return 0;
        } else if arg == "--mcp" {
            with_mcp = true;
        } else if arg == "--mcp-only" {
            with_mcp = true;
            mcp_only = true;
        } else if arg == "--dry-run" {
            apply = ApplyMode::DryRun;
        } else if arg == "--uninstall" {
            action = InstallAction::Uninstall;
        } else if arg == "--all" {
            scope = InstallScope::All;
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

    let mcp_scope = if scope == InstallScope::All {
        McpInstallScope::All
    } else {
        McpInstallScope::Detected
    };
    let mcp_action = if action == InstallAction::Uninstall {
        McpInstallAction::Uninstall
    } else {
        McpInstallAction::Install
    };

    if mcp_only {
        return run_mcp_install(
            project_dir,
            target_name.as_deref(),
            mcp_scope,
            mcp_action,
            apply,
        );
    }

    let prefix = if apply == ApplyMode::DryRun {
        "[dry-run] "
    } else {
        ""
    };

    if let Some(proj_opt) = project_dir.clone() {
        let base_dir = resolve_cwd(proj_opt.as_deref());
        let dest = match target_name.as_deref() {
            None | Some("agents") => base_dir.join(".agents").join("skills").join("ohmyrust"),
            Some("copilot") => base_dir.join(".github").join("skills").join("ohmyrust"),
            Some(other) => {
                eprintln!("Unknown project target '{other}'. Valid: agents, copilot");
                return 1;
            }
        };

        if action == InstallAction::Uninstall {
            if apply == ApplyMode::Apply
                && let Err(e) = remove_skill_bundle(&dest)
            {
                eprintln!("Error removing {}: {e}", dest.display());
                return 1;
            }
            println!("{prefix}Removed -> {}", dest.display());
            if with_mcp {
                return run_mcp_install(
                    project_dir,
                    target_name.as_deref(),
                    mcp_scope,
                    mcp_action,
                    apply,
                );
            }
            return 0;
        }

        if apply == ApplyMode::Apply
            && let Err(e) = write_skill_bundle(&dest)
        {
            eprintln!("Error installing to {}: {e}", dest.display());
            return 1;
        }
        println!("{prefix}Installed ohmyrust skill -> {}", dest.display());
        if with_mcp {
            let mcp_target = target_name.as_deref().filter(|t| *t != "agents");
            return run_mcp_install(project_dir, mcp_target, mcp_scope, mcp_action, apply);
        }
        return 0;
    }

    let targets = global_targets();
    if let Some(ref name) = target_name {
        let Some((_, dest)) = targets.iter().find(|(n, _)| *n == name) else {
            let valid: Vec<&str> = targets.iter().map(|(n, _)| *n).collect();
            eprintln!("Unknown target: {name}. Valid: {}", valid.join(", "));
            return 1;
        };
        if action == InstallAction::Uninstall {
            if apply == ApplyMode::Apply
                && let Err(e) = remove_skill_bundle(dest)
            {
                eprintln!("Error removing {}: {e}", dest.display());
                return 1;
            }
            println!("{prefix}Removed ({name}) -> {}", dest.display());
            if with_mcp {
                let mcp_target = (name != "agents").then_some(name.as_str());
                return run_mcp_install(None, mcp_target, mcp_scope, mcp_action, apply);
            }
            return 0;
        }
        if apply == ApplyMode::Apply
            && let Err(e) = write_skill_bundle(dest)
        {
            eprintln!("Error installing to {}: {e}", dest.display());
            return 1;
        }
        println!("{prefix}Installed ohmyrust skill -> {}", dest.display());
        if with_mcp {
            return run_mcp_install(None, Some(name), mcp_scope, mcp_action, apply);
        }
        return 0;
    }

    let mut count = 0_usize;
    for (name, dest) in &targets {
        let parent_root = dest.parent().and_then(Path::parent);
        if action == InstallAction::Uninstall {
            if dest.exists() {
                if apply == ApplyMode::Apply
                    && let Err(e) = remove_skill_bundle(dest)
                {
                    eprintln!("Error removing {}: {e}", dest.display());
                    return 1;
                }
                println!("{prefix}Removed ({name}) -> {}", dest.display());
                count += 1;
            }
        } else if scope == InstallScope::All || parent_root.is_some_and(Path::exists) {
            if apply == ApplyMode::Apply
                && let Err(e) = write_skill_bundle(dest)
            {
                eprintln!("Error installing to {}: {e}", dest.display());
                return 1;
            }
            println!("{prefix}Installed ({name}) -> {}", dest.display());
            count += 1;
        }
    }

    if action == InstallAction::Install
        && count == 0
        && let Some((_, agents_dest)) = targets.iter().find(|(n, _)| *n == "agents")
    {
        if apply == ApplyMode::Apply
            && let Err(e) = write_skill_bundle(agents_dest)
        {
            eprintln!("Error installing to {}: {e}", agents_dest.display());
            return 1;
        }
        println!("{prefix}Installed (agents) -> {}", agents_dest.display());
    }

    if with_mcp {
        return run_mcp_install(project_dir, None, mcp_scope, mcp_action, apply);
    }

    0
}
