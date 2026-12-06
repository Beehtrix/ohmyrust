#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { runAudit } from "./audit.mjs";

function parseArgs(argv) {
  const opts = { cwd: process.cwd(), json: false, strict: false, timeoutMs: 120000 };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--json") opts.json = true;
    else if (arg === "--strict") opts.strict = true;
    else if (arg === "--cwd" && argv[i + 1]) {
      opts.cwd = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith("--cwd=")) {
      opts.cwd = path.resolve(arg.slice("--cwd=".length));
    } else if (arg === "--timeout" && argv[i + 1]) {
      const sec = Number(argv[i + 1]);
      if (Number.isFinite(sec) && sec > 0) opts.timeoutMs = sec * 1000;
      i += 1;
    } else if (arg.startsWith("--timeout=")) {
      const sec = Number(arg.slice("--timeout=".length));
      if (Number.isFinite(sec) && sec > 0) opts.timeoutMs = sec * 1000;
    }
  }
  return opts;
}

function hasBinary(cmd, args) {
  const res = spawnSync(cmd, args, { stdio: "ignore", timeout: 4000 });
  return res.status === 0;
}

function runCheck(name, cmd, args, cwd, timeoutMs = 120000) {
  const start = Date.now();
  const res = spawnSync(cmd, args, { cwd, encoding: "utf8", maxBuffer: 10 * 1024 * 1024, timeout: timeoutMs });
  const duration_ms = Date.now() - start;
  const timedOut = res.error?.code === "ETIMEDOUT";
  return {
    name,
    command: `${cmd} ${args.join(" ")}`,
    status: res.status === 0 ? "pass" : "fail",
    exit_code: res.status ?? 1,
    timed_out: timedOut,
    duration_ms,
    output: timedOut
      ? `Command timed out after ${timeoutMs}ms`
      : res.status === 0
      ? ""
      : (res.stderr || res.stdout || "").trim().slice(-1500),
  };
}

export function runGate(opts = { cwd: process.cwd(), timeoutMs: 120000 }) {
  const cwd = path.resolve(opts.cwd || process.cwd());
  const timeoutMs = opts.timeoutMs || 120000;
  if (!fs.existsSync(path.join(cwd, "Cargo.toml"))) {
    return {
      status: "fail",
      exit_code: 2,
      cwd,
      error: `No Cargo.toml in ${cwd}`,
      gates: [],
    };
  }

  const gates = [];
  const strict = Boolean(opts.strict);
  const auditReport = runAudit({ cwd, strict });
  const auditFailed = auditReport.errors > 0 || (strict && auditReport.warnings > 0);
  gates.push({
    name: "static_audit",
    status: auditFailed ? "fail" : "pass",
    errors: auditReport.errors,
    warnings: auditReport.warnings,
    ...(auditFailed
      ? {
          output: auditReport.findings
            .filter((f) => f.severity === "error" || (strict && f.severity === "warn"))
            .slice(0, 10)
            .map((f) => `${f.file}:${f.line} [${f.rule}] ${f.message}`)
            .join("\n"),
        }
      : {}),
  });
  gates.push(runCheck("fmt", "cargo", ["fmt", "--check"], cwd, timeoutMs));
  gates.push(
    runCheck("clippy", "cargo", ["clippy", "--all-targets", "--all-features", "--", "-D", "warnings"], cwd, timeoutMs)
  );

  const cargoToml = fs.readFileSync(path.join(cwd, "Cargo.toml"), "utf8");
  const hasLibOrWorkspace =
    /\[workspace\]/m.test(cargoToml) ||
    /\[lib\]/m.test(cargoToml) ||
    fs.existsSync(path.join(cwd, "src", "lib.rs"));

  if (hasBinary("cargo", ["nextest", "--version"])) {
    gates.push(runCheck("nextest", "cargo", ["nextest", "run", "--no-tests=warn"], cwd, timeoutMs));
    if (hasLibOrWorkspace) {
      gates.push(runCheck("doctest", "cargo", ["test", "--doc"], cwd, timeoutMs));
    }
  } else {
    gates.push(runCheck("test", "cargo", ["test"], cwd, timeoutMs));
  }

  if (fs.existsSync(path.join(cwd, "deny.toml"))) {
    if (hasBinary("cargo", ["deny", "--version"])) {
      gates.push(runCheck("deny", "cargo", ["deny", "check"], cwd, timeoutMs));
    } else {
      gates.push({ name: "deny", status: "degraded", reason: "cargo-deny not installed" });
    }
  }

  if (hasBinary("cargo", ["machete", "--version"])) {
    gates.push(runCheck("machete", "cargo", ["machete"], cwd, timeoutMs));
  } else {
    gates.push({ name: "machete", status: "degraded", reason: "cargo-machete not installed" });
  }

  const failed = gates.some((g) => g.status === "fail");
  const degraded = gates.some((g) => g.status === "degraded");
  const status = failed ? "fail" : degraded ? "degraded" : "pass";
  const exitCode = failed || (Boolean(opts.strict) && degraded) ? 2 : 0;
  return {
    status,
    exit_code: exitCode,
    score: auditReport.score,
    cwd,
    gates,
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  const report = runGate(opts);
  if (opts.json) {
    console.log(JSON.stringify(report, null, 2));
  } else if (report.error) {
    console.error(`Error: ${report.error}`);
  } else {
    console.log(`ohmyrust gate — ${report.status.toUpperCase()} (${report.cwd})`);
    for (const g of report.gates) {
      const extra = g.reason ? ` (${g.reason})` : g.duration_ms != null ? ` (${g.duration_ms}ms)` : "";
      console.log(`  - ${g.name}: ${g.status.toUpperCase()}${extra}`);
      if (g.output) console.log(g.output);
    }
  }
  process.exit(report.exit_code);
}
