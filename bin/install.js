#!/usr/bin/env node
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SOURCE_SKILL_DIR = path.resolve(__dirname, "..", "skills", "ohmyrust");

const TARGETS = {
  claude: path.join(os.homedir(), ".claude", "skills", "ohmyrust"),
  codex: path.join(os.homedir(), ".codex", "skills", "ohmyrust"),
  gemini: path.join(os.homedir(), ".gemini", "skills", "ohmyrust"),
  cursor: path.join(os.homedir(), ".cursor", "skills", "ohmyrust"),
  opencode: path.join(os.homedir(), ".config", "opencode", "skills", "ohmyrust"),
  agents: path.join(os.homedir(), ".agents", "skills", "ohmyrust"),
};

function copyDir(src, dest) {
  if (fs.existsSync(dest) && path.basename(dest) === "ohmyrust") {
    fs.rmSync(dest, { recursive: true, force: true });
  }
  fs.mkdirSync(dest, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const srcPath = path.join(src, entry.name);
    const destPath = path.join(dest, entry.name);
    if (entry.isDirectory()) {
      copyDir(srcPath, destPath);
    } else {
      fs.copyFileSync(srcPath, destPath);
    }
  }
}

function main() {
  const args = process.argv.slice(2);
  const dryRun = args.includes("--dry-run");
  const uninstall = args.includes("--uninstall");

  if (args.includes("--help") || args.includes("-h")) {
    console.log(
      [
        "Usage: ohmyrust [--project [dir]] [--target <name>] [--all] [--dry-run] [--uninstall]",
        "",
        "Targets: claude, codex, gemini, cursor, opencode, agents, copilot (with --project)",
        "Default: installs to existing agent skill directories (or ~/.agents/skills/ohmyrust).",
      ].join("\n")
    );
    process.exit(0);
  }

  const projectIdx = args.indexOf("--project");
  if (projectIdx !== -1) {
    const nextArg = args[projectIdx + 1];
    const baseDir = nextArg && !nextArg.startsWith("-") ? path.resolve(nextArg) : process.cwd();
    const isCopilot = args.includes("--target") && args[args.indexOf("--target") + 1] === "copilot";
    const dest = isCopilot
      ? path.join(baseDir, ".github", "skills", "ohmyrust")
      : path.join(baseDir, ".agents", "skills", "ohmyrust");

    if (uninstall) {
      if (!dryRun && fs.existsSync(dest)) fs.rmSync(dest, { recursive: true, force: true });
      console.log(`${dryRun ? "[dry-run] " : ""}Removed -> ${dest}`);
      return;
    }
    if (!dryRun) copyDir(SOURCE_SKILL_DIR, dest);
    console.log(`${dryRun ? "[dry-run] " : ""}Installed ohmyrust skill -> ${dest}`);
    return;
  }

  const targetIdx = args.indexOf("--target");
  if (targetIdx !== -1 && args[targetIdx + 1]) {
    const name = args[targetIdx + 1];
    const dest = TARGETS[name];
    if (!dest) {
      console.error(`Unknown target: ${name}. Valid: ${Object.keys(TARGETS).join(", ")}`);
      process.exit(1);
    }
    if (uninstall) {
      if (!dryRun && fs.existsSync(dest)) fs.rmSync(dest, { recursive: true, force: true });
      console.log(`${dryRun ? "[dry-run] " : ""}Removed (${name}) -> ${dest}`);
      return;
    }
    if (!dryRun) copyDir(SOURCE_SKILL_DIR, dest);
    console.log(`${dryRun ? "[dry-run] " : ""}Installed ohmyrust skill -> ${dest}`);
    return;
  }

  const installAll = args.includes("--all");
  let count = 0;
  for (const [name, dest] of Object.entries(TARGETS)) {
    const parentRoot = path.dirname(path.dirname(dest));
    if (uninstall) {
      if (fs.existsSync(dest)) {
        if (!dryRun) fs.rmSync(dest, { recursive: true, force: true });
        console.log(`${dryRun ? "[dry-run] " : ""}Removed (${name}) -> ${dest}`);
        count += 1;
      }
    } else if (installAll || fs.existsSync(parentRoot)) {
      if (!dryRun) copyDir(SOURCE_SKILL_DIR, dest);
      console.log(`${dryRun ? "[dry-run] " : ""}Installed (${name}) -> ${dest}`);
      count += 1;
    }
  }

  if (!uninstall && count === 0) {
    if (!dryRun) copyDir(SOURCE_SKILL_DIR, TARGETS.agents);
    console.log(`${dryRun ? "[dry-run] " : ""}Installed (agents) -> ${TARGETS.agents}`);
  }
}

main();
