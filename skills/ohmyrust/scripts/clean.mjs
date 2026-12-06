#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

function parseArgs(argv) {
  const opts = { cwd: process.cwd(), apply: false, json: false, minMb: 0 };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--apply") opts.apply = true;
    else if (arg === "--dry-run") opts.apply = false;
    else if (arg === "--json") opts.json = true;
    else if (arg === "--cwd" && argv[i + 1]) {
      opts.cwd = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith("--cwd=")) {
      opts.cwd = path.resolve(arg.slice("--cwd=".length));
    } else if (arg === "--min-mb" && argv[i + 1]) {
      const val = Number(argv[i + 1]);
      if (Number.isFinite(val) && val >= 0) opts.minMb = val;
      i += 1;
    } else if (arg.startsWith("--min-mb=")) {
      const val = Number(arg.slice("--min-mb=".length));
      if (Number.isFinite(val) && val >= 0) opts.minMb = val;
    }
  }
  return opts;
}

function dirSizeBytes(dir) {
  if (!fs.existsSync(dir)) return 0;
  let total = 0;
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    let entries;
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (entry.isFile()) {
        try {
          total += fs.statSync(full).size;
        } catch {
          // ignore transient files
        }
      }
    }
  }
  return total;
}

function hasTool(cmd, args) {
  return spawnSync(cmd, args, { stdio: "ignore", timeout: 4000 }).status === 0;
}

export function runClean(opts = { cwd: process.cwd(), apply: false, minMb: 0 }) {
  const cwd = path.resolve(opts.cwd || process.cwd());
  const minMb = Number.isFinite(opts.minMb) && opts.minMb >= 0 ? opts.minMb : 0;
  const targetDir = path.join(cwd, "target");
  const exists = fs.existsSync(targetDir);
  const sizeBefore = exists ? dirSizeBytes(targetDir) : 0;
  const mbBefore = Number((sizeBefore / (1024 * 1024)).toFixed(2));

  const hasCargoGc = hasTool("cargo", ["gc", "--version"]);
  const hasCargoSteward = hasTool("cargo", ["steward", "--version"]);

  let strategy = "none";
  let actionResult = null;

  if (opts.apply && mbBefore < minMb) {
    strategy = "skipped";
    actionResult = { exit_code: 0, output: `skipped: target (${mbBefore} MB) is below --min-mb (${minMb} MB)` };
  } else if (hasCargoSteward) {
    strategy = "cargo-steward";
    const args = opts.apply ? ["steward", "gc", "--apply"] : ["steward", "gc"];
    const res = spawnSync("cargo", args, { cwd, encoding: "utf8", timeout: 60000 });
    actionResult = { exit_code: res.status ?? 1, output: (res.stdout || res.stderr || "").trim().slice(0, 1500) };
  } else if (hasCargoGc) {
    strategy = "cargo-gc";
    const args = opts.apply ? ["gc", "--unused"] : ["gc", "--unused", "--dry-run"];
    const res = spawnSync("cargo", args, { cwd, encoding: "utf8", timeout: 60000 });
    actionResult = { exit_code: res.status ?? 1, output: (res.stdout || res.stderr || "").trim().slice(0, 1500) };
  }

  const sizeAfter = opts.apply && exists ? dirSizeBytes(targetDir) : sizeBefore;
  const mbAfter = Number((sizeAfter / (1024 * 1024)).toFixed(2));

  const warnThresholdMb = minMb > 0 ? minMb : 2048;

  return {
    status: strategy === "none" && exists && mbBefore > warnThresholdMb ? "degraded" : "ok",
    exit_code: 0,
    cwd,
    target_exists: exists,
    target_mb_before: mbBefore,
    target_mb_after: mbAfter,
    threshold_mb: minMb,
    strategy,
    applied: Boolean(opts.apply),
    recommendation:
      strategy === "none" && exists
        ? "Install cargo-gc (single repo) or cargo-steward (multi-worktree) to keep ./target bounded."
        : null,
    action_result: actionResult,
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  const report = runClean(opts);
  if (opts.json) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    console.log(
      `ohmyrust clean — target: ${report.target_mb_before} MB -> ${report.target_mb_after} MB (strategy: ${report.strategy}, applied: ${report.applied})`
    );
    if (report.recommendation) console.log(`  * ${report.recommendation}`);
    if (report.action_result?.output) console.log(report.action_result.output);
  }
  process.exit(report.exit_code);
}
