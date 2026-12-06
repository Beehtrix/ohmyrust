#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

const COMMANDS = {
  new: "scaffold.mjs",
  doctor: "doctor.mjs",
  init: "init.mjs",
  audit: "audit.mjs",
  clean: "clean.mjs",
  gate: "gate.mjs",
};

function readVersion() {
  try {
    const pkg = JSON.parse(fs.readFileSync(path.resolve(__dirname, "..", "..", "..", "package.json"), "utf8"));
    return pkg.version || "0.1.0";
  } catch {
    return "0.1.0";
  }
}

function printHelp() {
  console.log(
    [
      "ohmyrust — Rust AI-agent CLI toolkit",
      "",
      "Usage: ohmyrust.mjs <command> [options]",
      "",
      "Commands:",
      "  new <cli|lib|service|workspace|rune-gui> <name>   Scaffold a lint-clean Rust project (--cwd/--dir)",
      "  doctor [--cwd <dir>] [--json]                     Audit toolchain, wrappers, and Cargo.toml",
      "  init [--cwd <dir>] [--apply] [--linker mold]      Scaffold clippy.toml, [lints], deny.toml, CI",
      "  audit [--cwd <dir>] [--strict] [--exclude d1,d2]  Zero-compile 12-rule static scan (--list-rules)",
      "  clean [--cwd <dir>] [--apply] [--min-mb N]        Measure and compact ./target via cargo-gc/steward",
      "  gate [--cwd <dir>] [--strict] [--json]            Run audit + fmt + clippy + test + deny + machete",
    ].join("\n")
  );
}

const [subcmd, ...rest] = process.argv.slice(2);
if (!subcmd || subcmd === "--help" || subcmd === "-h" || subcmd === "help") {
  printHelp();
  process.exit(0);
}
if (subcmd === "--version" || subcmd === "-v" || subcmd === "version") {
  console.log(`ohmyrust v${readVersion()}`);
  process.exit(0);
}

const scriptFile = COMMANDS[subcmd];
if (!scriptFile) {
  console.error(`Unknown command '${subcmd}'. Run 'ohmyrust.mjs --help'.`);
  process.exit(2);
}

const res = spawnSync(process.execPath, [path.join(__dirname, scriptFile), ...rest], {
  stdio: "inherit",
});
process.exit(res.status ?? 1);
