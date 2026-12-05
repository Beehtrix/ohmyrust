#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";

function parseArgs(argv) {
  const opts = { cwd: process.cwd(), json: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--json") opts.json = true;
    else if (arg === "--cwd" && argv[i + 1]) {
      opts.cwd = path.resolve(argv[i + 1]);
      i += 1;
    }
  }
  return opts;
}

function collectRustFiles(dir, results = []) {
  if (!fs.existsSync(dir)) return results;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === "target" || entry.name === ".git" || entry.name === "node_modules") continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collectRustFiles(full, results);
    } else if (entry.name.endsWith(".rs")) {
      results.push(full);
    }
  }
  return results;
}

function isTestFile(relPath) {
  return (
    relPath.startsWith("tests" + path.sep) ||
    relPath.includes(path.sep + "tests" + path.sep) ||
    relPath.endsWith("_test.rs")
  );
}

export function auditFile(filePath, relPath) {
  const content = fs.readFileSync(filePath, "utf8");
  const lines = content.split(/\r?\n/);
  const findings = [];
  const fileIsTest = isTestFile(relPath);
  let inCfgTest = false;
  let cfgTestDepth = 0;

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i];
    const trimmed = line.trim();
    const lineNum = i + 1;

    if (trimmed.startsWith("//")) continue;

    if (/^#\[cfg\(test\)\]/.test(trimmed)) {
      inCfgTest = true;
      cfgTestDepth = 0;
    }
    if (inCfgTest) {
      for (const ch of line) {
        if (ch === "{") cfgTestDepth += 1;
        else if (ch === "}") cfgTestDepth -= 1;
      }
      if (cfgTestDepth < 0) inCfgTest = false;
    }

    const inTest = fileIsTest || inCfgTest;

    if (!inTest && /\.(unwrap|expect)\s*\(/.test(line)) {
      findings.push({
        rule: "PROD_UNWRAP",
        severity: "error",
        file: relPath,
        line: lineNum,
        message: "Avoid .unwrap()/.expect() in production code; propagate with ? or handle explicitly.",
      });
    }

    if (/\bunsafe\s*(\{|fn\b)/.test(line)) {
      const prev = (lines[i - 1] || "").trim();
      const prev2 = (lines[i - 2] || "").trim();
      if (!prev.includes("SAFETY:") && !prev2.includes("SAFETY:") && !line.includes("SAFETY:")) {
        findings.push({
          rule: "UNDOCUMENTED_UNSAFE",
          severity: "error",
          file: relPath,
          line: lineNum,
          message: "unsafe block/fn missing preceding // SAFETY: comment.",
        });
      }
    }

    if (/^#\[allow\([^)]+\)\]/.test(trimmed) && !trimmed.includes("reason =")) {
      findings.push({
        rule: "ALLOW_WITHOUT_REASON",
        severity: "warn",
        file: relPath,
        line: lineNum,
        message: "#[allow(...)] should include reason = \"...\" (or use #[expect(..., reason = \"...\")]).",
      });
    }

    if (/\b(dbg!|todo!)\s*\(/.test(line) && !inTest) {
      findings.push({
        rule: "DBG_OR_TODO",
        severity: "warn",
        file: relPath,
        line: lineNum,
        message: "Remove dbg!()/todo!() macro from production code.",
      });
    }

    if (/\bfn\s+[a-zA-Z0-9_]+\s*\([^)]*:\s*bool\b/.test(line) && !inTest) {
      findings.push({
        rule: "RAW_BOOL_PARAM",
        severity: "warn",
        file: relPath,
        line: lineNum,
        message: "Prefer a two-variant enum over a raw bool parameter for call-site clarity.",
      });
    }

    if (/\bpub\s+(?:async\s+)?fn\b/.test(line) && /Box<\s*dyn\s+(?:std::error::)?Error\b/.test(line)) {
      findings.push({
        rule: "BOX_DYN_ERROR_API",
        severity: "warn",
        file: relPath,
        line: lineNum,
        message: "Prefer a structured thiserror enum over Box<dyn Error> in public APIs.",
      });
    }

    if (!inTest && /\b(std::thread::sleep|std::fs::)\b/.test(line) && content.includes("async fn")) {
      findings.push({
        rule: "BLOCKING_IN_ASYNC_FILE",
        severity: "warn",
        file: relPath,
        line: lineNum,
        message: "Blocking std::fs/std::thread::sleep in file containing async fn; use tokio::fs or spawn_blocking.",
      });
    }
  }

  return findings;
}

export function runAudit(opts = { cwd: process.cwd() }) {
  const cwd = path.resolve(opts.cwd || process.cwd());
  const files = collectRustFiles(cwd);
  const findings = [];

  for (const file of files) {
    const rel = path.relative(cwd, file);
    findings.push(...auditFile(file, rel));
  }

  const errors = findings.filter((f) => f.severity === "error").length;
  const warnings = findings.filter((f) => f.severity === "warn").length;

  return {
    status: errors > 0 ? "fail" : warnings > 0 ? "warn" : "pass",
    exit_code: errors > 0 ? 2 : 0,
    cwd,
    files_scanned: files.length,
    errors,
    warnings,
    findings,
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(new URL(import.meta.url).pathname);
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  const report = runAudit(opts);
  if (opts.json) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    console.log(
      `ohmyrust audit — ${report.status.toUpperCase()} (${report.files_scanned} files, ${report.errors} errors, ${report.warnings} warnings)`
    );
    for (const f of report.findings) {
      console.log(`  [${f.severity.toUpperCase()}] ${f.file}:${f.line} (${f.rule}) ${f.message}`);
    }
  }
  process.exit(report.exit_code);
}
