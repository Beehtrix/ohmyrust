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
  if (args.includes("--help") || args.includes("-h")) {
    console.log(
      [
        "Usage: ohmyrust [--project [dir]] [--target <name>] [--all]",
        "",
        "Targets: claude, codex, gemini, cursor, opencode, agents",
        "Default: installs to existing agent skill directories (or ~/.agents/skills/ohmyrust).",
      ].join("\n")
    );
    process.exit(0);
  }

  const projectIdx = args.indexOf("--project");
  if (projectIdx !== -1) {
    const baseDir = args[projectIdx + 1] && !args[projectIdx + 1].startsWith("-")
      ? path.resolve(args[projectIdx + 1])
      : process.cwd();
    const dest = path.join(baseDir, ".agents", "skills", "ohmyrust");
    copyDir(SOURCE_SKILL_DIR, dest);
    console.log(`Installed ohmyrust skill -> ${dest}`);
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
    copyDir(SOURCE_SKILL_DIR, dest);
    console.log(`Installed ohmyrust skill -> ${dest}`);
    return;
  }

  const installAll = args.includes("--all");
  let installed = 0;
  for (const [name, dest] of Object.entries(TARGETS)) {
    const parentRoot = path.dirname(path.dirname(dest));
    if (installAll || fs.existsSync(parentRoot)) {
      copyDir(SOURCE_SKILL_DIR, dest);
      console.log(`Installed (${name}) -> ${dest}`);
      installed += 1;
    }
  }

  if (installed === 0) {
    copyDir(SOURCE_SKILL_DIR, TARGETS.agents);
    console.log(`Installed (agents) -> ${TARGETS.agents}`);
  }
}

main();
